//! Undo and redo.
//!
//! Every command gives back the [`Transaction`] that undoes it
//! ([`decker_doc::edit::Change::undo`]). The history keeps those in a stack; undoing
//! applies the last one, which gives back the transaction that does the command again,
//! and that one goes on the stack of things to redo.
//!
//! Letters typed one after the other are one step: nobody wants to undo a sentence
//! letter by letter. The session says when a command continues the one before
//! ([`History::did`], `continues`).

use decker_doc::{Document, OperationError, Position, Transaction};

/// A change to a file beside the document (a bibliography) that goes with a step: undoing
/// the step writes `before` in the file, redoing it writes `after`. `None` is "no file".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    /// The name of the file in the document's folder.
    pub name: String,
    /// What the file held before the change.
    pub before: Option<String>,
    /// What it holds after.
    pub after: Option<String>,
}

/// One thing that can be undone or redone.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// The transaction to apply: it undoes a command (on the undo stack) or does it
    /// again (on the redo stack).
    transaction: Transaction,
    /// Where the caret goes once it is applied: back where it was before the command
    /// when undoing, where the command had left it when redoing.
    caret: Option<Position>,
    /// The file that changed with it, if one did.
    file: Option<FileEdit>,
}

/// What undoing or redoing did.
#[derive(Debug, Clone, PartialEq)]
pub struct Stepped {
    /// The name of the command undone or redone: "Typing", "Merge cells".
    pub name: String,
    /// Where the caret goes.
    pub caret: Option<Position>,
    /// A file to write because of the step: its name, and its new text (`None` removes
    /// it).
    pub file: Option<(String, Option<String>)>,
}

/// The undo and redo stacks of an open document.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// What can be undone, the latest last.
    undo: Vec<Step>,
    /// What was undone and can be done again, the latest last.
    redo: Vec<Step>,
}

impl History {
    /// Records a command that was just done.
    ///
    /// - `undo` is the transaction that undoes it;
    /// - `before` is where the caret was before the command: undoing puts it back;
    /// - `continues` says the command goes on with the one before (the next letter of a
    ///   word): the two are then undone together.
    ///
    /// A new command empties what could be redone: the document took another road.
    pub fn did(&mut self, undo: Transaction, before: Option<Position>, continues: bool) {
        self.redo.clear();
        match self.undo.last_mut() {
            // To undo both, the later command is undone first: its operations go in
            // front. The caret goes back to where it was before the first.
            Some(last) if continues && last.transaction.name == undo.name => {
                let earlier = std::mem::take(&mut last.transaction.operations);
                last.transaction.operations = undo.operations;
                last.transaction.operations.extend(earlier);
            }
            _ => self.undo.push(Step { transaction: undo, caret: before, file: None }),
        }
    }

    /// Records a change of a file beside the document that was just made, together with the
    /// command that went with it, if any (`undo` has no operations when none did). It is
    /// a step of its own: it is never joined to typing.
    pub fn did_file(&mut self, undo: Transaction, before: Option<Position>, file: FileEdit) {
        self.redo.clear();
        self.undo.push(Step { transaction: undo, caret: before, file: Some(file) });
    }

    /// How many steps can be undone: a mark to give to [`History::join_since`].
    pub fn depth(&self) -> usize {
        self.undo.len()
    }

    /// Makes one step, called `name`, of all the steps recorded since the history had
    /// `depth` steps: something the person did in one gesture (a paste) that took
    /// several commands is undone in one go.
    pub fn join_since(&mut self, depth: usize, name: &str) {
        if self.undo.len() <= depth {
            return;
        }
        // `split_off` takes the steps from `depth` on out of the list.
        let later = self.undo.split_off(depth);
        // The caret goes back to where it was before the first of them.
        let caret = later.first().and_then(|step| step.caret.clone());
        let file = later.iter().find_map(|step| step.file.clone());
        // To undo them all, the last one is undone first.
        let operations = later.into_iter().rev().flat_map(|step| step.transaction.operations).collect();
        self.undo.push(Step { transaction: Transaction { name: name.to_string(), operations }, caret, file });
    }

    /// Forgets what could be redone. After a script undid a failed step: the person has no
    /// use for redoing what never was.
    pub fn forget_redo(&mut self) {
        self.redo.clear();
    }

    /// The name of the command undoing would undo, for the Edit menu ("Undo Typing");
    /// `None` when there is nothing to undo.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|step| step.transaction.name.as_str())
    }

    /// The name of the command redoing would do again.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|step| step.transaction.name.as_str())
    }

    /// Undoes the last command. `caret` is where the caret is now: redoing puts it back
    /// there. `None` when there is nothing to undo.
    ///
    /// # Errors
    ///
    /// [`OperationError`] if the transaction no longer applies, which would be a bug of
    /// decker: the document is then unchanged and the step is dropped.
    pub fn undo(
        &mut self,
        document: &mut Document,
        caret: Option<Position>,
    ) -> Result<Option<Stepped>, OperationError> {
        step(&mut self.undo, &mut self.redo, document, caret, true)
    }

    /// Does again the last command undone. `caret` is where the caret is now.
    ///
    /// # Errors
    ///
    /// As [`History::undo`].
    pub fn redo(
        &mut self,
        document: &mut Document,
        caret: Option<Position>,
    ) -> Result<Option<Stepped>, OperationError> {
        step(&mut self.redo, &mut self.undo, document, caret, false)
    }
}

/// Applies the last step of a stack and puts its inverse on the other: undoing and
/// redoing are the same move in opposite directions.
fn step(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    document: &mut Document,
    caret: Option<Position>,
    undoing: bool,
) -> Result<Option<Stepped>, OperationError> {
    let Some(Step { transaction, caret: back, file }) = from.pop() else { return Ok(None) };
    let name = transaction.name.clone();
    let inverse = document.apply_all(transaction)?;
    // A transaction gives back its inverse under its own name: "Typing" is undone and
    // redone as "Typing".
    // The file goes back to what it held before, or forward to what it held after.
    let write = file.as_ref().map(|edit| {
        let text = if undoing { edit.before.clone() } else { edit.after.clone() };
        (edit.name.clone(), text)
    });
    to.push(Step { transaction: Transaction { name: name.clone(), ..inverse }, caret, file });
    Ok(Some(Stepped { name, caret: back, file: write }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_doc::edit::{Editor, Stamp};
    use decker_doc::{BlockId, BlockKind, Paragraph, Part};
    use decker_text::Text;

    /// A document with one empty paragraph.
    fn document() -> (Document, BlockId) {
        let mut document = Document::new();
        let block = document.push(BlockKind::Paragraph(Paragraph::default()));
        (document, block)
    }

    /// Types words at an offset and records the command.
    fn type_in(document: &mut Document, history: &mut History, block: BlockId, at: usize, words: &str, joined: bool) {
        let before = Position::body(block, at);
        let change = Editor::new(document, Stamp::default()).insert(&before, Text::plain(words)).expect("typed");
        history.did(change.undo, Some(before), joined);
    }

    /// The words of the paragraph.
    fn words(document: &Document, block: BlockId) -> String {
        document.text(block, &Part::Body).map(Text::to_plain).unwrap_or_default()
    }

    #[test]
    fn a_command_is_undone_and_done_again_with_the_caret_where_it_was() {
        let (mut document, block) = document();
        let mut history = History::default();
        type_in(&mut document, &mut history, block, 0, "Deep", false);
        assert_eq!(history.undo_name(), Some("Typing"));

        let after = Some(Position::body(block, 4));
        let undone = history.undo(&mut document, after.clone()).expect("it applies").expect("there is a step");
        assert_eq!((words(&document, block).as_str(), undone.caret), ("", Some(Position::body(block, 0))));
        assert_eq!((history.undo_name(), history.redo_name()), (None, Some("Typing")));

        let redone = history.redo(&mut document, None).expect("it applies").expect("there is a step");
        assert_eq!((words(&document, block).as_str(), redone.caret), ("Deep", after));
        assert_eq!(history.redo(&mut document, None), Ok(None));
    }

    #[test]
    fn letters_typed_in_a_row_are_undone_together() {
        let (mut document, block) = document();
        let mut history = History::default();
        type_in(&mut document, &mut history, block, 0, "D", false);
        type_in(&mut document, &mut history, block, 1, "e", true);
        type_in(&mut document, &mut history, block, 2, "e", true);
        type_in(&mut document, &mut history, block, 3, "p", false);
        assert_eq!(words(&document, block), "Deep");

        history.undo(&mut document, None).expect("it applies");
        assert_eq!(words(&document, block), "Dee");
        let undone = history.undo(&mut document, None).expect("it applies").expect("there is a step");
        assert_eq!((words(&document, block).as_str(), undone.caret), ("", Some(Position::body(block, 0))));
        history.redo(&mut document, None).expect("it applies");
        assert_eq!(words(&document, block), "Dee");
    }

    #[test]
    fn a_new_command_empties_what_could_be_redone() {
        let (mut document, block) = document();
        let mut history = History::default();
        type_in(&mut document, &mut history, block, 0, "a", false);
        history.undo(&mut document, None).expect("it applies");
        type_in(&mut document, &mut history, block, 0, "b", false);
        assert_eq!(history.redo_name(), None);
    }

    #[test]
    fn what_a_script_did_is_one_step_and_what_it_took_back_cannot_be_redone() {
        let (mut document, block) = document();
        let mut history = History::default();
        type_in(&mut document, &mut history, block, 0, "a", false);
        let depth = history.depth();
        type_in(&mut document, &mut history, block, 1, "b", false);
        type_in(&mut document, &mut history, block, 2, "c", false);
        history.join_since(depth, "A script");
        assert_eq!((history.depth(), history.undo_name()), (depth + 1, Some("A script")));
        let undone = history.undo(&mut document, None).expect("it applies").expect("there is a step");
        assert_eq!((words(&document, block).as_str(), undone.caret), ("a", Some(Position::body(block, 1))));
        assert_eq!(history.redo_name(), Some("A script"), "a step keeps its name");
        history.forget_redo();
        assert_eq!(history.redo(&mut document, None), Ok(None));
        // Nothing since the mark: nothing is joined, and what was there keeps its name.
        history.join_since(depth, "Nothing");
        assert_eq!(history.undo_name(), Some("Typing"));
    }
}
