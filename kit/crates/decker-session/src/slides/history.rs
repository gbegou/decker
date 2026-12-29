//! Undo and redo of a presentation.
//!
//! The same as a document's (`history.rs`, which explains it), with the presentation's
//! transactions, and with a whole [`Selection`] where a document keeps a caret: undoing
//! moving three elements selects the three again. The two are kept apart rather than
//! made one generic type: each is short, and reads without knowing the other.

use decker_slides::edit::Selection;
use decker_slides::{OperationError, Presentation, Transaction};

use crate::history::{joined, FileEdit};

/// One thing that can be undone or redone.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// The transaction to apply: it undoes a command (on the undo stack) or does it
    /// again (on the redo stack).
    transaction: Transaction,
    /// What is selected once it is applied: what was selected before the command when
    /// undoing, what the command had left selected when redoing.
    selection: Selection,
    /// The files beside the presentation that changed with it.
    files: Vec<FileEdit>,
}

/// What undoing or redoing did.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideStepped {
    /// The name of the command undone or redone: "Typing", "Align left".
    pub name: String,
    /// What to select.
    pub selection: Selection,
    /// The files to write because of the step, as for a document's (see `Stepped::files`).
    pub files: Vec<(String, Option<Vec<u8>>)>,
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
            _ => self.undo.push(Step { transaction: undo, selection: before, files: Vec::new() }),
        }
    }

    /// Records a change of a file beside the presentation that was just made, as a step of its own:
    /// see [`crate::History::did_file`].
    pub fn did_file(&mut self, name: &str, selection: Selection, file: FileEdit) {
        self.redo.clear();
        let transaction = Transaction { name: name.to_string(), operations: Vec::new() };
        self.undo.push(Step { transaction, selection, files: vec![file] });
    }

    /// The files the next undo (or redo) writes, each with what it holds if nobody else wrote it
    /// since; `None` is "no file".
    pub(crate) fn files_to_step(&self, undoing: bool) -> impl Iterator<Item = (&str, Option<&[u8]>)> {
        let step = if undoing { self.undo.last() } else { self.redo.last() };
        step.into_iter().flat_map(|step| &step.files).map(move |edit| edit.held(undoing))
    }

    /// How many steps can be undone: a mark to give to [`SlideHistory::join_since`].
    pub fn depth(&self) -> usize {
        self.undo.len()
    }

    /// Makes one step, called `name`, of all the steps recorded since the history had
    /// `depth` steps: what a script did is undone in one go. The selection goes back to
    /// what it was before the first of them.
    pub fn join_since(&mut self, depth: usize, name: &str) {
        if self.undo.len() <= depth {
            return;
        }
        // `split_off` takes the steps from `depth` on out of the list.
        let later = self.undo.split_off(depth);
        let selection = later.first().map(|step| step.selection.clone()).unwrap_or_default();
        let files = joined(later.iter().flat_map(|step| step.files.clone()));
        // To undo them all, the last one is undone first.
        let operations = later.into_iter().rev().flat_map(|step| step.transaction.operations).collect();
        self.undo.push(Step { transaction: Transaction { name: name.to_string(), operations }, selection, files });
    }

    /// Forgets what could be redone: after a script took back a step that failed, the
    /// person has no use for redoing what never was.
    pub fn forget_redo(&mut self) {
        self.redo.clear();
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
        step(&mut self.undo, &mut self.redo, presentation, selection, true)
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
        step(&mut self.redo, &mut self.undo, presentation, selection, false)
    }
}

/// Applies the last step of a stack and puts its inverse on the other.
fn step(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    presentation: &mut Presentation,
    selection: Selection,
    undoing: bool,
) -> Result<Option<SlideStepped>, OperationError> {
    let Some(Step { transaction, selection: back, files }) = from.pop() else { return Ok(None) };
    let name = transaction.name.clone();
    let inverse = presentation.apply_all(transaction)?;
    let write = files.iter().map(|edit| edit.written(undoing)).collect();
    to.push(Step { transaction: Transaction { name: name.clone(), ..inverse }, selection, files });
    // What was selected may be gone (a slide the undo took away).
    Ok(Some(SlideStepped { name, selection: back.kept(presentation), files: write }))
}

#[cfg(test)]
mod tests {
    use decker_slides::{Operation, SlideAttrs, SlideId};

    use super::*;

    /// Names a slide and records the command.
    fn name(presentation: &mut Presentation, history: &mut SlideHistory, slide: SlideId, name: &str) {
        let attrs = SlideAttrs { name: name.to_string(), ..SlideAttrs::default() };
        let operations = vec![Operation::SetSlideAttrs { slide, attrs }];
        let undo = presentation.apply_all(Transaction { name: name.to_string(), operations }).expect("it applies");
        history.did(undo, Selection::default(), false);
    }

    #[test]
    fn what_a_script_did_is_one_step_and_what_it_took_back_cannot_be_redone() {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let mut history = SlideHistory::default();
        name(&mut presentation, &mut history, slide, "a");
        let depth = history.depth();
        name(&mut presentation, &mut history, slide, "b");
        name(&mut presentation, &mut history, slide, "c");
        history.join_since(depth, "A script");
        assert_eq!((history.depth(), history.undo_name()), (depth + 1, Some("A script")));
        history.undo(&mut presentation, Selection::default()).expect("it applies");
        assert_eq!(presentation.slides()[0].attrs.name, "a", "the last was undone first");
        assert_eq!(history.redo_name(), Some("A script"));
        history.forget_redo();
        assert_eq!(history.redo(&mut presentation, Selection::default()), Ok(None));
        // Nothing since the mark: nothing is joined, and what was there keeps its name.
        history.join_since(depth, "Nothing");
        assert_eq!(history.undo_name(), Some("a"));
    }
}
