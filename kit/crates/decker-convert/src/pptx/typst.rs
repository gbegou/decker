//! Typst elements: plots, diagrams, charts that PowerPoint cannot draw.
//!
//! PowerPoint knows nothing of Typst: the element is typeset alone and goes in as a picture, an SVG with a PNG
//! beside it (`crate::painted`), seen through where nothing is drawn. Its source is the description of the
//! picture, whose title says what it is ([`TYPST_TITLE`]): decker finds the element again when it opens the file. The
//! picture is a little larger than the element ([`DRAWN_MARGIN`]), for the lines along its edge.

use decker_slides::{ElementKind, Rect, Size, TypstBox};
use decker_typeset::slides::{draw_element, DRAWN_MARGIN};
use decker_typeset::{Engine, Files, DEFINITIONS_FILE};

use super::elements::Placed;
use super::markup::{geometry, Orientation};
use super::{Part, Writer};
use crate::docx::pictures::Media;

/// The title of the picture of a Typst element.
pub(crate) const TYPST_TITLE: &str = "Typst drawing";

/// How the names of the pictures of formulas start.
const FORMULA_FILE: &str = "formula";

/// The room around the picture of a formula, in points: a wide one goes past its box.
const FORMULA_MARGIN: u16 = 36;

/// A drawing of an element as a picture in its place, larger by the margin it was drawn with.
fn drawn_picture(placed: &Placed<'_>, margin: u16, blip: &str, identity: impl Fn(&Placed<'_>) -> String) -> String {
    let Rect { x, y, width, height } = placed.rect;
    let margin = f64::from(margin);
    let around =
        Placed { rect: Rect::new(x - margin, y - margin, width + 2.0 * margin, height + 2.0 * margin), ..*placed };
    format!(
        "<p:pic><p:nvPicPr>{}<p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\
         <p:blipFill>{blip}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}{}</p:spPr></p:pic>",
        identity(&around),
        around.frame("a:xfrm", Orientation::default()),
        geometry("rect")
    )
}

impl Writer<'_> {
    /// A Typst element as a chart when it is one (`charts.rs`), else as a picture; when Typst refuses it, a framed placeholder with its source in its
    /// description.
    pub(super) fn typst(&mut self, part: &mut Part, placed: &Placed<'_>, typst: &TypstBox) -> String {
        if let Some(chart) = self.chart(part, placed, typst) {
            return chart;
        }
        let (name, svg) = match self.drawing_of(part, placed, DRAWN_MARGIN) {
            Ok(names) => names,
            Err(why) => {
                let message = format!("Could not draw a Typst element: {why}. A placeholder takes its place.");
                self.warn(&part.place.clone(), "pptx.typst", &message);
                return self.framed_stand_in(part, placed, TYPST_TITLE, &typst.source);
            }
        };
        let png = part.relations.id("image", &format!("../media/{name}"));
        let svg = part.relations.id("image", &format!("../media/{svg}"));
        let blip = crate::painted::blip(&png, Some(&svg), None);
        drawn_picture(placed, DRAWN_MARGIN, &blip, |around| around.identity_titled(&typst.source, TYPST_TITLE))
    }

    /// The picture of an element that holds a formula, for the programs that do not read Office math; `None` when
    /// Typst refuses it, or on no slide.
    pub(super) fn formula_picture(&mut self, part: &mut Part, placed: &Placed<'_>) -> Option<String> {
        part.slide?;
        // A connector is held by the sides of the picture: they are those of the box.
        let margin = if self.held.contains(&placed.element.id) { 0 } else { FORMULA_MARGIN };
        let (png, _) = self.drawing_of(part, placed, margin).ok()?;
        let png = part.relations.id("image", &format!("../media/{png}"));
        let words = match &placed.element.kind {
            ElementKind::Formula(formula) if !formula.alt.trim().is_empty() => formula.alt.trim().to_string(),
            ElementKind::Text(text_box) => text_box.body.to_plain(),
            ElementKind::Shape(shape) => shape.body.to_plain(),
            _ => String::new(),
        };
        let blip = crate::painted::blip(&png, None, None);
        Some(drawn_picture(placed, margin, &blip, |around| around.identity(&words)))
    }

    /// The rank of the next picture or film of the presentation among them: those made of formulas are not counted.
    pub(super) fn next_media(&self) -> usize {
        self.media.iter().filter(|media| !media.name.starts_with(FORMULA_FILE)).count() + 1
    }

    /// The names in `ppt/media/` of the PNG and the SVG of an element drawn with a margin around its box, put there
    /// the first time.
    fn drawing_of(&mut self, part: &Part, placed: &Placed<'_>, margin: u16) -> Result<(String, String), String> {
        let kind = &placed.element.kind;
        let size = Size { width: placed.rect.width.max(0.0), height: placed.rect.height.max(0.0) };
        let on = &part.drawn_on;
        // The same source looks otherwise on another layout, in another box.
        let source = format!("drawn {} {} {margin} {:?} {kind:?}", size.width, size.height, on.layout);
        let names = |media: &Media| Some((media.name.clone(), media.svg_name()?));
        if let Some(known) = self.media.iter().find(|media| media.source == source).and_then(names) {
            return Ok(known);
        }
        let texts = self.texts_drawn().clone();
        let engine = self.engine.get_or_insert_with(Engine::new);
        let page =
            draw_element(engine, (self.presentation, on), kind, (size, margin), &Files::folder(self.folder), &texts)?;
        let bytes = crate::painted::page_painted(&page)?;
        let svg = page.svg(0).ok_or("it could not be drawn")?;
        let name = if matches!(kind, ElementKind::Typst(_)) {
            format!("image{}.png", self.next_media())
        } else {
            format!("{FORMULA_FILE}{}.png", self.media.len() + 1)
        };
        let media = Media { source, name, bytes, svg: Some(svg.into_bytes()) };
        let known = names(&media);
        self.media.push(media);
        known.ok_or_else(|| String::from("it could not be drawn"))
    }

    /// What texts are typeset with, besides themselves.
    pub(super) fn texts_drawn(&mut self) -> &decker_typeset::Options {
        self.drawing_texts.get_or_insert_with(|| {
            let options = self
                .notations
                .map(|set| decker_typeset::Options::default().with_notations(set, &self.presentation.meta.language));
            let definitions = std::fs::read_to_string(self.folder.join(DEFINITIONS_FILE)).ok();
            decker_typeset::Options { definitions, ..options.unwrap_or_default() }
        })
    }
}
