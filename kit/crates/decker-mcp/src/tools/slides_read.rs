//! Reading a presentation: its slides in a list, the elements of some of them as fields.
//!
//! A presentation is not given whole: the list has a line for each slide, and the elements are read
//! for the slides asked for. What is read can be the presentation as it is, or as it would be with
//! the changes proposed.

use std::borrow::Cow;

use decker_host::SessionId;
use decker_session::OpenPresentation;
use decker_slides::{format, Element, ElementId, Presentation, Slide, SlideId, Visibility};
use serde_json::Value;

use super::look::{around, LINES, ROOM};
use crate::desk::Desk;
use crate::outcome::{Answer, Outcome, Stop};

/// What a presentation is, in a few lines.
pub(super) fn summary(desk: &Desk, session: SessionId) -> Result<String, Stop> {
    desk.read_presentation(session, |open| {
        let presentation = open.presentation();
        let size = presentation.settings.size;
        let layouts: Vec<String> = presentation.layouts().iter().map(|one| format!("\"{}\"", one.name)).collect();
        let mut lines = vec![
            format!("Title: {}", presentation.meta.title.to_plain()),
            format!(
                "{} slides of {} × {} points. Layouts: {}.",
                presentation.slides().len(),
                size.width,
                size.height,
                layouts.join(", ")
            ),
        ];
        let open_comments = presentation.review.comments.iter().filter(|one| !one.comment.resolved).count();
        let waiting = presentation.review.proposals.len();
        if open_comments + waiting > 0 {
            lines.push(format!(
                "To review: {waiting} change(s) that wait, {open_comments} open comment(s): `read_review`."
            ));
        }
        if open.is_modified() {
            lines.push("It has changes that are not saved.".to_string());
        }
        lines.join("\n")
    })
}

/// The presentation as it is, or as it would be with the changes proposed.
///
/// A `Cow` ("clone on write") holds either a loan or a value of its own: the presentation is
/// copied only when it has to be changed.
fn state(open: &OpenPresentation, proposed: bool) -> Cow<'_, Presentation> {
    let own = open.presentation();
    if proposed {
        Cow::Owned(own.as_proposed().0)
    } else {
        Cow::Borrowed(own)
    }
}

/// The slides, one to a line, from one of them on.
pub(super) fn outline(desk: &Desk, session: SessionId, from: Option<u64>, proposed: bool) -> Answer {
    let text = desk.read_presentation(session, move |open| slides(&state(open, proposed), from))??;
    Ok(Outcome::text(text))
}

/// Does the work of [`outline`].
fn slides(presentation: &Presentation, from: Option<u64>) -> Result<String, String> {
    let start = rank(presentation, from)?;
    let mut lines = Vec::new();
    for (index, slide) in presentation.slides().iter().enumerate().skip(start) {
        if lines.len() == LINES {
            lines.push(format!("… goes on from {}", slide.id.0));
            break;
        }
        lines.push(line(index, slide));
    }
    if lines.is_empty() {
        lines.push("There is no slide yet: `edit_presentation` with an `add_slide` makes one.".to_string());
    }
    Ok(lines.join("\n"))
}

/// A slide in one line: its id, its rank, its title, what sets it apart.
fn line(index: usize, slide: &Slide) -> String {
    let title = slide.title();
    let title = if title.is_empty() { "(no title)" } else { &title };
    let mut about = Vec::new();
    if let Some(section) = &slide.attrs.section {
        about.push(format!("starts the section \"{section}\""));
    }
    if let Some(subsection) = &slide.attrs.subsection {
        about.push(format!("starts the subsection \"{subsection}\""));
    }
    if slide.last_step() > 0 {
        about.push(format!("{} click(s)", slide.last_step()));
    }
    match slide.attrs.visibility {
        Visibility::Everywhere => {}
        Visibility::TalkOnly => about.push("in the talk only".to_string()),
        Visibility::HandoutOnly => about.push("in the handout only".to_string()),
        Visibility::Draft => about.push("draft, shown nowhere".to_string()),
    }
    if !slide.notes.is_empty() {
        about.push("has notes".to_string());
    }
    let about = if about.is_empty() { String::new() } else { format!(" — {}", about.join(", ")) };
    format!("[{}] {}. {title}{about}", slide.id.0, index + 1)
}

/// The rank of the slide of an id; 0 without one.
fn rank(presentation: &Presentation, id: Option<u64>) -> Result<usize, String> {
    let Some(id) = id else { return Ok(0) };
    presentation.slide_index(SlideId(id)).ok_or_else(|| no_slide(id))
}

/// What is said of an id that is not a slide's.
pub(super) fn no_slide(id: u64) -> String {
    format!("There is no slide {id}. Ids change when the presentation is opened again: `outline` lists them.")
}

/// What is said of an id that is not an element's.
pub(super) fn no_element(id: u64) -> String {
    format!("There is no element {id}. `read` with the id of a slide shows its elements.")
}

/// Reads slides, or elements, by their ids; without any, the slides from one of them on.
pub(super) fn read(desk: &Desk, session: SessionId, ids: Vec<u64>, from: Option<u64>, proposed: bool) -> Answer {
    let text = desk.read_presentation(session, move |open| read_some(&state(open, proposed), &ids, from))??;
    Ok(Outcome::text(text))
}

/// Does the work of [`read`].
fn read_some(presentation: &Presentation, ids: &[u64], from: Option<u64>) -> Result<String, String> {
    let mut out = String::new();
    if ids.is_empty() {
        if from.is_none() {
            out.push_str(&format!("The presentation: {}\n\n", written(format::head_fields(presentation))));
        }
        for (index, slide) in presentation.slides().iter().enumerate().skip(rank(presentation, from)?) {
            let text = slide_text(index, slide);
            if !out.is_empty() && out.len() + text.len() > ROOM {
                out.push_str(&format!("… goes on: `read` with `from` {}.", slide.id.0));
                break;
            }
            out.push_str(&text);
        }
        return Ok(out.trim_end().to_string());
    }
    for id in ids {
        if let Some(index) = presentation.slide_index(SlideId(*id)) {
            out.push_str(&slide_text(index, &presentation.slides()[index]));
        } else if let Some(element) = presentation.element(ElementId(*id)) {
            out.push_str(&written(format::element_fields(element)));
            out.push('\n');
        } else {
            return Err(format!("There is no slide and no element {id}. `outline` lists the slides."));
        }
    }
    Ok(out.trim_end().to_string())
}

/// A slide: its own fields on a line, then those of each element, from the back to the front.
fn slide_text(index: usize, slide: &Slide) -> String {
    let mut out = format!("Slide {}: {}\n", index + 1, written(format::slide_fields(slide)));
    for element in &slide.elements {
        out.push_str(&format!("  {}\n", written(format::element_fields(element))));
    }
    out.push('\n');
    out
}

/// Fields as JSON on one line, numbers cut to what can be seen.
fn written(mut fields: Value) -> String {
    round(&mut fields);
    fields.to_string()
}

/// Cuts the numbers of a value to four decimals: a point of a slide is a third of a
/// millimeter, and the elements of a group are placed in fractions of it.
fn round(value: &mut Value) {
    match value {
        Value::Number(number) => {
            let Some(exact) = number.as_f64().filter(|_| number.is_f64()) else { return };
            let cut = (exact * 10_000.0).round() / 10_000.0;
            // A whole number is written without its `.0`. The numbers of a slide are far
            // from the largest an `i64` holds.
            *value = if cut.fract() == 0.0 && cut.abs() < 1e15 { Value::from(cut as i64) } else { Value::from(cut) };
        }
        Value::Array(items) => items.iter_mut().for_each(round),
        Value::Object(fields) => fields.values_mut().for_each(round),
        _ => {}
    }
}

/// Finds words in the texts of the slides and in their notes.
pub(super) fn search(desk: &Desk, session: SessionId, words: String, match_case: bool) -> Answer {
    let text = desk.read_presentation(session, move |open| {
        let mut lines = Vec::new();
        for (index, slide) in open.presentation().slides().iter().enumerate() {
            let place = format!("slide {}", index + 1);
            for element in &slide.elements {
                in_element(element, &words, match_case, &place, &mut lines);
            }
            if let Some(near) = near(&slide.notes.to_plain(), &words, match_case) {
                lines.push(format!("[{}] notes of {place}: {near}", slide.id.0));
            }
        }
        if lines.is_empty() {
            return format!("\"{words}\" is nowhere in the texts of the slides or their notes.");
        }
        if lines.len() > LINES {
            let all = lines.len();
            lines.truncate(LINES);
            lines.push(format!("… {all} places in all."));
        }
        lines.join("\n")
    })?;
    Ok(Outcome::text(text))
}

/// Finds words in an element and in those it holds.
fn in_element(element: &Element, words: &str, match_case: bool, place: &str, lines: &mut Vec<String>) {
    for part in element.kind.parts() {
        let Some(text) = element.kind.text(&part) else { continue };
        if let Some(near) = near(&text.to_plain(), words, match_case) {
            lines.push(format!("[{}] {}, {place}: {near}", element.id.0, element.label()));
        }
    }
    for held in element.kind.children() {
        in_element(held, words, match_case, place, lines);
    }
}

/// The first place words are in a text, with what is around.
fn near(text: &str, words: &str, match_case: bool) -> Option<String> {
    let fold = |text: &str| -> Vec<char> {
        // One letter for each, so that places are the same in both: a letter whose small form
        // is several letters keeps its first.
        text.chars().map(|c| if match_case { c } else { c.to_lowercase().next().unwrap_or(c) }).collect()
    };
    let (text_letters, wanted) = (fold(text), fold(words));
    let at = text_letters.windows(wanted.len().max(1)).position(|window| window == wanted)?;
    Some(around(text, at, at + wanted.len()))
}
