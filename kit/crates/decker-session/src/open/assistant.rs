//! What an assistant needs of an open document: a whole request made as one command under
//! another name than the person's, or shown as changes to accept.
//!
//! An assistant (see `docs/manual/src/assistant.md`) works out what it wants on a copy of the document
//! ([`Draft`]), on the thread of the session, so that nothing the person types can come in
//! between. The draft then becomes one step of undo.

use decker_doc::edit::{Command, Draft, EditError, Editor, Stamp};

use super::follow::followed;
use super::{Done, OpenDocument};

impl OpenDocument {
    /// Makes the changes of a draft of this document, as one step of undo called `name`.
    /// `propose` shows them as tracked changes signed `author`, which the person accepts or
    /// rejects; so does a document that tracks changes, whatever is asked. `None` when the
    /// draft changes nothing.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the draft is not one of this document, or changes what is of the whole
    /// document in a chapter open alone.
    pub fn take_draft(
        &mut self,
        name: &str,
        draft: Draft,
        author: &str,
        propose: bool,
    ) -> Result<Option<Done>, EditError> {
        self.refuse_draft(draft.document())?;
        let stamp = Stamp { author: author.to_string(), date: crate::clock::now() };
        let tracked = propose || self.document.meta.track_changes;
        let mut editor = Editor::new(&mut self.document, stamp);
        let change = if tracked { editor.propose(name, &draft)? } else { editor.make(name, draft)? };
        if change.undo.operations.is_empty() {
            return Ok(None);
        }
        let selected = self.selection().clone();
        self.selection = followed(&selected, &change.undo);
        self.history.did(change.undo, selected, false);
        let done = self.changed(None);
        // A block the selection was in may be gone.
        self.mend_selection();
        Ok(Some(done))
    }

    /// Runs commands signed by someone else than the person whose document it is, as one step
    /// of undo called `name`: a comment an assistant writes says who wrote it. `None` when
    /// there is no command.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::run`]: the commands before the one refused stay made, and can be
    /// undone.
    pub fn review_signed(
        &mut self,
        name: &str,
        commands: Vec<Command>,
        author: &str,
    ) -> Result<Option<Done>, EditError> {
        let (depth, person) = (self.history.depth(), std::mem::replace(&mut self.author, author.to_string()));
        let mut done = Ok(None);
        for command in commands {
            done = self.run(command, None).map(Some);
            if done.is_err() {
                break;
            }
        }
        self.author = person;
        self.history.join_since(depth, name);
        done
    }

    /// Gives the last step of undo another name: a request made of one command that names
    /// itself (a change to the bibliography) is found in the Edit menu under the name of the
    /// request.
    pub fn name_last_step(&mut self, name: &str) {
        let depth = self.history.depth();
        if depth > 0 {
            self.history.join_since(depth - 1, name);
        }
    }

    /// The name of the step that undo would take back; `None` when there is none.
    pub fn undo_name(&self) -> Option<&str> {
        self.history.undo_name()
    }

    /// The name of the step that redo would do again; `None` when there is none.
    pub fn redo_name(&self) -> Option<&str> {
        self.history.redo_name()
    }
}
