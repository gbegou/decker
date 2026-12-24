//! Changing the key an entry is cited by.

use decker_text::{InlineKind, Text};

use super::{Change, EditError, Editor};
use crate::operation::Operation;

impl Editor<'_> {
    /// Cites the entry `to` wherever the entry `from` is cited, in the text and in the
    /// notes: the key of an entry was renamed. All of it is one step of undo. Locators and
    /// prefixes are kept. Changes are not tracked: the key is not what a reader sees.
    ///
    /// # Errors
    ///
    /// None is expected: the citations are found in the document itself.
    pub fn rename_citations(&mut self, from: &str, to: &str) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for found in self.document.citations_found() {
            let mut inline = found.inline.clone();
            let InlineKind::Citation(citation) = &mut inline.kind else { continue };
            let mut changed = false;
            for item in citation.items.iter_mut().filter(|item| item.key == from) {
                item.key = to.to_string();
                changed = true;
            }
            if changed {
                // A citation is one place in its text: it is replaced by the changed one.
                operations.push(Operation::ReplaceText {
                    block: found.block,
                    part: found.part,
                    start: found.offset,
                    end: found.offset + 1,
                    with: Text::from_inlines(vec![inline]),
                });
            }
        }
        self.commit("Rename citation key", operations, None)
    }
}
