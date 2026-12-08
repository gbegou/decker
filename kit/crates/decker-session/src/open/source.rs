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
    /// The document as source: the text that saving would write now.
    ///
    /// # Errors
    ///
    /// [`SourceError::Write`] when the document holds something the format cannot
    /// write.
    pub fn source(&self) -> Result<String, SourceError> {
        Ok(decker_doc::format::write(&self.document)?)
    }

    /// Makes the document the one `text` describes. `None` when the text describes the
    /// document as it is: nothing was changed, and there is nothing to undo.
    ///
    /// # Errors
    ///
    /// [`SourceError::Read`] when the text is not a document; the open document is
    /// then unchanged.
    pub fn set_source(&mut self, text: &str) -> Result<Option<Done>, SourceError> {
        let wanted = self.folder.parse(text, &self.companions.acronyms())?;
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let change = Editor::new(&mut self.document, stamp).rewrite(&wanted)?;
        if change.undo.operations.is_empty() {
            return Ok(None);
        }
        // The caret of the pages is not moved by an edit of the source; undoing puts
        // it back where it is now.
        let caret = self.selection().focus().cloned();
        self.history.did(change.undo, caret, false);
        let done = self.changed(None);
        // A block the selection was in may be gone.
        self.mend_selection();
        Ok(Some(done))
    }
}
