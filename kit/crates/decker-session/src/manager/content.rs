//! What tells one kind of library from another: what its text holds, how it changes, what its window shows and what a
//! document gets from it.
//!
//! [`OpenLibrary`](super::OpenLibrary) knows none of that. It reads and writes the text of a file, undoes and watches,
//! the same for every kind. Each kind is one type that has the two traits below:
//!
//! - [`Held`] is what can be asked without knowing the kind. An open library keeps its content as a `Box<dyn Held>`: a
//!   value of any type that has the trait;
//! - [`LibraryContent`] is for the code of one kind, which knows the type of its own changes and of its own list. A trait
//!   with such types of its own cannot be behind a `dyn`, which is why there are two.
//!
//! A new kind of library is a type with both, and a line in [`read`] and in [`new_text`].

use std::any::Any;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::Path;

use decker_doc::Document;
use decker_science::bib::{BibSource, KeyRule};

use super::export::{exported_entries, exported_notations, ExportForm};
use crate::bib_entries::{bib_entries_of, BibEntries};
use crate::library_file::{LibraryNotations, LibraryText};
use crate::notations::{notations, NotationChange, Notations};
use crate::open::{apply, apply_notations, Applied, AppliedNotations};
use crate::open::{BibContext, NotationContext};
use crate::picture_library::{LibraryPictures, PictureLibraryChange, PictureSource};
use crate::settings::LibraryKind;
use crate::BibChange;

/// What an open library holds, whatever its kind. `Any` lets the code of one kind have its own type back
/// ([`super::OpenLibrary::content`]); `Send` lets the library go from one thread to another.
pub(super) trait Held: Any + Debug + Send {
    /// Why the text is not what it should be; `None` when it is.
    fn error(&self) -> Option<&str>;

    /// The text of an export of some entries, in the order of the file.
    fn exported(&self, names: &[String], form: ExportForm) -> Result<String, String>;

    /// What a document is given to take some entries from the library at `path`: their text for most.
    fn given(&self, path: &Path, names: &[String]) -> Result<String, String>;
}

/// What the content of one kind of library adds: a change of its own, a list of its own.
pub(super) trait LibraryContent: Held + LibraryText + Clone {
    /// What is said when a library of another kind is asked for this content.
    const NOT_THIS: &'static str;
    /// What a window asks to be changed.
    type Change;
    /// What the change did, for the answer to the window.
    type Applied;
    /// The list that the window shows.
    type View: Default;

    /// Makes a change in the text that was read. Gives the name of the step for "Undo", and what it did.
    fn change(&mut self, change: Self::Change, keys: KeyRule) -> Result<(&'static str, Self::Applied), String>;

    /// The list for the window of the library at `path`.
    fn view(&self, path: &Path) -> Self::View;
}

/// Reads the text of a library of a kind.
pub(super) fn read(kind: LibraryKind, text: &str) -> Box<dyn Held> {
    match kind {
        LibraryKind::Bibliography => Box::new(<BibSource as LibraryText>::parse(text)),
        LibraryKind::Notations => Box::new(LibraryNotations::parse(text)),
        LibraryKind::Pictures => Box::new(PictureSource::parse(text)),
    }
}

/// The text of a new library.
pub(super) fn new_text(kind: LibraryKind) -> &'static str {
    match kind {
        LibraryKind::Notations => "languages = [\"en\"]\n",
        LibraryKind::Bibliography | LibraryKind::Pictures => "",
    }
}

impl Held for BibSource {
    /// None: a `.bib` file with faults is read all the same, entry by entry.
    fn error(&self) -> Option<&str> {
        None
    }

    fn exported(&self, names: &[String], form: ExportForm) -> Result<String, String> {
        match form {
            ExportForm::Bibtex | ExportForm::BibtexWhole => Ok(exported_entries(self, names, form)),
            _ => Err("This library holds entries, not notations.".to_string()),
        }
    }

    fn given(&self, _path: &Path, names: &[String]) -> Result<String, String> {
        self.exported(names, ExportForm::Bibtex)
    }
}

impl LibraryContent for BibSource {
    const NOT_THIS: &'static str = "This library does not hold bibliography entries.";
    type Change = BibChange;
    type Applied = Applied;
    type View = BibEntries;

    fn change(&mut self, change: BibChange, keys: KeyRule) -> Result<(&'static str, Applied), String> {
        // Without a document, no entry is one too many: all count as cited.
        let cited: BTreeSet<String> = self.entries().map(|entry| entry.key.clone()).collect();
        let context = BibContext { library: None, cited, keys };
        let applied = apply(self, change, &context).map_err(|error| error.to_string())?;
        Ok((applied.name, applied))
    }

    fn view(&self, path: &Path) -> BibEntries {
        bib_entries_of(&super::name_of(path), self)
    }
}

impl Held for LibraryNotations {
    fn error(&self) -> Option<&str> {
        self.set.as_ref().err().map(String::as_str)
    }

    fn exported(&self, names: &[String], form: ExportForm) -> Result<String, String> {
        match form {
            ExportForm::Bibtex | ExportForm::BibtexWhole => {
                Err("This library holds notations, not entries.".to_string())
            }
            _ => exported_notations(&self.source, names, form),
        }
    }

    fn given(&self, _path: &Path, names: &[String]) -> Result<String, String> {
        self.exported(names, ExportForm::Notations)
    }
}

impl LibraryContent for LibraryNotations {
    const NOT_THIS: &'static str = "This library does not hold notations.";
    type Change = NotationChange;
    type Applied = AppliedNotations;
    type View = Notations;

    fn change(&mut self, change: NotationChange, _keys: KeyRule) -> Result<(&'static str, AppliedNotations), String> {
        let applied = apply_notations(&mut self.source, change, &NotationContext::default())
            .map_err(|error| error.to_string())?;
        Ok((applied.name, applied))
    }

    fn view(&self, _path: &Path) -> Notations {
        // No document: the forms shown are those of the default language of the file.
        let mut alone = Document::default();
        if let Ok(set) = &self.set {
            alone.meta.language = set.default_language().to_string();
        }
        notations(&alone, self.set.as_ref().ok(), None)
    }
}

impl Held for PictureSource {
    fn error(&self) -> Option<&str> {
        PictureSource::error(self)
    }

    fn exported(&self, _names: &[String], _form: ExportForm) -> Result<String, String> {
        Err("This library holds pictures. Copy the files from its folder.".to_string())
    }

    /// The path of the library: the pictures are read where they go, since both programs are on this computer.
    fn given(&self, path: &Path, _names: &[String]) -> Result<String, String> {
        Ok(path.display().to_string())
    }
}

impl LibraryContent for PictureSource {
    const NOT_THIS: &'static str = "This library does not hold pictures.";
    type Change = PictureLibraryChange;
    type Applied = ();
    type View = LibraryPictures;

    fn change(&mut self, change: PictureLibraryChange, _keys: KeyRule) -> Result<(&'static str, ()), String> {
        PictureSource::change(self, change).map(|name| (name, ()))
    }

    fn view(&self, path: &Path) -> LibraryPictures {
        let folder = super::pictures::folder_of(path);
        PictureSource::view(self, |file| super::pictures::inside(folder, file).is_some_and(|path| path.is_file()))
    }
}
