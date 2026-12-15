//! The master library, on an open document: the panel's questions about it and the changes
//! it asks for.
//!
//! The library is the person's, not the document's: a change to it is one atomic write of
//! the library file and is not a step of undo. What copies works from it into the document
//! is [`OpenDocument::change_bibliography`](super::OpenDocument::change_bibliography).

use decker_science::bib::BibSource;

use super::OpenDocument;
use crate::library::{Library, LibraryChange, LibraryChanged, LibraryView};
use crate::settings::Settings;

impl OpenDocument {
    /// The person's library as last read (empty until a window asked for it).
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Takes the settings folder the library path is kept in, with the one for spelling
    /// (see [`OpenDocument::use_config_folder`]).
    pub(super) fn use_settings_folder(&mut self, folder: Option<std::path::PathBuf>) {
        self.library = Library::new(Settings::at(folder));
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

    /// The text, as written, of the works of these keys in the bibliography files of the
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
