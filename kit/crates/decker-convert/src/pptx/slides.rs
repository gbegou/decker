//! Slides and their speaker notes.
//!
//! A slide part (`ppt/slides/slideN.xml`) names its layout by its first relationship,
//! then holds its name (`p:cSld name`), its background, its shapes, its transition and
//! its builds (`builds.rs`). Its notes are a part of their own
//! (`ppt/notesSlides/notesSlideN.xml`): a picture of the slide (`sldImg`) and a body
//! placeholder with the notes, a paragraph a line.

use decker_slides::{Output, Paragraph, Rect, Slide};

use super::markup::{Relations, HEAD, NAMESPACES, TREE_START};
use super::master::{background, Plan};
use super::text::lines;
use super::{Part, Writer};

/// A slide written: its part, its relationships, and its notes when it has some.
pub(super) struct WrittenSlide {
    /// The part.
    pub xml: String,
    /// Its relationships.
    pub relations: Relations,
    /// Its notes: their part and its relationships.
    pub notes: Option<(String, Relations)>,
}

impl Writer<'_> {
    /// The slide of rank `rank` (from 0).
    pub(super) fn slide_part(&mut self, plan: &Plan, rank: usize, slide: &Slide) -> WrittenSlide {
        let mut part = Part::new(format!("Slide {}", rank + 1), Some(rank));
        let layout_rank = plan.layout_of(slide);
        // The roles of the theme are the master's: on a slide that has others, its own colors.
        let look = self.presentation.look_of(slide);
        part.dark = look.is_dark();
        part.drawn_on = slide.attrs.clone();
        let here = look.colors;
        part.text = self.text_apart(&here);
        let slide = &self.fitted_slide(&here, slide);
        part.relations.id("slideLayout", &format!("../slideLayouts/slideLayout{}.xml", layout_rank + 1));
        if slide
            .attrs
            .layout
            .as_deref()
            .is_some_and(|name| plan.layouts.get(layout_rank).is_some_and(|layout| layout.name != name))
        {
            let place = part.place.clone();
            self.warn(&place, "pptx.layout", "The slide layout does not exist: a blank layout is used.");
        }
        if slide.attrs.subsection.is_some() {
            self.once("pptx.subsection", "PowerPoint has no subsections: subsections were left out.");
        }
        let layout = plan.layouts.get(layout_rank);
        let of_layout = self.varying(rank, slide);
        // What the theme draws is then on the slide itself, in colors that are read there.
        let master = if self.has_other_text(slide) && !of_layout.is_empty() { " showMasterSp=\"0\"" } else { "" };
        let (behind, _) = self.shapes(&mut part, &of_layout, Rect::UNIT, None);
        let (shapes, ids) = self.shapes(&mut part, &slide.elements, Rect::UNIT, layout);
        let transition = self.transition(&part.place.clone(), slide.attrs.transition);
        let timing = self.timing(&part, slide, &ids);
        let name = if slide.attrs.name.is_empty() {
            String::new()
        } else {
            format!(" name=\"{}\"", super::markup::xml(&slide.attrs.name))
        };
        // PowerPoint has one switch, `show`: a hidden slide is skipped when presenting
        // and printed. Those not in the talk are hidden.
        let show = if slide.attrs.visibility.is_in(Output::Talk) { "" } else { " show=\"0\"" };
        let xml = format!(
            "{HEAD}<p:sld {NAMESPACES}{master}{show}><p:cSld{name}>{}{TREE_START}{behind}{shapes}</p:spTree></p:cSld>\
             <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{transition}{timing}</p:sld>",
            background(slide.attrs.background)
        );
        let notes = if slide.notes.is_empty() {
            None
        } else {
            part.relations.id("notesSlide", &format!("../notesSlides/notesSlide{}.xml", rank + 1));
            Some(self.notes_part(rank, slide))
        };
        WrittenSlide { xml, relations: part.relations, notes }
    }

    /// The notes of a slide: their part and its relationships.
    fn notes_part(&mut self, rank: usize, slide: &Slide) -> (String, Relations) {
        let mut part = Part::new(format!("The notes of slide {}", rank + 1), Some(rank));
        part.relations.id("notesMaster", "../notesMasters/notesMaster1.xml");
        part.relations.id("slide", &format!("../slides/slide{}.xml", rank + 1));
        // Written twice when it holds a formula, as a shape of the slide is: PowerPoint refuses
        // Office math that stands in a part without its stand-in.
        let body = self.twice(&mut part, None, |writer, part| {
            let mut paragraphs = String::new();
            for line in lines(&slide.notes) {
                paragraphs.push_str(&writer.paragraph(part, &Paragraph { text: line, ..Paragraph::default() }, None));
            }
            format!(
                "<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
                 <p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>\
                 <a:lstStyle/>{paragraphs}</p:txBody></p:sp>"
            )
        });
        let xml = format!(
            "{HEAD}<p:notes {NAMESPACES}><p:cSld>{TREE_START}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Slide Image\"/>\
             <p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr>\
             <p:ph type=\"sldImg\"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>\
             </p:notes>"
        );
        (xml, part.relations)
    }
}
