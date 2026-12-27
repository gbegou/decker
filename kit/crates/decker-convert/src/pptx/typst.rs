//! Typst elements: plots, diagrams, charts that PowerPoint cannot draw.
//!
//! PowerPoint knows nothing of Typst: the element is typeset alone and goes in as a picture, an SVG with a PNG
//! beside it (`crate::painted`), seen through where nothing is drawn. Its source is the description of the
//! picture, whose title says what it is ([`TYPST_TITLE`]): decker finds the element again when it opens the file. The
//! picture is a little larger than the element ([`DRAWN_MARGIN`]), for the lines along its edge.

use decker_slides::{Rect, Size, TypstBox};
use decker_typeset::slides::{draw_typst, DRAWN_MARGIN};
use decker_typeset::{Engine, Files, DEFINITIONS_FILE};

use super::elements::Placed;
use super::markup::{geometry, Orientation};
use super::{Part, Writer};
use crate::docx::pictures::Media;

/// The title of the picture of a Typst element.
pub(crate) const TYPST_TITLE: &str = "Typst drawing";

impl Writer<'_> {
    /// A Typst element as a chart when it is one (`charts.rs`), else as a picture; when Typst refuses it, a framed placeholder with its source in its
    /// description.
    pub(super) fn typst(&mut self, part: &mut Part, placed: &Placed<'_>, typst: &TypstBox) -> String {
        if let Some(chart) = self.chart(part, placed, typst) {
            return chart;
        }
        let (name, svg) = match self.drawing_of(part, placed.rect, typst) {
            Ok(names) => names,
            Err(why) => {
                let message = format!("Could not draw a Typst element: {why}. A placeholder takes its place.");
                self.warn(&part.place.clone(), "pptx.typst", &message);
                return self.framed_stand_in(part, placed, TYPST_TITLE, &typst.source);
            }
        };
        let png = part.relations.id("image", &format!("../media/{name}"));
        let svg = part.relations.id("image", &format!("../media/{svg}"));
        let Rect { x, y, width, height } = placed.rect;
        let (margin, both) = (DRAWN_MARGIN, 2.0 * DRAWN_MARGIN);
        let around = Placed { rect: Rect::new(x - margin, y - margin, width + both, height + both), ..*placed };
        format!(
            "<p:pic><p:nvPicPr>{}<p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\
             <p:blipFill>{}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}{}</p:spPr></p:pic>",
            around.identity_titled(&typst.source, TYPST_TITLE),
            crate::painted::blip(&png, Some(&svg), None),
            around.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        )
    }

    /// The names in `ppt/media/` of the PNG and the SVG of a Typst element in a box of the size of `rect`, put
    /// there the first time.
    fn drawing_of(&mut self, part: &Part, rect: Rect, typst: &TypstBox) -> Result<(String, String), String> {
        let size = Size { width: rect.width.max(0.0), height: rect.height.max(0.0) };
        let on = &part.drawn_on;
        // The same source looks otherwise on another layout, in another box.
        let source = format!("typst {} {} {:?} {}", size.width, size.height, on.layout, typst.source);
        let names = |media: &Media| Some((media.name.clone(), media.svg_name()?));
        if let Some(known) = self.media.iter().find(|media| media.source == source).and_then(names) {
            return Ok(known);
        }
        let texts = self.drawing_texts.get_or_insert_with(|| {
            let options = self
                .notations
                .map(|set| decker_typeset::Options::default().with_notations(set, &self.presentation.meta.language));
            let definitions = std::fs::read_to_string(self.folder.join(DEFINITIONS_FILE)).ok();
            decker_typeset::Options { definitions, ..options.unwrap_or_default() }
        });
        let engine = self.engine.get_or_insert_with(Engine::new);
        let page = draw_typst(engine, self.presentation, on, typst, size, &Files::folder(self.folder), texts)?;
        let bytes = crate::painted::page_painted(&page)?;
        let svg = page.svg(0).ok_or("it could not be drawn")?;
        let name = format!("image{}.png", self.media.len() + 1);
        let media = Media { source, name, bytes, svg: Some(svg.into_bytes()) };
        let known = names(&media);
        self.media.push(media);
        known.ok_or_else(|| String::from("it could not be drawn"))
    }
}
