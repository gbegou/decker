//! The open document as source: its Markdown text, read and written.
//!
//! A window can show the document as the text that is saved in its file, in a code
//! editor beside the pages. Both are views of the same open document:
//!
//! - [`OpenDocument::source`] gives the text of the document as it is now;
//! - [`OpenDocument::set_source`] takes the text the person typed, reads it as a
//!   document, and changes the open document into it (see
//!   [`Editor::rewrite`](decker_doc::edit::Editor::rewrite)). That is one command like
//!   the others: undo takes it back, the pages are typeset again.
//!
//! A text that cannot be read as a document (a header that is not valid TOML) changes
//! nothing: the pages keep showing the last text that could be read, and the window
//! is told why.

use decker_doc::edit::{EditError, Editor, Stamp};
use decker_doc::format::FormatError;

use super::{Done, OpenDocument};
use crate::folder::FolderError;

/// Why a source was not taken as the document.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// The text cannot be read as a document.
    #[error(transparent)]
    Read(#[from] FolderError),
    /// The document cannot be written as text.
    #[error(transparent)]
    Write(#[from] FormatError),
    /// The document could not be changed into the one that was read.
    #[error(transparent)]
    Edit(#[from] EditError),
}

impl OpenDocument {
    /// The document as source: the text that saving would write now. Of a chapter open alone, that
    /// of its file.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when the document holds something the format cannot
    /// write.
    pub fn source(&self) -> Result<String, SourceError> {
        Ok(self.text()?)
    }

    /// Makes the document the one `text` describes. `None` when the text describes the
    /// document as it is: nothing was changed, and there is nothing to undo.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when the text is not a document; the open document is
    /// then unchanged.
    pub fn set_source(&mut self, text: &str) -> Result<Option<Done>, SourceError> {
        let wanted = match self.chapter_alone().map(str::to_string) {
            Some(file) => self.wanted_alone(&file, text)?,
            None => self.folder.parse(text, &self.companions.acronyms())?,
        };
        self.turn_into(&wanted)
    }

    /// Shows what changed since an earlier text of the document (a version of its
    /// history): the document gets tracked changes that say what was written and what
    /// was removed since then (see [`decker_doc::diff`]). The person reviews them like
    /// any tracked change; undo takes the marks away in one step. `None` when nothing
    /// differs. `earlier` is the text of the whole document, also for a chapter open alone.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when the earlier text is not a document.
    pub fn show_changes_since(&mut self, earlier: &str) -> Result<Option<Done>, SourceError> {
        let mut before = self.folder.parse(earlier, &self.companions.acronyms())?;
        if let Some(file) = self.chapter_alone() {
            before = self.earlier_alone(file, &before)?;
        }
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let compared = decker_doc::diff(&before, &self.document, &stamp);
        self.turn_into(&compared)
    }

    /// The open document with the changes a co-author made in their copy, as tracked changes signed `author`:
    /// `base` is the text both started from, `theirs` the text received (see [`decker_doc::merge`]). Nothing is
    /// changed: this tells what receiving would do, and where both changed the same words.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when one of the texts is not a document.
    pub fn with_theirs(&self, base: &str, theirs: &str, author: &str) -> Result<decker_doc::Merged, SourceError> {
        let acronyms = self.companions.acronyms();
        let (base, theirs) = (self.folder.parse(base, &acronyms)?, self.folder.parse(theirs, &acronyms)?);
        Ok(decker_doc::merge(
            &base,
            &self.document,
            &theirs,
            &Stamp { author: author.to_string(), date: crate::clock::now() },
        ))
    }

    /// Receives the changes of a co-author: what they changed since `base` shows in
    /// the document as tracked changes signed `author`, to accept or reject. Where
    /// both changed the same words, their wording is the change and ours what
    /// rejecting it keeps. What they moved is moved. It is one step to undo. `None` when they changed nothing we do
    /// not have.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when one of the texts is not a document.
    pub fn receive(&mut self, base: &str, theirs: &str, author: &str) -> Result<Option<Done>, SourceError> {
        let merged = self.with_theirs(base, theirs, author)?;
        self.turn_into(&merged.document)
    }

    /// Changes the document into `wanted`, as one command that undo takes back. `None`
    /// when the document is `wanted` already.
    fn turn_into(&mut self, wanted: &decker_doc::Document) -> Result<Option<Done>, SourceError> {
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let change = Editor::new(&mut self.document, stamp).rewrite(wanted)?;
        self.document.put_right.clone_from(&wanted.put_right);
        if change.undo.operations.is_empty() {
            return Ok(None);
        }
        // The caret of the pages is not moved by such a change; undoing puts it back
        // where it is now.
        let selected = self.selection().clone();
        self.history.did(change.undo, selected, false);
        let done = self.changed(None);
        // A block the selection was in may be gone.
        self.mend_selection();
        Ok(Some(done))
    }
}
