//! The files of a document or a presentation: read, saved, and a recovery copy.
//!
//! A document is a folder (see `docs/dev/architecture/files.md`): `document.md`, and beside it
//! what the text uses, the notations, the bibliography files, the pictures. A
//! presentation is the same with `presentation.toml`. This module is the only place of
//! the session that touches the disk; what it does with text (saving, the recovery
//! copy, the pictures) serves both.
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
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use decker_doc::format::FormatError;
use decker_doc::{BlockKind, Document, Paragraph};
use decker_text::Text;

/// The folder, in the folder of a document, where the pictures the person adds are
/// copied.
pub const PICTURES_FOLDER: &str = "figures";

/// The endings of the names of pictures the typesetter reads, small letters.
const PICTURE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];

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
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// A new document was asked for where there is one already.
    #[error("{path}: there is already a document here")]
    Taken {
        /// The file of the document that is there.
        path: String,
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
    #[error("{0}: this is not a picture decker can show (png, jpg, gif, webp, svg or pdf)")]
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
        self.save_text(&text)
    }

    /// Reads the text of the file, whatever it holds: a presentation reads its own this
    /// way.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be read.
    pub fn read_text(&self) -> Result<String, FolderError> {
        std::fs::read_to_string(&self.file).map_err(|source| self.io(&self.file, source))
    }

    /// Saves a text as the file, never leaving half of it (see the top of this module),
    /// and removes the recovery copy. What a document and a presentation share.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be written; the file that was there is
    /// then left as it was.
    pub fn save_text(&self, text: &str) -> Result<(), FolderError> {
        put_whole(&self.file, text.as_bytes(), true).map_err(|source| self.io(&self.file, source))?;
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
        self.keep_recovery_text(&text)
    }

    /// Writes a text as the recovery copy: what a document and a presentation share.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when it cannot be written.
    pub fn keep_recovery_text(&self, text: &str) -> Result<(), FolderError> {
        let copy = self.beside("recovery");
        // Written every few seconds: it does not wait for the disk.
        put_whole(&copy, text.as_bytes(), false).map_err(|source| self.io(&copy, source))
    }

    /// When each file a document or a presentation reads was last written, as the
    /// system says: its own file, the notations, then the bibliography files named,
    /// the Typst definitions, the font files of `fonts/`
    /// (`None` for a file that is not there). Two of these lists that differ tell that
    /// something changed outside decker.
    pub fn stamps(&self, bibliography: &[String]) -> Vec<Option<SystemTime>> {
        let written =
            |name: &str| std::fs::metadata(self.folder.join(name)).and_then(|metadata| metadata.modified()).ok();
        let mut stamps = vec![self.changed(), written(decker_science::notations::NOTATIONS_FILE)];
        stamps.extend(bibliography.iter().map(|name| written(name)));
        // The Typst definitions, and the font files: a change of either typesets the
        // document again.
        stamps.push(written(decker_typeset::DEFINITIONS_FILE));
        let fonts = std::fs::read_dir(self.folder.join(decker_typeset::FONTS_FOLDER));
        let mut fonts: Vec<_> = fonts.into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        fonts.sort();
        stamps.extend(fonts.iter().map(|path| std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok()));
        stamps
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

    /// The path of a file named relative to the folder; an error for a name that is
    /// absolute or climbs out with `..`.
    fn inside(&self, name: &str) -> Result<PathBuf, FolderError> {
        let relative = Path::new(name);
        let climbs = relative.components().any(|part| !matches!(part, std::path::Component::Normal(_)));
        if name.is_empty() || climbs {
            let source = std::io::Error::new(std::io::ErrorKind::InvalidInput, "the name leads out of the folder");
            return Err(self.io(relative, source));
        }
        Ok(self.folder.join(relative))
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

    /// Makes a picture part of the document, and gives its path as the document writes
    /// it: relative to the folder, with `/` between the names.
    ///
    /// A picture that is already in the folder is left where it is. One from elsewhere
    /// is copied into `figures/`: the folder of a document then holds all it needs, and
    /// can be moved or sent as it is. A copy never replaces another picture: if the
    /// name is taken by a different file, a number is added (`tank-2.png`).
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the picture cannot be read or the copy written.
    pub fn take_in(&self, picture: &Path) -> Result<String, FolderError> {
        // `canonicalize` gives the full path of both, so that one can be compared with
        // the other however they were written (`./x`, `../paper/x`).
        let full = picture.canonicalize().map_err(|source| self.io(picture, source))?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        if let Ok(inside) = full.strip_prefix(&folder) {
            return Ok(written(inside));
        }
        let bytes = std::fs::read(&full).map_err(|source| self.io(picture, source))?;
        let stem = full.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let extension = full.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
        self.store(&folder, &stem, &extension, &bytes)
    }

    /// Makes a picture part of the document from its bytes: a picture dropped from a
    /// browser or pasted from the clipboard has no file of its own. It is written into
    /// `figures/` under its name (only the last part of it: a name cannot lead out of
    /// the folder), as [`Folder::take_in`] writes a copy. Gives its path as the
    /// document writes it.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] when the name does not end as a picture does;
    /// [`FolderError::Io`] when the copy cannot be written.
    pub fn take_in_bytes(&self, name: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let (stem, extension) = picture_name(name)?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        self.store(&folder, &stem, &extension, bytes)
    }

    /// Writes a picture into `figures/` under exactly this name, replacing the picture of
    /// that name if there is one: a script that draws a figure again each time it runs
    /// wants the same file, not a new one next to the old. Otherwise as
    /// [`Folder::take_in_bytes`]; gives the path as the document writes it.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] when the name does not end as a picture does;
    /// [`FolderError::Io`] when the file cannot be written.
    pub fn put_in_bytes(&self, name: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let (stem, extension) = picture_name(name)?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        let pictures = folder.join(PICTURES_FOLDER);
        std::fs::create_dir_all(&pictures).map_err(|source| self.io(&pictures, source))?;
        let target = pictures.join(format!("{stem}{extension}"));
        put_whole(&target, bytes, true).map_err(|source| self.io(&target, source))?;
        Ok(written(target.strip_prefix(&folder).unwrap_or(&target)))
    }

    /// Writes a picture into `figures/` under the first name that is free (`tank.png`,
    /// `tank-2.png`…), or gives the one that holds these very bytes already.
    fn store(&self, folder: &Path, stem: &str, extension: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let pictures = folder.join(PICTURES_FOLDER);
        std::fs::create_dir_all(&pictures).map_err(|source| self.io(&pictures, source))?;
        // The first name that is free, or that holds this very picture already.
        let mut number = 1;
        let target = loop {
            let name = if number == 1 { format!("{stem}{extension}") } else { format!("{stem}-{number}{extension}") };
            let target = pictures.join(name);
            match std::fs::read(&target) {
                Ok(there) if there != bytes => number += 1,
                Ok(_) => return Ok(written(target.strip_prefix(folder).unwrap_or(&target))),
                Err(_) => break target,
            }
        };
        put_whole(&target, bytes, true).map_err(|source| self.io(&target, source))?;
        Ok(written(target.strip_prefix(folder).unwrap_or(&target)))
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

/// Writes a whole file in the place of another, or leaves the other as it was: the content goes
/// to a hidden file beside it, which then takes its place. With `sure`, it waits until the disk
/// has the content: without that, a power cut just after could leave an empty file under the
/// name of the document.
fn put_whole(path: &Path, content: &[u8], sure: bool) -> std::io::Result<()> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = path.with_file_name(format!(".{}.saving", name.trim_start_matches('.')));
    let written = std::fs::File::create(&beside).and_then(|mut file| {
        file.write_all(content)?;
        if sure {
            file.sync_all()?;
        }
        Ok(())
    });
    let done = written.and_then(|()| std::fs::rename(&beside, path));
    if done.is_err() {
        // On a full disk, what was written of it takes the room the person needs.
        let _ = std::fs::remove_file(&beside);
    }
    done
}

/// The stem and the extension (with its dot) a picture sent as bytes is written under: only
/// the last part of its name, whatever separator the system that sent it uses, and only
/// the endings of pictures.
fn picture_name(name: &str) -> Result<(String, String), FolderError> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = last.rsplit_once('.').unwrap_or((last, ""));
    let extension = extension.to_lowercase();
    if !PICTURE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(FolderError::NotPicture(last.to_string()));
    }
    let stem = if stem.is_empty() || stem.starts_with('.') { "picture" } else { stem };
    Ok((stem.to_string(), format!(".{extension}")))
}

/// A path inside the folder as a document writes it: with `/` on every system, so that
/// a document written on Windows is read on Linux.
fn written(inside: &Path) -> String {
    let names: Vec<_> = inside.iter().map(|name| name.to_string_lossy()).collect();
    names.join("/")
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
    fn what_cannot_be_written_leaves_the_file_that_was_there_and_nothing_beside_it() {
        let place = tempfile::tempdir().expect("a folder to write in");
        // A folder in the place of the file refuses the last step, as a file held open by
        // another program does on Windows.
        let path = place.path().join("document.md");
        std::fs::create_dir_all(path.join("inside")).expect("made");
        assert!(put_whole(&path, b"new", true).is_err());
        assert!(path.join("inside").is_dir());
        assert_eq!(std::fs::read_dir(place.path()).expect("the folder").count(), 1, "nothing is left beside it");
        // And in the place of the file beside it, the first step.
        let path = place.path().join("refs.bib");
        std::fs::write(&path, "old").expect("written");
        std::fs::create_dir_all(place.path().join(".refs.bib.saving/inside")).expect("made");
        assert!(put_whole(&path, b"new", true).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "old");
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

    #[test]
    fn a_new_document_never_replaces_one() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("deep/paper");
        let folder = Folder::create(&path, "First").unwrap();
        assert_eq!(folder.read(&BTreeSet::new()).unwrap().blocks().len(), 1);
        assert!(matches!(Folder::create(&path, "Second"), Err(FolderError::Taken { .. })));
        assert_eq!(folder.read(&BTreeSet::new()).unwrap().meta.title.to_plain(), "First");
    }

    #[test]
    fn a_picture_from_elsewhere_is_copied_in_and_never_replaces_another() {
        let (home, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let folder = Folder::at(home.path());
        let picture = elsewhere.path().join("tank.png");
        std::fs::write(&picture, b"one").unwrap();

        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank.png");
        assert_eq!(std::fs::read(home.path().join("figures/tank.png")).unwrap(), b"one");
        // The same picture again is the same file; another of the same name gets a number.
        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank.png");
        std::fs::write(&picture, b"two").unwrap();
        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank-2.png");
        assert_eq!(std::fs::read(home.path().join("figures/tank.png")).unwrap(), b"one");

        // A picture of the folder stays where it is.
        std::fs::create_dir(home.path().join("plots")).unwrap();
        std::fs::write(home.path().join("plots/a.svg"), "<svg/>").unwrap();
        assert_eq!(folder.take_in(&home.path().join("plots/a.svg")).unwrap(), "plots/a.svg");
        assert!(folder.take_in(&elsewhere.path().join("missing.png")).is_err());
    }

    #[test]
    fn a_picture_given_as_bytes_is_written_in_the_folder_under_its_last_name() {
        let home = tempfile::tempdir().unwrap();
        let folder = Folder::at(home.path());
        assert_eq!(folder.take_in_bytes("../../etc/tank.PNG", b"one").unwrap(), "figures/tank.png");
        assert_eq!(folder.take_in_bytes("C:\\x\\tank.png", b"one").unwrap(), "figures/tank.png");
        assert_eq!(folder.take_in_bytes("tank.png", b"two").unwrap(), "figures/tank-2.png");
        assert_eq!(folder.take_in_bytes(".png", b"three").unwrap(), "figures/picture.png");
        assert!(matches!(folder.take_in_bytes("notes.txt", b"x"), Err(FolderError::NotPicture(_))));
        assert_eq!(std::fs::read(home.path().join("figures/tank-2.png")).unwrap(), b"two");
    }
}
