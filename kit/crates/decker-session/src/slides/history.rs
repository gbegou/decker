//! Undo and redo of a presentation.
//!
//! The same as a document's (`history.rs`, which explains it), with the presentation's
//! transactions, and with a whole [`Selection`] where a document keeps a caret: undoing
//! moving three elements selects the three again. The two are kept apart rather than
//! made one generic type: each is short, and reads without knowing the other.

use decker_slides::edit::Selection;
use decker_slides::{OperationError, Presentation, Transaction};

/// One thing that can be undone or redone.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// The transaction to apply: it undoes a command (on the undo stack) or does it
    /// again (on the redo stack).
    transaction: Transaction,
    /// What is selected once it is applied: what was selected before the command when
    /// undoing, what the command had left selected when redoing.
    selection: Selection,
}

/// What undoing or redoing did.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideStepped {
    /// The name of the command undone or redone: "Typing", "Align left".
    pub name: String,
    /// What to select.
    pub selection: Selection,
}

/// The undo and redo stacks of an open presentation.
#[derive(Debug, Clone, Default)]
pub struct SlideHistory {
    /// What can be undone, the latest last.
    undo: Vec<Step>,
    /// What was undone and can be done again, the latest last.
    redo: Vec<Step>,
}

impl SlideHistory {
    /// Records a command that was just done: `undo` undoes it, `before` was selected
    /// before it, and `continues` says it goes on with the one before (the next letter
    /// of a word), so that the two are undone together. A new command empties what
    /// could be redone.
    pub fn did(&mut self, undo: Transaction, before: Selection, continues: bool) {
        self.redo.clear();
        match self.undo.last_mut() {
            // The later command is undone first: its operations go in front. The
            // selection goes back to what it was before the first, and the step keeps
            // the name of the first (typing, then Backspace, is still "Typing").
            Some(last) if continues => {
                let earlier = std::mem::take(&mut last.transaction.operations);
                last.transaction.operations = undo.operations;
                last.transaction.operations.extend(earlier);
            }
            _ => self.undo.push(Step { transaction: undo, selection: before }),
        }
    }

    /// The name of the command undoing would undo; `None` when there is nothing.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|step| step.transaction.name.as_str())
    }

    /// The name of the command redoing would do again.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|step| step.transaction.name.as_str())
    }

    /// Undoes the last command. `selection` is what is selected now: redoing selects it
    /// again. `None` when there is nothing to undo.
    ///
    /// # Errors
    ///
    /// [`OperationError`] if the transaction no longer applies, which would be a bug of
    /// decker: the presentation is then unchanged and the step is dropped.
    pub fn undo(
        &mut self,
        presentation: &mut Presentation,
        selection: Selection,
    ) -> Result<Option<SlideStepped>, OperationError> {
        step(&mut self.undo, &mut self.redo, presentation, selection)
    }

    /// Does again the last command undone.
    ///
    /// # Errors
    ///
    /// As [`SlideHistory::undo`].
    pub fn redo(
        &mut self,
        presentation: &mut Presentation,
        selection: Selection,
    ) -> Result<Option<SlideStepped>, OperationError> {
        step(&mut self.redo, &mut self.undo, presentation, selection)
    }
}

/// Applies the last step of a stack and puts its inverse on the other.
fn step(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    presentation: &mut Presentation,
    selection: Selection,
) -> Result<Option<SlideStepped>, OperationError> {
    let Some(Step { transaction, selection: back }) = from.pop() else { return Ok(None) };
    let name = transaction.name.clone();
    let inverse = presentation.apply_all(transaction)?;
    to.push(Step { transaction: Transaction { name: name.clone(), ..inverse }, selection });
    // What was selected may be gone (a slide the undo took away).
    Ok(Some(SlideStepped { name, selection: back.kept(presentation) }))
}
