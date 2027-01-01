//! Examples of what the layout prints, for the panels: each kind of caption, and each form of a reference.

use decker_doc::{form_samples, FormSample, KindSample};
use decker_text::Reference;

use super::OpenDocument;

impl OpenDocument {
    /// The caption and the references of every kind, as the layout prints them now.
    pub fn kind_samples(&self) -> Vec<KindSample> {
        let layout = decker_layout::resolve(&self.document.layout, &self.document.meta.language);
        self.document.kind_samples(&layout)
    }

    /// What a reference where the caret is prints in each form it can have.
    pub fn form_samples(&self, reference: &Reference) -> Vec<FormSample> {
        let usual = &self.document.meta.language;
        let here = self.selection().focus().and_then(|at| self.document.language_of(at.block));
        let language = here.unwrap_or(usual);
        // The numbers are those of the document; the words, those of the section.
        let numbers = self.others().numbers(&self.document, &decker_layout::resolve(&self.document.layout, usual));
        form_samples(reference, &numbers.labels, language, &decker_layout::resolve(&self.document.layout, language))
    }
}
