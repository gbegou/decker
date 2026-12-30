//! The files of a document or a presentation: read and saved.
//!
//! A document is a folder (see `docs/dev/architecture/files.md`): `document.md`, and beside it
//! what the text uses, the notations, the bibliography files, the pictures. A
//! presentation is the same with `presentation.toml`. This module names those files, reads and
//! writes them, for both; the pictures are in `folder/pictures.rs`. A document with chapters in
//! files of their own is written by `on_disk.rs`, which knows what each held.
//!
//! Two rules protect a person's work:
//!
//! - **A save never leaves half a file.** The text is written to a file beside the
//!   document, which then takes its place in one step of the system (`put_whole.rs`). A crash
//!   or a full disk leaves the old file whole.
//! - **Work that is not saved yet is not lost in a crash.** While a document has changes,
//!   a recovery copy is written now and then, on this computer; it is removed by a save. A
//!   recovery copy found when opening means the last run did not end well, and the person
//!   is offered its text (`recovery.rs`, and `saving.rs` for when).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_doc::format::{ChapterFault, FormatError};
use decker_doc::{BlockKind, Document, Paragraph};
use decker_science::values::VALUES_FILE;
use decker_text::Text;

use crate::on_disk::OnDisk;
use crate::put_whole::put_whole;
use crate::recovery::Copies;
pub(crate) use crate::written::Written;

mod pictures;
mod told;

pub use pictures::PICTURES_FOLDER;

/// The name of the file of a document in its folder.
pub const DOCUMENT_FILE: &str = "document.md";

/// The name of the file of a presentation in its folder.
pub const PRESENTATION_FILE: &str = decker_slides::format::FILE_NAME;

/// Whether a path names a presentation: a folder that holds a `presentation.toml`, or
/// that file itself.
///
/// ```
/// use decker_session::is_presentation;
/// use std::path::Path;
///
/// assert!(is_presentation(Path::new("talk/presentation.toml")));
/// assert!(!is_presentation(Path::new("paper/document.md")));
/// ```
pub fn is_presentation(path: &Path) -> bool {
    if path.is_dir() {
        return path.join(PRESENTATION_FILE).is_file();
    }
    path.file_name().is_some_and(|name| name == PRESENTATION_FILE)
}

/// Why a document could not be opened or saved.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    /// A file could not be read or written: it is not there, the disk is full, the
    /// system refuses.
    #[error("{}", decker_disk::refused(.path, .source))]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// A new document was asked for where there is one already.
    #[error("{path} already holds a document. Choose another folder.")]
    Taken {
        /// The file of the document that is there.
        path: String,
    },
    /// Someone else wrote the file since it was read or written here: saving would erase what
    /// they did.
    #[error("{path} has changed on disk since you opened it.")]
    Changed {
        /// The file.
        path: String,
    },
    /// A chapter was to be written in a file that decker did not read: what is in it would be
    /// lost.
    #[error(
        "Could not save: {path} is in the folder already, and is no chapter of this document. Give the \
         chapter's file another name, or move that file, then save again."
    )]
    NotOurs {
        /// The file.
        path: String,
    },
    /// Something was typed in the place of a chapter whose file could not be read.
    #[error(
        "Could not save: {path} {fault}, so nothing can be written in it. Put the file right, or keep the \
         chapter in another file, then save again."
    )]
    NotRead {
        /// The file.
        path: String,
        /// Why it was not read.
        fault: ChapterFault,
    },
    /// A chapter was to be opened alone whose document has no such chapter any more: written in the
    /// file, the work would be in no document.
    #[error("{path} is not a chapter of {main}. Open {main}, and add the chapter to it.")]
    NotAChapter {
        /// The file of the chapter.
        path: String,
        /// That of the document.
        main: String,
    },
    /// A chapter was to be opened alone and its file cannot be read.
    #[error("Could not open the chapter: {path} {fault}.")]
    ChapterUnread {
        /// The file of the chapter.
        path: String,
        /// Why it was not read.
        fault: ChapterFault,
    },
    /// The file is there but is not a document decker can read.
    #[error("{path}: {source}")]
    Format {
        /// The file.
        path: String,
        /// What is wrong with it.
        source: FormatError,
    },
    /// The file is there but is not a presentation decker can read.
    #[error("{path}: {source}")]
    Slides {
        /// The file.
        path: String,
        /// What is wrong with it.
        source: decker_slides::format::FormatError,
    },
    /// A file given as a picture does not have the name of one (`.png`, `.jpg`…).
    #[error("{0} is not a supported picture. Use PNG, JPEG, GIF, WebP, SVG or PDF.")]
    NotPicture(String),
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

    /// The folder of a presentation, from what a person points at: the folder itself, or
    /// its `presentation.toml`.
    ///
    /// ```
    /// use decker_session::Folder;
    /// use std::path::Path;
    ///
    /// let folder = Folder::of_presentation(Path::new("talk/presentation.toml"));
    /// assert_eq!(folder.path(), Path::new("talk"));
    /// ```
    pub fn of_presentation(path: &Path) -> Folder {
        if path.is_dir() {
            return Folder { folder: path.to_path_buf(), file: path.join(PRESENTATION_FILE) };
        }
        Folder::at(path)
    }

    /// Makes a new document: a folder with a `document.md` that holds a title and an
    /// empty paragraph to start writing in. The folder is made if it is not there.
    ///
    /// ```
    /// use decker_session::Folder;
    ///
    /// let home = tempfile::tempdir()?;
    /// let folder = Folder::create(&home.path().join("paper"), "On tanks")?;
    /// let document = folder.read(&Default::default())?;
    /// assert_eq!(document.meta.title.to_plain(), "On tanks");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`FolderError::Taken`] when the folder already holds a document: a new document
    /// never replaces one. [`FolderError::Io`] when the folder or the file cannot be
    /// written.
    pub fn create(path: &Path, title: &str) -> Result<Folder, FolderError> {
        Folder::create_with(path, title, &decker_layout::Starting::default())
    }

    /// Like [`Folder::create`], for a document that starts in the language and on the paper of
    /// `starting` (what [`decker_layout::starting_for`] says of the person's locale). Only a
    /// new document looks at this; opening one never changes its language or paper.
    ///
    /// # Errors
    ///
    /// The same as [`Folder::create`].
    pub fn create_with(path: &Path, title: &str, starting: &decker_layout::Starting) -> Result<Folder, FolderError> {
        let folder = Folder { folder: path.to_path_buf(), file: path.join(DOCUMENT_FILE) };
        if folder.file.exists() {
            return Err(FolderError::Taken { path: folder.file.display().to_string() });
        }
        std::fs::create_dir_all(path).map_err(|source| folder.io(path, source))?;
        let mut document = Document::new();
        document.meta.title = Text::plain(title);
        document.meta.language = starting.language.clone();
        if let Some(base) = decker_layout::newest_base(starting.base) {
            document.layout = base.clone();
        }
        document.push(BlockKind::Paragraph(Paragraph::default()));
        folder.save(&document)?;
        Ok(folder)
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.folder
    }

    /// The file of the text.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Reads the document, with the chapters that are in files of their own. `acronyms` are the names
    /// of the acronyms of its notations: they tell `@dns` the acronym from `@dns` the work cited.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read or is not a document.
    pub fn read(&self, acronyms: &BTreeSet<String>) -> Result<Document, FolderError> {
        let (text, _) = OnDisk::read(self)?;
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

    /// Writes a new document. A file that is in the folder is not written over, but for the text of
    /// the document.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the file that was there is then
    /// left as it was.
    pub fn save(&self, document: &Document) -> Result<(), FolderError> {
        // One stopped half way leaves a copy of the whole beside it, as every save does.
        let mut copies = Copies::of(self, None);
        OnDisk::default().save(self, document, true, &mut copies)?;
        copies.forget();
        Ok(())
    }

    /// Reads the text of the file, whatever it holds: a presentation reads its own this
    /// way. That of a document has not the chapters that are in files of their own.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be read.
    pub fn read_text(&self) -> Result<String, FolderError> {
        std::fs::read_to_string(&self.file).map_err(|source| self.io(&self.file, source))
    }

    /// Saves a text as the file, never leaving half of it (see the top of this module): that of a
    /// presentation, which is one file.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be written; the file that was there is
    /// then left as it was.
    pub fn save_text(&self, text: &str) -> Result<(), FolderError> {
        // The folder may have been renamed or moved while the document is open.
        std::fs::create_dir_all(&self.folder).map_err(|source| self.io(&self.folder, source))?;
        put_whole(&self.file, text.as_bytes(), true).map_err(|source| self.io(&self.file, source))
    }

    /// The version of the file of the text, written by this program or another; `None`
    /// when there is no file. Comparing two of these tells that someone else changed the
    /// file, which is read for it each time.
    pub(crate) fn changed(&self) -> Option<Written> {
        Written::now(&self.file)
    }

    /// The version of a file of the folder, read each time; `None` when there is none.
    pub(crate) fn written(&self, name: &str) -> Option<Written> {
        Written::now(&self.folder.join(name))
    }

    /// The version of a file of the folder, for a look now and then.
    pub(crate) fn seen(&self, name: &str) -> Option<Written> {
        Written::of(&self.folder.join(name))
    }

    /// The version of each file a document or a presentation reads, for a look now and then: its own
    /// file, the notations, the named values, the bibliography files named, the Typst definitions, the font files of
    /// `fonts/` (`None` for a file that is not there). Two of these lists that differ tell that
    /// something changed outside decker.
    pub(crate) fn stamps(&self, bibliography: &[String]) -> Vec<Option<Written>> {
        let written = |name: &str| self.seen(name);
        let mut stamps = vec![Written::of(&self.file), written(decker_science::notations::NOTATIONS_FILE)];
        stamps.extend(bibliography.iter().map(|name| written(name)));
        // The Typst definitions, the values, and the font files: a change of either typesets the
        // document again.
        stamps.push(written(decker_typeset::DEFINITIONS_FILE));
        stamps.push(written(decker_science::values::VALUES_FILE));
        let fonts = std::fs::read_dir(self.folder.join(decker_typeset::FONTS_FOLDER));
        let mut fonts: Vec<_> = fonts.into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        fonts.sort();
        stamps.extend(fonts.iter().map(|path| Written::dated(path)));
        stamps
    }

    /// The files of values in the folder, `values.toml` first when it is there: those a file can be exported with.
    pub fn value_files(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.path()).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        let mut found: Vec<String> =
            names.filter(|name| name.starts_with("values") && name.ends_with(".toml")).collect();
        found.sort_by_key(|name| (name != VALUES_FILE, name.clone()));
        found
    }

    /// The text of a file beside the document (a bibliography), `None` when it is not
    /// there.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the name leads out of the folder, or the file is there and
    /// cannot be read.
    pub fn read_beside(&self, name: &str) -> Result<Option<String>, FolderError> {
        let path = self.inside(name)?;
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(self.io(&path, source)),
        }
    }

    /// Writes a file beside the document, never leaving half of it: the text goes to a
    /// file next to it, which then takes its place. `None` removes the file.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the name leads out of the folder or the file cannot be
    /// written; the file that was there is then left as it was.
    pub fn write_beside(&self, name: &str, text: Option<&str>) -> Result<(), FolderError> {
        let path = self.inside(name)?;
        let Some(text) = text else {
            return match std::fs::remove_file(&path) {
                Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(self.io(&path, source)),
                _ => Ok(()),
            };
        };
        put_whole(&path, text.as_bytes(), true).map_err(|source| self.io(&path, source))
    }

    /// What a file beside the document holds, whatever it is; `None` when it is not there.
    ///
    /// # Errors
    ///
    /// As [`Folder::read_beside`].
    pub fn bytes_beside(&self, name: &str) -> Result<Option<Vec<u8>>, FolderError> {
        let path = self.inside(name)?;
        match std::fs::read(&path) {
            Ok(content) => Ok(Some(content)),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(self.io(&path, source)),
        }
    }

    /// Writes a file beside the document as [`Folder::write_beside`] does, whatever it holds, and makes the folders
    /// it is in.
    ///
    /// # Errors
    ///
    /// As [`Folder::write_beside`].
    pub fn put_beside(&self, name: &str, content: Option<&[u8]>) -> Result<(), FolderError> {
        let path = self.inside(name)?;
        let Some(content) = content else { return self.write_beside(name, None) };
        let parent = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        parent.and_then(|()| put_whole(&path, content, true)).map_err(|source| self.io(&path, source))
    }

    /// The path of a file named relative to the folder; an error for a name that is
    /// absolute or climbs out with `..`.
    fn inside(&self, name: &str) -> Result<PathBuf, FolderError> {
        let relative = Path::new(name);
        let climbs = relative.components().any(|part| !matches!(part, std::path::Component::Normal(_)));
        if name.is_empty() || climbs {
            let source = std::io::Error::new(std::io::ErrorKind::InvalidInput, "the name points outside the folder");
            return Err(self.io(relative, source));
        }
        Ok(self.folder.join(relative))
    }

    /// An error of the system about a file.
    pub(crate) fn io(&self, path: &Path, source: std::io::Error) -> FolderError {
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
    fn a_new_document_starts_in_the_language_and_on_the_paper_of_the_locale() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let starting = decker_layout::starting_for("fr_CA.UTF-8");
        let folder = Folder::create_with(&place.path().join("canadian"), "Titre", &starting).expect("made");
        let made = folder.read(&BTreeSet::new()).expect("read");
        assert_eq!(made.meta.language, "fr-CA");
        let letter = decker_layout::newest_base("US Letter article").expect("a base");
        assert_eq!(&made.layout, letter);
        // With no locale it is American English on the default paper.
        let folder = Folder::create(&place.path().join("plain"), "Title").expect("made");
        let made = folder.read(&BTreeSet::new()).expect("read");
        assert_eq!(made.meta.language, "en-US");
        assert_ne!(&made.layout, letter);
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
    fn a_missing_or_unreadable_document_is_an_error_that_names_the_file() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(place.path());
        let missing = folder.read(&BTreeSet::new()).expect_err("there is no file");
        assert!(missing.to_string().contains(DOCUMENT_FILE), "{missing}");

        std::fs::write(folder.file(), "+++\ntitle = \n+++\n").expect("the file is written");
        let wrong = folder.read(&BTreeSet::new()).expect_err("the header is not valid");
        assert!(matches!(wrong, FolderError::Format { .. }));
    }

    #[test]
    fn a_new_document_never_replaces_one() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("deep/paper");
        let folder = Folder::create(&path, "First").unwrap();
        assert_eq!(folder.read(&BTreeSet::new()).unwrap().blocks().len(), 1);
        assert!(matches!(Folder::create(&path, "Second"), Err(FolderError::Taken { .. })));
        assert_eq!(folder.read(&BTreeSet::new()).unwrap().meta.title.to_plain(), "First");
    }
}
