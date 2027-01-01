//! The library, on an open document: the panel's questions about it and the changes
//! it asks for.
//!
//! The library files (the `.bib` library and the notations file) are the person's, not the
//! document's: a change to one is one atomic write of the file and is not a step of undo.
//! What copies entries from the first into the document is
//! [`OpenDocument::change_bibliography`](super::OpenDocument::change_bibliography), and
//! entries from the second [`OpenDocument::change_notations`](super::OpenDocument::change_notations).

use decker_science::bib::BibSource;

use super::alone::Alone;
use super::OpenDocument;
use crate::bib_entries::BibEntryEdit;
use crate::complete::Names;
use crate::library::{Library, LibraryChange, LibraryChanged, LibraryView};
use crate::notation_library::{NotationLibrary, NotationLibraryChange, NotationLibraryView};
use crate::others::Others;
use crate::settings::{LibraryKind, Settings};

/// Why a document does not choose the library of pictures: it only gives to it and takes from it, through
/// decker Library, and shows no list of it.
pub(crate) const NOT_FROM_HERE: &str = "Choose the picture library in decker Library.";

impl OpenDocument {
    /// The person's library as last read (empty until a window asked for it).
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The key an entry being written would get in this document: `old` is the one it has.
    #[must_use]
    pub fn key_for(&self, entry: &BibEntryEdit, old: Option<&str>) -> String {
        let (rule, entry) = (self.library.key_rule(), entry.entry());
        let files = &self.companions.bibliography;
        let taken = |key: &str| Some(key) != old && files.iter().any(|one| one.file.entry(key).is_some());
        rule.free_key(&rule.key_of(&entry), &entry, taken)
    }

    /// The names that can be offered while one is typed, those of the person's library
    /// among them: it is read here the first time.
    pub fn names(&mut self) -> Names<'_> {
        self.library.load(false);
        self.notation_library.load(false);
        Names {
            document: Some(&self.document),
            others: self.alone.as_ref().map_or_else(Others::default, Alone::others),
            language: &self.document.meta.language,
            companions: &self.companions,
            library: self.library.source(),
            notation_library: self.notation_library.set(),
        }
    }

    /// Takes the settings folder the library path is kept in, with the one for spelling
    /// (see [`OpenDocument::use_settings_folder`]).
    pub(super) fn use_library_settings(&mut self, folder: Option<std::path::PathBuf>) {
        self.library = Library::new(Settings::at(folder.clone()));
        self.notation_library = NotationLibrary::new(Settings::at(folder));
    }

    /// The person's notation library as last read (empty until a window asked for it).
    pub fn notation_library(&self) -> &NotationLibrary {
        &self.notation_library
    }

    /// The notation library for the panel: read again when `reload` is asked, and when
    /// the setting changed; else as last read.
    pub fn notation_library_view(&mut self, reload: bool) -> NotationLibraryView {
        let mine = self.companions.notations.clone();
        let language = self.document().meta.language.clone();
        self.notation_library.view(reload, mine.as_ref(), &language)
    }

    /// Chooses a library file, or clears the setting (`path` is `None`), and reads it.
    ///
    /// # Errors
    ///
    /// A sentence saying why the setting could not be saved.
    pub fn choose_library(&mut self, kind: LibraryKind, path: Option<&str>) -> Result<LibraryChanged, String> {
        match kind {
            LibraryKind::Bibliography => self.library.choose(path)?,
            LibraryKind::Notations => self.notation_library.choose(path)?,
            LibraryKind::Pictures => return Err(NOT_FROM_HERE.to_string()),
        }
        Ok(LibraryChanged { count: 0 })
    }

    /// Changes the notation library: sends entries of the document to it. Not a step
    /// of undo.
    ///
    /// # Errors
    ///
    /// A sentence saying why it could not be done. The file is then as it was.
    pub fn change_notation_library(&mut self, change: NotationLibraryChange) -> Result<LibraryChanged, String> {
        let text = self.folder.read_beside(decker_science::notations::NOTATIONS_FILE).map_err(|e| e.to_string())?;
        let mine = decker_science::notations::NotationSource::parse(text.as_deref().unwrap_or(""));
        self.notation_library.change(change, &mine)
    }

    /// The library for the panel: read again when `reload` is asked, and when the setting
    /// changed; else as last read.
    pub fn library_view(&mut self, reload: bool) -> LibraryView {
        self.library.view(reload, &self.companions)
    }

    /// Changes the library file or its setting. Not a step of undo.
    ///
    /// # Errors
    ///
    /// A sentence saying why it could not be done. The file is then as it was.
    pub fn change_library(&mut self, change: LibraryChange) -> Result<LibraryChanged, String> {
        let texts = match &change {
            LibraryChange::Send { keys } => self.entry_texts(keys),
            _ => Vec::new(),
        };
        self.library.change(change, &texts)
    }

    /// The text, as written, of the entries of these keys in the bibliography files of the
    /// document.
    fn entry_texts(&self, keys: &[String]) -> Vec<String> {
        let files: Vec<BibSource> = self
            .companions
            .bibliography
            .iter()
            .filter(|bibliography| bibliography.is_bibtex())
            .filter_map(|bibliography| self.folder.read_beside(&bibliography.name).ok().flatten())
            .map(|text| BibSource::parse(&text))
            .collect();
        let find = |key: &String| files.iter().find_map(|file| file.entry_text(key)).map(str::to_string);
        keys.iter().filter_map(find).collect()
    }
}
