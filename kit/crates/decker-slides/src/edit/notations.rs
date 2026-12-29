//! A notation or an acronym renamed: every use of it follows; the twin of a document's
//! (`decker-doc/src/edit/notations.rs`). The file that defines it belongs to the session.

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{Element, ElementKind};
use crate::notations::{rename_in_elements, rename_in_kind, rename_in_text};
use crate::operation::Operation;
use crate::review::Proposed;
use crate::slide::Slide;

/// Adds the operations that rename in elements, groups opened.
fn renaming(elements: &[Element], from: &str, to: &str, operations: &mut Vec<Operation>) {
    for element in elements {
        if let ElementKind::Group(group) = &element.kind {
            renaming(&group.elements, from, to, operations);
            continue;
        }
        let mut kind = element.kind.clone();
        if rename_in_kind(&mut kind, from, to) {
            operations.push(Operation::SetKind { element: element.id, kind });
        }
    }
}

/// Renames in a slide that is proposed.
fn rename_in_slide(slide: &mut Slide, from: &str, to: &str) -> bool {
    let on_it = rename_in_elements(&mut slide.elements, from, to);
    rename_in_text(&mut slide.notes, from, to) || on_it
}

impl Editor<'_> {
    /// Renames a notation or an acronym in the formulas, the texts and the notes of the slides, in the
    /// layouts and in the slides proposed. One step to undo, even when nothing uses the name.
    ///
    /// # Errors
    ///
    /// None is expected: the uses are found in the presentation itself.
    pub fn rename_notation(&mut self, selection: &Selection, from: &str, to: &str) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for slide in self.presentation.slides() {
            renaming(&slide.elements, from, to, &mut operations);
            let mut notes = slide.notes.clone();
            if rename_in_text(&mut notes, from, to) {
                let end = slide.notes.len();
                operations.push(Operation::ReplaceNotes { slide: slide.id, start: 0, end, with: notes });
            }
        }
        let layouts = self.presentation.layouts().iter().map(|layout| &layout.elements);
        for elements in layouts.chain(self.presentation.themes().iter().map(|theme| &theme.elements)) {
            renaming(elements, from, to, &mut operations);
        }
        let mut review = self.presentation.review.clone();
        let mut proposed = false;
        for proposal in &mut review.proposals {
            proposed |= match &mut proposal.what {
                Proposed::Add { slide, .. } => rename_in_slide(slide, from, to),
                Proposed::Change { before, slide } => {
                    let was = rename_in_slide(before, from, to);
                    rename_in_slide(slide, from, to) || was
                }
                _ => false,
            };
        }
        if proposed {
            operations.push(Operation::SetReview { review: Box::new(review) });
        }
        self.commit(transaction("Rename notation", operations), selection.clone())
    }
}
