//! The files of a document: read, saved, and a recovery copy.
//!
//! A document is a folder (see `docs/dev/architecture.md`): `document.md`, and beside it
//! what the text uses, the notations, the bibliography files, the pictures. This module is
//! the only place of the session that touches the disk.
//!
//! Two rules protect a person's work:
//!
//! - **A save never leaves half a file.** The text is written to a file beside the
//!   document, which then takes its place in one step of the system (a *rename*). A crash
//!   or a full disk leaves the old file whole.
//! - **Work that is not saved yet is not lost in a crash.** While a document has changes,
//!   a recovery copy is written beside it now and then; it is removed by a save. A
//!   recovery copy found when opening means the last run did not end well, and the person
//!   is offered its text.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use decker_doc::format::FormatError;
use decker_doc::Document;

/// The name of the file of a document in its folder.
pub const DOCUMENT_FILE: &str = "document.md";

/// Why a document could not be opened or saved.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    /// A file could not be read or written: it is not there, the disk is full, the
    /// system refuses.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file is there but is not a document decker can read.
    #[error("{path}: {source}")]
    Format {
        /// The file.
        path: String,
        /// What is wrong with it.
        source: FormatError,
    },
}

/// Where a document lives on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// The folder.
    folder: PathBuf,
    /// The file of the text, in that folder.
    file: PathBuf,
}

impl Folder {
    /// The folder of a document, from what a person points at: the folder itself, or the
    /// file of the text inside it (which need not be called `document.md`).
    ///
    /// ```
    /// use decker_session::Folder;
    /// use std::path::Path;
    ///
    /// let folder = Folder::at(Path::new("thesis/chapter.md"));
    /// assert_eq!(folder.path(), Path::new("thesis"));
    /// assert_eq!(folder.file(), Path::new("thesis/chapter.md"));
    /// ```
    pub fn at(path: &Path) -> Folder {
        if path.is_dir() {
            return Folder { folder: path.to_path_buf(), file: path.join(DOCUMENT_FILE) };
        }
        // A file named without a folder (`paper.md`) is in the current one, written `.`.
        let folder = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
        Folder { folder: folder.to_path_buf(), file: path.to_path_buf() }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.folder
    }

    /// The file of the text.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Reads the document. `acronyms` are the names of the acronyms of its notations:
    /// they tell `@dns` the acronym from `@dns` the work cited.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read or is not a document.
    pub fn read(&self, acronyms: &BTreeSet<String>) -> Result<Document, FolderError> {
        let text = std::fs::read_to_string(&self.file).map_err(|source| self.io(&self.file, source))?;
        self.parse(&text, acronyms)
    }

    /// Reads a document from its text, as [`Folder::read`] does from the file: used for
    /// the text of a recovery copy.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when the text is not a document.
    pub fn parse(&self, text: &str, acronyms: &BTreeSet<String>) -> Result<Document, FolderError> {
        decker_doc::format::read(text, acronyms)
            .map_err(|source| FolderError::Format { path: self.file.display().to_string(), source })
    }

    /// Saves the document, and removes the recovery copy: nothing is unsaved any more.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the file that was there is then
    /// left as it was.
    pub fn save(&self, document: &Document) -> Result<(), FolderError> {
        let text = decker_doc::format::write(document)
            .map_err(|source| FolderError::Format { path: self.file.display().to_string(), source })?;
        let beside = self.beside("saving");
        std::fs::write(&beside, text).map_err(|source| self.io(&beside, source))?;
        std::fs::rename(&beside, &self.file).map_err(|source| self.io(&self.file, source))?;
        self.forget_recovery();
        Ok(())
    }

    /// When the file of the text was last written, by this program or another; `None`
    /// when there is no file. Comparing two of these tells that someone else changed the
    /// file.
    pub fn changed(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.file).and_then(|metadata| metadata.modified()).ok()
    }

    /// Writes the recovery copy: the document as it is now, unsaved changes included.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when it cannot be written.
    pub fn keep_recovery(&self, document: &Document) -> Result<(), FolderError> {
        let text = decker_doc::format::write(document)
            .map_err(|source| FolderError::Format { path: self.file.display().to_string(), source })?;
        let copy = self.beside("recovery");
        std::fs::write(&copy, text).map_err(|source| self.io(&copy, source))
    }

    /// The text of the recovery copy, when there is one and it differs from the saved
    /// file: the work the last run did not save.
    pub fn recovery(&self) -> Option<String> {
        let copy = std::fs::read_to_string(self.beside("recovery")).ok()?;
        let saved = std::fs::read_to_string(&self.file).unwrap_or_default();
        (copy != saved).then_some(copy)
    }

    /// Removes the recovery copy, if there is one.
    pub fn forget_recovery(&self) {
        // Nothing to do about a failure: the copy is looked at again at the next opening.
        let _ = std::fs::remove_file(self.beside("recovery"));
    }

    /// A file beside the text, for a purpose: `document.md` gives `.document.md.recovery`.
    /// The dot hides it in file listings.
    fn beside(&self, purpose: &str) -> PathBuf {
        let name = self.file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        self.file.with_file_name(format!(".{name}.{purpose}"))
    }

    /// An error of the system about a file.
    fn io(&self, path: &Path, source: std::io::Error) -> FolderError {
        FolderError::Io { path: path.display().to_string(), source }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_doc::{BlockKind, Paragraph};
    use decker_text::Text;

    /// A document with one paragraph.
    fn document(words: &str) -> Document {
        let mut document = Document::new();
        document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(words) }));
        document
    }

    #[test]
    fn a_saved_document_is_read_back_and_no_file_is_left_beside_it() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(place.path());
        folder.save(&document("Deep water.")).expect("it is saved");
        let back = folder.read(&BTreeSet::new()).expect("it is read");
        assert_eq!(decker_doc::format::write(&back).expect("it is written"), "Deep water.\n");
        let names: Vec<_> = std::fs::read_dir(place.path()).expect("the folder").flatten().collect();
        assert_eq!(names.len(), 1, "only document.md: {names:?}");
    }

    #[test]
    fn a_recovery_copy_is_found_until_the_document_is_saved() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(&place.path().join(DOCUMENT_FILE));
        folder.save(&document("Saved.")).expect("it is saved");
        assert_eq!(folder.recovery(), None);

        folder.keep_recovery(&document("Saved. And more.")).expect("the copy is written");
        assert_eq!(folder.recovery().as_deref(), Some("Saved.\nAnd more.\n"), "one sentence per line");

        // A copy that says the same as the file is no work to recover.
        folder.keep_recovery(&document("Saved.")).expect("the copy is written");
        assert_eq!(folder.recovery(), None);

        folder.keep_recovery(&document("Unsaved.")).expect("the copy is written");
        folder.save(&document("Saved again.")).expect("it is saved");
        assert_eq!(folder.recovery(), None);
    }

    #[test]
    fn a_missing_or_unreadable_document_is_an_error_that_names_the_file() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(place.path());
        let missing = folder.read(&BTreeSet::new()).expect_err("there is no file");
        assert!(missing.to_string().contains(DOCUMENT_FILE), "{missing}");

        std::fs::write(folder.file(), "+++\ntitle = \n+++\n").expect("the file is written");
        let wrong = folder.read(&BTreeSet::new()).expect_err("the header is not valid");
        assert!(matches!(wrong, FolderError::Format { .. }));
    }
}
