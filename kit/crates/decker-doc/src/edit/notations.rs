//! A notation or an acronym renamed: every use of it follows.
//!
//! The files that define them (`notations.toml`, `acronyms.toml`) belong to the session, which
//! changes the definition; this changes the document, in one step of undo. A notation is looked for
//! in the formulas only, as a whole name: renaming `vel` leaves `velocity` and the sentences alone.

use decker_science::notations::rename_in_formula;
use decker_text::{InlineKind, Text};

use super::{Change, EditError, Editor};
use crate::block::BlockKind;
use crate::operation::Operation;

impl Editor<'_> {
    /// Renames a notation or an acronym in the formulas and the text: each use of the name
    /// `from` in a formula (displayed or in a line) and each acronym of that key takes the
    /// name `to`. One step of undo, even when nothing uses the name.
    ///
    /// # Errors
    ///
    /// None is expected: the uses are found in the document itself.
    pub fn rename_notation(&mut self, from: &str, to: &str) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for block in self.document.blocks() {
            if let BlockKind::Equation(equation) = &block.kind {
                if let Some(source) = rename_in_formula(&equation.source, from, to) {
                    let kind = BlockKind::Equation(crate::block::Equation { source, ..equation.clone() });
                    operations.push(Operation::SetKind { block: block.id, kind });
                }
            }
        }
        for spot in self.document.notation_spots() {
            let mut inline = spot.inline;
            let changed = match &mut inline.kind {
                InlineKind::Math(math) => match rename_in_formula(&math.source, from, to) {
                    Some(source) => {
                        math.source = source;
                        true
                    }
                    None => false,
                },
                InlineKind::Acronym(acronym) if acronym.key == from => {
                    acronym.key = to.to_string();
                    true
                }
                _ => false,
            };
            if changed {
                operations.push(Operation::ReplaceText {
                    block: spot.at.block,
                    part: spot.at.part,
                    start: spot.at.offset,
                    end: spot.at.offset + 1,
                    with: Text::from_inlines(vec![inline]),
                });
            }
        }
        self.commit("Rename notation", operations, None)
    }
}
