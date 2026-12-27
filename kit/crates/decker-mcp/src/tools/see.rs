//! The tools that show the result: a picture of a page or a slide, and what is wrong.
//!
//! Both typeset the document as it is open, with the edits not saved yet. `render` gives a PNG,
//! for a model that can look at pictures. `check` gives the problems as data ([`Problem`]): each
//! names its place by the id the other tools take, so that an assistant can go and mend it.

use decker_doc::{Diagnostic, ElementsOn, Place, Severity};
use decker_host::{OpenedKind, OpenedPlace};
use decker_session::{count, describe_block, OpenDocument, OpenPresentation};
use decker_slides::{ElementId, SlideId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Effect, Tool};
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// How wide a picture is when nobody says, in pixels: enough to read the text of a slide.
const WIDTH: u32 = 1000;

/// How wide a picture can be. Programs that run assistants make larger ones smaller.
const WIDEST: u32 = 2000;

/// How many bytes a picture has at most: a larger one is made again half as wide.
const HEAVIEST: usize = 1_500_000;

/// How many problems `check` lists.
const PROBLEMS: usize = 40;

/// The arguments of `render`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Rendering {
    /// The path of the document or presentation.
    document: String,
    /// For a document: the page, from 1.
    #[serde(default)]
    page: Option<usize>,
    /// For a document: the id of a block, instead of the page: shows the page it is on.
    #[serde(default)]
    block: Option<u64>,
    /// For a presentation: the id of the slide.
    #[serde(default)]
    slide: Option<u64>,
    /// For a slide with builds: how many clicks were made. Left out: all of them.
    #[serde(default)]
    click: Option<u32>,
    /// For a slide: whether to show it as it would be with the changes proposed, after all
    /// clicks.
    #[serde(default)]
    proposed: bool,
    /// The width of the picture in pixels, 1000 when left out. Ask for more to read small
    /// print.
    #[serde(default)]
    width: Option<u32>,
}

/// The arguments of `check`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Checking {
    /// The path of the document or presentation.
    document: String,
}

/// Something wrong with a document, or worth a look.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub(super) struct Problem {
    /// `error`: something is missing from the pages; `warning`: something may be wrong;
    /// `note`: decker mended it.
    severity: &'static str,
    /// What is wrong.
    message: String,
    /// What to do about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    /// Where it is, with the id in brackets.
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<String>,
}

impl Problem {
    /// Whether something is missing from the pages.
    pub(super) fn is_error(&self) -> bool {
        self.severity == "error"
    }

    /// The problem in one line.
    pub(super) fn line(&self) -> String {
        let place = self.place.as_ref().map(|place| format!("{place}: ")).unwrap_or_default();
        let hint = self.hint.as_ref().map(|hint| format!(" ({hint})")).unwrap_or_default();
        format!("{place}{}{hint}", self.message)
    }

    /// The problem a diagnostic of decker is, at a place already in words.
    fn of(diagnostic: &Diagnostic, place: Option<String>) -> Problem {
        let severity = match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        };
        Problem { severity, message: diagnostic.message.clone(), hint: diagnostic.hint.clone(), place }
    }
}

/// What `check` answers.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
struct Checked {
    /// How many pages, or slides, there are.
    pages: usize,
    /// How many words the text of a document has.
    #[serde(skip_serializing_if = "Option::is_none")]
    words: Option<usize>,
    /// The problems, the most serious first.
    problems: Vec<Problem>,
    /// How many more there are.
    more: usize,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "render",
            "Show page or slide",
            Effect::Reads,
            "Gives a picture of a page of a document, or of a slide at a click, as it is now with the edits not saved \
             yet. Use it to judge how something looks: overlaps, sizes, empty space.",
            render,
        ),
        Tool::new(
            "check",
            "Check for problems",
            Effect::Reads,
            "Lists the problems: missing pictures, citations and cross-references without a target, formulas Typst \
             refuses, with the id of the place.",
            |desk, caller, asked: Checking| {
                let opened = desk.find(caller, &asked.document)?;
                Ok(Outcome::data(&check(desk, &opened)?))
            },
        )
        .answering::<Checked>(),
    ]
}

/// The problems of a document or a presentation as it is now, the most serious first.
pub(super) fn problems(desk: &Desk, opened: &OpenedPlace) -> Result<Vec<Problem>, Stop> {
    let diagnostics = desk.typeset(opened.session)?.diagnostics;
    if opened.kind == OpenedKind::Presentation {
        return desk.read_presentation(opened.session, move |open| {
            diagnostics.iter().map(|one| Problem::of(one, on_slides(open, &one.place))).collect()
        });
    }
    desk.read_document(opened.session, move |open| {
        diagnostics.iter().map(|one| Problem::of(one, in_document(open, &one.place))).collect()
    })
}

/// Checks a document or a presentation.
fn check(desk: &Desk, opened: &OpenedPlace) -> Result<Checked, Stop> {
    let mut problems = problems(desk, opened)?;
    let more = problems.len().saturating_sub(PROBLEMS);
    problems.truncate(PROBLEMS);
    let pages = desk.typeset(opened.session)?.page_count;
    let words = if opened.kind == OpenedKind::Presentation {
        None
    } else {
        Some(desk.read_document(opened.session, |open| count(open.document()).words)?)
    };
    Ok(Checked { pages, words, problems, more })
}

/// A place of a document in words.
fn in_document(open: &OpenDocument, place: &Place) -> Option<String> {
    let Some(id) = place.block() else { return file(place) };
    let block = open.document().block(id)?;
    Some(format!("[{}] {}", id.0, describe_block(block)))
}

/// A place of a presentation in words.
fn on_slides(open: &OpenPresentation, place: &Place) -> Option<String> {
    let presentation = open.presentation();
    if let Place::Elements(on) = place {
        let one = |on: &ElementsOn| {
            let rank = presentation.slide_index(SlideId(on.slide)).map_or(0, |rank| rank + 1);
            let ids: Vec<String> = on.elements.iter().map(|id| format!("[{id}]")).collect();
            format!("{} on slide {rank}", ids.join(" "))
        };
        return Some(on.iter().map(one).collect::<Vec<_>>().join("; "));
    }
    let Place::Slide { slide, element } = place else { return file(place) };
    let rank = presentation.slide_index(SlideId(*slide)).map_or(0, |rank| rank + 1);
    let element = element.and_then(|id| presentation.element(ElementId(id)));
    Some(match element {
        Some(element) => format!("[{}] {} on slide {rank}", element.id.0, element.label()),
        None => format!("[{slide}] slide {rank}"),
    })
}

/// A file of the folder in words; `None` for the document as a whole.
fn file(place: &Place) -> Option<String> {
    match place {
        Place::File { name, line: Some(line) } => Some(format!("{name}, line {line}")),
        Place::File { name, line: None } => Some(name.clone()),
        _ => None,
    }
}

/// Paints a page or a slide.
fn render(desk: &Desk, caller: &Caller, asked: Rendering) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    // The pages must be those of the document as it is now.
    desk.typeset(opened.session)?;
    let mut width = asked.width.unwrap_or(WIDTH).clamp(100, WIDEST);
    loop {
        let (png, about) = if opened.kind == OpenedKind::Presentation {
            slide(desk, &opened, &asked, width)?
        } else {
            page(desk, &opened, &asked, width)?
        };
        // Halving ends: a picture 100 pixels wide weighs far less.
        if png.len() <= HEAVIEST || width <= 200 {
            return Ok(Outcome::picture(&png, about));
        }
        width /= 2;
    }
}

/// How many pixels to a point make something of `points` as wide as asked.
fn scale(width: u32, points: f64) -> f32 {
    // Both are far from the largest number an `f32` holds.
    (f64::from(width) / points.max(1.0)) as f32
}

/// The picture of a page, with a word about it.
fn page(desk: &Desk, opened: &OpenedPlace, asked: &Rendering, width: u32) -> Result<(Vec<u8>, String), Stop> {
    if asked.slide.is_some() {
        return Err(refuse("This is a document: give a `page` or a `block`."));
    }
    let (page, block) = (asked.page, asked.block);
    Ok(desk.read_document(opened.session, move |open| {
        let count = open.view().page_count();
        let compiled = open.view().compiled().ok_or("The document has no pages: `check` says why.")?;
        let index = match (page, block) {
            (Some(page), _) => page.checked_sub(1).ok_or("Pages count from 1.")?,
            (None, Some(id)) => page_of(open, id)?,
            (None, None) => 0,
        };
        let points = decker_layout::resolve(&open.document().layout, &open.document().meta.language).page.width;
        let png = compiled.png(index, scale(width, points));
        let png = png.ok_or_else(|| format!("There is no page {}: the document has {count}.", index + 1))?;
        Ok::<_, String>((png, format!("Page {} of {count}.", index + 1)))
    })??)
}

/// The page a block starts on.
fn page_of(open: &OpenDocument, id: u64) -> Result<usize, String> {
    let block = decker_doc::BlockId(id);
    if open.document().block(block).is_none() {
        return Err(super::look::no_block(id));
    }
    let place = open.view().geometry().and_then(|geometry| geometry.block(block)?.boxes.first().map(|spot| spot.page));
    place.ok_or_else(|| format!("Block {id} is on no page: nothing of it is printed."))
}

/// The picture of a slide, with a word about it.
fn slide(desk: &Desk, opened: &OpenedPlace, asked: &Rendering, width: u32) -> Result<(Vec<u8>, String), Stop> {
    if asked.page.is_some() || asked.block.is_some() {
        return Err(refuse("This is a presentation: give the id of a `slide`, which `outline` lists."));
    }
    if asked.proposed {
        return proposed(desk, opened, asked.slide, width);
    }
    let (wanted, click, engine) = (asked.slide, asked.click, desk.host().typesetter());
    Ok(desk.read_presentation(opened.session, move |open| {
        let presentation = open.presentation();
        let slide = match wanted {
            Some(id) => presentation.slide(SlideId(id)).ok_or_else(|| super::slides_read::no_slide(id))?,
            None => presentation.slides().first().ok_or("The presentation has no slide.")?,
        };
        let (id, last) = (slide.id, slide.last_step());
        let click = click.unwrap_or(last).min(last);
        let rank = presentation.slide_index(id).map_or(0, |rank| rank + 1);
        let pixels = scale(width, presentation.settings.size.width);
        let about = if last == 0 { String::new() } else { format!(", after {click} of {last} click(s)") };
        let png = open.presented_png(&engine, id, click, pixels)?.ok_or("The slide has no page: `check` says why.")?;
        Ok::<_, String>((png, format!("Slide {rank} [{}]{about}.", id.0)))
    })??)
}

/// The picture of a slide with the changes proposed made, with a word about it.
fn proposed(desk: &Desk, opened: &OpenedPlace, slide: Option<u64>, width: u32) -> Result<(Vec<u8>, String), Stop> {
    let id = slide.ok_or_else(|| refuse("Give the id of a `slide`, which `outline` with `proposed` lists."))?;
    let engine = desk.host().typesetter();
    Ok(desk.read_presentation(opened.session, move |open| {
        let pixels = scale(width, open.presentation().settings.size.width);
        let png = open.proposed_png(&engine, SlideId(id), pixels)?;
        Ok::<_, String>((png, format!("Slide [{id}] as proposed.")))
    })??)
}
