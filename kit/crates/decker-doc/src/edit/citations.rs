//! Changing the key an entry is cited by.
//!
//! The entry itself is in a `.bib` file, which the session changes; the document would then cite a
//! key that is nowhere. This makes its citations follow, in one step of undo.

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
        for spot in self.document.spots(|kind| matches!(kind, InlineKind::Citation(_))) {
            let mut inline = spot.inline;
            let InlineKind::Citation(citation) = &mut inline.kind else { continue };
            let mut changed = false;
            for item in citation.items.iter_mut().filter(|item| item.key == from) {
                item.key = to.to_string();
                changed = true;
            }
            if changed {
                // A citation is one place in its text: it is replaced by the changed one.
                operations.push(Operation::ReplaceText {
                    block: spot.at.block,
                    part: spot.at.part,
                    start: spot.at.offset,
                    end: spot.at.offset + 1,
                    with: Text::from_inlines(vec![inline]),
                });
            }
        }
        self.commit("Rename citation key", operations, None)
    }
}
