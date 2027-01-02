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

use std::collections::BTreeSet;

use decker_doc::{Document, OperationError, Transaction};

use crate::folder::Folder;
use crate::open::Selection;
use crate::saving::SavedText;
use follow::Follower;

mod follow;

/// The step a script has open (`open/script.rs`): all it does until it ends is one undo.
#[derive(Debug)]
pub struct OpenStep {
    /// The depth of the history when it began.
    pub mark: usize,
    /// What it is called in the Edit menu.
    pub name: String,
    /// What the file held then, when nothing was unsaved.
    pub saved: Option<SavedText>,
}

/// A change to a file beside the document (a bibliography, a picture) that goes with a step: undoing
/// the step writes `before` in the file, redoing it writes `after`. `None` is "no file".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    /// The name of the file in the document's folder.
    pub name: String,
    /// What the file held before the change.
    pub before: Option<Vec<u8>>,
    /// What it holds after.
    pub after: Option<Vec<u8>>,
}

impl FileEdit {
    /// The change of a text.
    pub(crate) fn of_text(name: &str, before: Option<String>, after: String) -> FileEdit {
        FileEdit { name: name.to_string(), before: before.map(String::into_bytes), after: Some(after.into_bytes()) }
    }

    /// The name of the file and what it holds before the step is undone (or done again), if nobody
    /// else wrote it since.
    pub(crate) fn held(&self, undoing: bool) -> (&str, Option<&[u8]>) {
        (self.name.as_str(), if undoing { self.after.as_deref() } else { self.before.as_deref() })
    }

    /// The name of the file and what it holds once the step is undone, or done again.
    pub(crate) fn written(&self, undoing: bool) -> (String, Option<Vec<u8>>) {
        (self.name.clone(), if undoing { self.before.clone() } else { self.after.clone() })
    }
}

/// One thing that can be undone or redone.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// The transaction to apply: it undoes a command (on the undo stack) or does it
    /// again (on the redo stack).
    transaction: Transaction,
    /// What is selected once it is applied: what was selected before the command when
    /// undoing, what the command had left selected when redoing. [`Selection::Nothing`] leaves
    /// the selection as it is.
    selection: Selection,
    /// The files that changed with it.
    files: Vec<FileEdit>,
}

/// What undoing or redoing did.
#[derive(Debug, Clone, PartialEq)]
pub struct Stepped {
    /// The name of the command undone or redone: "Typing", "Merge cells".
    pub name: String,
    /// What to select; [`Selection::Nothing`] leaves the selection as it is.
    pub selection: Selection,
    /// The files to write because of the step: the name of each, and its new content (`None`
    /// removes it).
    pub files: Vec<(String, Option<Vec<u8>>)>,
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
    /// - `before` is what was selected before the command: undoing selects it again;
    /// - `continues` says the command goes on with the one before (the next letter of a
    ///   word): the two are then undone together.
    ///
    /// A new command empties what could be redone: the document took another road.
    pub fn did(&mut self, undo: Transaction, before: Selection, continues: bool) {
        self.redo.clear();
        match self.undo.last_mut() {
            // To undo both, the later command is undone first: its operations go in
            // front. What was selected before the first is selected again.
            Some(last) if continues && last.transaction.name == undo.name => {
                let earlier = std::mem::take(&mut last.transaction.operations);
                last.transaction.operations = undo.operations;
                last.transaction.operations.extend(earlier);
            }
            _ => self.undo.push(Step { transaction: undo, selection: before, files: Vec::new() }),
        }
    }

    /// Records a change of a file beside the document that was just made, together with the
    /// command that went with it, if any (`undo` has no operations when none did). It is
    /// a step of its own: it is never joined to typing.
    pub fn did_file(&mut self, undo: Transaction, before: Selection, file: FileEdit) {
        self.redo.clear();
        self.undo.push(Step { transaction: undo, selection: before, files: vec![file] });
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
        // Selected again is what was selected before the first of them that says: a file changed
        // with no command says nothing.
        let selected = later.iter().map(|step| &step.selection).find(|selection| **selection != Selection::Nothing);
        let selection = selected.cloned().unwrap_or_default();
        let files = joined(later.iter().flat_map(|step| step.files.clone()));
        // To undo them all, the last one is undone first.
        let operations = later.into_iter().rev().flat_map(|step| step.transaction.operations).collect();
        self.undo.push(Step { transaction: Transaction { name: name.to_string(), operations }, selection, files });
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

    /// The files the next undo (or redo) writes, each with what it holds if nobody else wrote it
    /// since; `None` is "no file".
    pub(crate) fn files_to_step(&self, undoing: bool) -> impl Iterator<Item = (&str, Option<&[u8]>)> {
        let step = if undoing { self.undo.last() } else { self.redo.last() };
        step.into_iter().flat_map(|step| &step.files).map(move |edit| edit.held(undoing))
    }

    /// Undoes the last command. `selection` is what is selected now: redoing selects it
    /// again. `None` when there is nothing to undo.
    ///
    /// # Errors
    ///
    /// [`OperationError`] if the transaction no longer applies, which would be a bug of
    /// decker: the document is then unchanged and the step is dropped.
    pub fn undo(&mut self, document: &mut Document, selection: Selection) -> Result<Option<Stepped>, OperationError> {
        step(&mut self.undo, &mut self.redo, document, selection, true)
    }

    /// Does again the last command undone. `selection` is what is selected now.
    ///
    /// # Errors
    ///
    /// As [`History::undo`].
    pub fn redo(&mut self, document: &mut Document, selection: Selection) -> Result<Option<Stepped>, OperationError> {
        step(&mut self.redo, &mut self.undo, document, selection, false)
    }
}

impl History {
    /// Follows the document when the chapters of these files were put in it anew, which is no step
    /// to undo: `before` is the document as it was, `after` as it is. What can be undone in the
    /// other chapters stays. The steps in the chapters replaced go, with those before them: they
    /// speak of words that are no more.
    pub(crate) fn chapters_replaced(&mut self, before: &Document, after: &Document, files: &BTreeSet<String>) {
        for stack in [&mut self.undo, &mut self.redo] {
            let mut follower = Follower::new(before, after, files);
            // From the last on, as undoing goes.
            let steps = std::mem::take(stack).into_iter().rev();
            let kept = steps.map_while(|step| {
                let transaction = follower.follow(step.transaction)?;
                Some(Step { transaction, ..step })
            });
            *stack = kept.collect();
            stack.reverse();
        }
    }
}

/// Applies the last step of a stack and puts its inverse on the other: undoing and
/// redoing are the same move in opposite directions.
fn step(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    document: &mut Document,
    selection: Selection,
    undoing: bool,
) -> Result<Option<Stepped>, OperationError> {
    let Some(Step { transaction, selection: back, files }) = from.pop() else { return Ok(None) };
    let name = transaction.name.clone();
    let inverse = document.apply_all(transaction)?;
    // A transaction gives back its inverse under its own name: "Typing" is undone and
    // redone as "Typing".
    // Each file goes back to what it held before, or forward to what it held after.
    let write = files.iter().map(|edit| edit.written(undoing)).collect();
    to.push(Step { transaction: Transaction { name: name.clone(), ..inverse }, selection, files });
    Ok(Some(Stepped { name, selection: back, files: write }))
}

/// Whether the files a step writes are as it left them. A sentence when someone else wrote one since:
/// these are written at once, not at the next save, and the step only knows the whole of what they held.
pub(crate) fn may_step<'a>(
    folder: &Folder,
    mut files: impl Iterator<Item = (&'a str, Option<&'a [u8]>)>,
    undoing: bool,
) -> Result<(), String> {
    files.try_for_each(|(name, held)| {
        let there = folder.bytes_beside(name).map_err(|error| error.to_string())?;
        if there.as_deref() == held {
            return Ok(());
        }
        let what = if undoing { "undo" } else { "redo" };
        Err(format!("Could not {what}: another program has changed {name} since."))
    })
}

/// The changes of files made one after the other, as one change of each file: from what it held
/// before the first to what it held after the last.
pub(crate) fn joined(edits: impl Iterator<Item = FileEdit>) -> Vec<FileEdit> {
    let mut files: Vec<FileEdit> = Vec::new();
    for edit in edits {
        match files.iter_mut().find(|earlier| earlier.name == edit.name) {
            Some(earlier) => earlier.after = edit.after,
            None => files.push(edit),
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_doc::edit::{Editor, Stamp};
    use decker_doc::{BlockId, BlockKind, Paragraph, Part, Position};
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
        history.did(change.undo, Selection::caret(before), joined);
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

        let after = Selection::caret(Position::body(block, 4));
        let undone = history.undo(&mut document, after.clone()).expect("it applies").expect("there is a step");
        assert_eq!(
            (words(&document, block).as_str(), undone.selection),
            ("", Selection::caret(Position::body(block, 0)))
        );
        assert_eq!((history.undo_name(), history.redo_name()), (None, Some("Typing")));

        let redone = history.redo(&mut document, Selection::Nothing).expect("it applies").expect("there is a step");
        assert_eq!((words(&document, block).as_str(), redone.selection), ("Deep", after));
        assert_eq!(history.redo(&mut document, Selection::Nothing), Ok(None));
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

        history.undo(&mut document, Selection::Nothing).expect("it applies");
        assert_eq!(words(&document, block), "Dee");
        let undone = history.undo(&mut document, Selection::Nothing).expect("it applies").expect("there is a step");
        assert_eq!(
            (words(&document, block).as_str(), undone.selection),
            ("", Selection::caret(Position::body(block, 0)))
        );
        history.redo(&mut document, Selection::Nothing).expect("it applies");
        assert_eq!(words(&document, block), "Dee");
    }

    #[test]
    fn a_new_command_empties_what_could_be_redone() {
        let (mut document, block) = document();
        let mut history = History::default();
        type_in(&mut document, &mut history, block, 0, "a", false);
        history.undo(&mut document, Selection::Nothing).expect("it applies");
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
        let undone = history.undo(&mut document, Selection::Nothing).expect("it applies").expect("there is a step");
        assert_eq!(
            (words(&document, block).as_str(), undone.selection),
            ("a", Selection::caret(Position::body(block, 1)))
        );
        assert_eq!(history.redo_name(), Some("A script"), "a step keeps its name");
        history.forget_redo();
        assert_eq!(history.redo(&mut document, Selection::Nothing), Ok(None));
        // Nothing since the mark: nothing is joined, and what was there keeps its name.
        history.join_since(depth, "Nothing");
        assert_eq!(history.undo_name(), Some("Typing"));
    }

    #[test]
    fn files_changed_in_one_step_all_go_back_and_all_come_again() {
        let mut document = document().0;
        let mut history = History::default();
        let edit = |name: &str, before: Option<&str>, after: &str| FileEdit {
            name: name.to_string(),
            before: before.map(|text| text.as_bytes().to_vec()),
            after: Some(after.as_bytes().to_vec()),
        };
        let edits = [
            edit("refs.bib", Some("one"), "two"),
            edit("notations.toml", None, "u"),
            edit("refs.bib", Some("two"), "three"),
        ];
        for edit in edits {
            history.did_file(Transaction { name: "One".to_string(), operations: vec![] }, Selection::Nothing, edit);
        }
        history.join_since(0, "A request");
        let written = |stepped: Option<Stepped>| {
            let files = stepped.expect("there is a step").files;
            files.into_iter().map(|(name, text)| (name, text.unwrap_or_default())).collect::<Vec<_>>()
        };
        let named = |bib: &str, notations: &str| {
            vec![("refs.bib".to_string(), bib.into()), ("notations.toml".to_string(), notations.into())]
        };
        assert_eq!(written(history.undo(&mut document, Selection::Nothing).expect("it applies")), named("one", ""));
        assert_eq!(written(history.redo(&mut document, Selection::Nothing).expect("it applies")), named("three", "u"));
    }
}
