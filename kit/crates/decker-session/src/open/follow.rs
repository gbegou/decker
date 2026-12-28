//! The selection of the person after a command that was not a key of theirs: a panel, the find
//! bar or an assistant put other words in a text, and what was selected is a few letters further.

use decker_doc::edit::{Command, EditError};
use decker_doc::{Operation, Position, Transaction};

use super::{Done, OpenDocument, Selection};

/// Where a place of a text is after the `old` letters from `start` gave way to `new` ones. A place
/// inside them stays where it is, if it can.
fn moved(at: usize, start: usize, old: usize, new: usize) -> usize {
    if at <= start {
        at
    } else if at >= start + old {
        at - old + new
    } else {
        at.min(start + new)
    }
}

/// The same letters selected after a command, given what undoes it.
pub(super) fn followed(selection: &Selection, undo: &Transaction) -> Selection {
    let Selection::Text { anchor, focus } = selection else { return selection.clone() };
    let (mut anchor, mut focus) = (anchor.clone(), focus.clone());
    // What undoes a command goes from its last change to its first.
    for operation in undo.operations.iter().rev() {
        let Operation::ReplaceText { block, part, start, end, with } = operation else { continue };
        for place in [&mut anchor, &mut focus] {
            if place.block == *block && place.part == *part {
                place.offset = moved(place.offset, *start, with.len(), end - start);
            }
        }
    }
    Selection::Text { anchor, focus }
}

impl OpenDocument {
    /// Runs a command that a window asks for, as [`OpenDocument::run`]. After a find gave way to other
    /// words the caret is behind them: what is typed next takes nothing away.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::run`].
    pub fn run_asked(&mut self, command: Command, before: Option<Position>) -> Result<Done, EditError> {
        let replaces = matches!(command, Command::ReplaceFound { .. } | Command::ReplaceAll { .. });
        let done = self.run(command, before)?;
        let after = done.caret.clone().or_else(|| self.selection.focus().cloned());
        if let Some(caret) = after.filter(|_| replaces) {
            self.selection = Selection::caret(caret);
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::moved;

    #[test]
    fn a_place_follows_its_letters() {
        // "of seven" gives way to "of ten", at 5.
        assert_eq!(moved(3, 5, 8, 6), 3, "before");
        assert_eq!(moved(5, 5, 8, 6), 5, "at the start");
        assert_eq!(moved(7, 5, 8, 6), 7, "inside");
        assert_eq!(moved(12, 5, 8, 6), 11, "inside what is gone");
        assert_eq!(moved(13, 5, 8, 6), 11, "at the end");
        assert_eq!(moved(20, 5, 8, 6), 18, "after");
        assert_eq!(moved(5, 5, 0, 3), 5, "letters put at the caret by someone else stay after it");
    }
}
