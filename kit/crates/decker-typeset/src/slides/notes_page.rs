//! A page of paper with a slide and the speaker's notes under it ([`super::Pages::Notes`]).
//!
//! The slide is the one of the handout, drawn smaller by the template
//! (`slides.notes-page`); only what goes around it is written here.

use decker_doc::{BlockId, Part};
use decker_slides::Slide;

use super::variables::Variables;
use super::Writer;
use crate::source::{Call, Content, Value};

impl Writer<'_> {
    /// The call of a page of notes, but for the slide itself.
    pub(super) fn notes_page(&mut self, slide: &Slide, variables: &Variables) -> Call {
        let size = self.presentation.settings.size;
        let mut call = Call::new("slides.notes-page")
            .named("width", Value::Pt(size.width))
            .named("height", Value::Pt(size.height))
            .named("section", Value::string(&variables.section))
            .named("number", Value::string(&variables.slide));
        if !slide.notes.is_empty() {
            call = call.named("notes", self.notes(slide));
        }
        call
    }

    /// The notes of a slide, with their formulas typeset; as plain words when Typst refused
    /// them so.
    fn notes(&mut self, slide: &Slide) -> Value {
        if self.options.plain_notes {
            return Value::string(&slide.notes.to_plain());
        }
        let mut notes = Content::new();
        for (rank, paragraph) in slide.notes.paragraphs().iter().enumerate() {
            if rank > 0 {
                notes.value(Call::new("parbreak"));
            }
            // The writer of texts knows blocks: the id of the slide stands for one. No element
            // is given to the text, so nothing looks for its letters on the page.
            notes.append(self.texts.text(paragraph, BlockId(slide.id.0), Part::Body).0);
        }
        Value::Content(notes)
    }
}
