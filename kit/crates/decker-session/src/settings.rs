//! The settings of the person, kept in one small file: `settings.toml` in the settings folder
//! of decker (see [`decker_spell::settings_folder`]).
//!
//! It holds the paths of the person's two library files, from which documents take what they
//! need: the library `.bib` file (entries to cite) and the library `notations.toml` (notations,
//! styles, groups and acronyms to use). It holds the name that signs too, the same in every
//! program of decker. The file is a plain TOML table. A key this program
//! does not know is kept when the file is written again (another version of decker, or the
//! person, may have put it there); comments are not kept, since the table is read as data.
//! The file is written beside itself and then renamed, so a crash never leaves half of it.
//!
//! ```toml
//! # settings.toml
//! bibliography_library = "/home/ana/papers/library.bib"
//! notations_library = "/home/ana/papers/notations.toml"
//! name = "Ana Silva"
//! language = "fr"
//! new_language = "en-GB"
//! ```

use std::path::{Path, PathBuf};

use decker_spell::settings_folder;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The name of the settings file.
pub const SETTINGS_FILE: &str = "settings.toml";

/// The key of the settings file that holds the name that signs.
const NAME: &str = "name";

/// The name of the file of a library of pictures. It is always this one, which tells it from a file of notations.
pub const PICTURES_FILE: &str = "pictures.toml";

/// The key of the settings file that holds the language of the interface.
const LANGUAGE: &str = "language";

/// The key of the settings file that holds the language new documents start in.
const NEW_LANGUAGE: &str = "new_language";

/// Which library file a setting is about. All are read, chosen and cleared the same way
/// (see `library_file.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum LibraryKind {
    /// The library `.bib` file.
    Bibliography,
    /// The library `notations.toml`.
    Notations,
    /// The library of pictures: a `pictures.toml` with the pictures beside it (see `picture_library.rs`).
    Pictures,
}

impl LibraryKind {
    /// Every kind of library there is.
    pub const ALL: [LibraryKind; 3] = [LibraryKind::Bibliography, LibraryKind::Notations, LibraryKind::Pictures];

    /// The key of the settings file that holds the path.
    fn key(self) -> &'static str {
        match self {
            LibraryKind::Bibliography => "bibliography_library",
            LibraryKind::Notations => "notations_library",
            LibraryKind::Pictures => "pictures_library",
        }
    }

    /// The word that names it on a command line: `decker bibliography`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            LibraryKind::Bibliography => "bibliography",
            LibraryKind::Notations => "notations",
            LibraryKind::Pictures => "pictures",
        }
    }

    /// What a library file holds, by its name, for a file chosen without saying what it is.
    #[must_use]
    pub fn of_file(path: &Path) -> LibraryKind {
        let is_toml = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("toml"));
        if path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(PICTURES_FILE)) {
            LibraryKind::Pictures
        } else if is_toml {
            LibraryKind::Notations
        } else {
            LibraryKind::Bibliography
        }
    }

    /// What such a word names.
    #[must_use]
    pub fn of_word(word: &str) -> Option<LibraryKind> {
        LibraryKind::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// Why the settings or the library could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// There is no settings folder on this computer.
    #[error("Could not save the settings: decker has no settings folder on this computer.")]
    NoFolder,
    /// A file cannot be read or written.
    #[error("{}", decker_disk::refused(.path, .source))]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// The settings file is not TOML: it is left as it is rather than overwritten.
    #[error("{path} is not valid TOML ({reason}). Correct or delete the file.")]
    Invalid {
        /// The file.
        path: String,
        /// What is wrong with it.
        reason: String,
    },
}

/// Where the settings of the person are, and what they say.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The settings folder; `None` when the computer has none.
    folder: Option<PathBuf>,
}

impl Settings {
    /// The settings of this computer's person.
    pub fn standard() -> Settings {
        Settings { folder: settings_folder() }
    }

    /// Settings kept in another folder: for tests, and for apps that keep them elsewhere.
    pub fn at(folder: Option<PathBuf>) -> Settings {
        Settings { folder }
    }

    /// The settings folder, when the computer has one.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// The path of the settings file, when there is a folder.
    pub(crate) fn file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join(SETTINGS_FILE))
    }

    /// The table of the file. A file that is not there is an empty table.
    pub(crate) fn table(&self) -> Result<toml::Table, SettingsError> {
        let Some(file) = self.file() else { return Ok(toml::Table::new()) };
        match std::fs::read_to_string(&file) {
            Ok(text) => text.parse::<toml::Table>().map_err(|error| SettingsError::Invalid {
                path: file.to_string_lossy().into_owned(),
                reason: error.message().to_string(),
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(toml::Table::new()),
            Err(error) => Err(SettingsError::Io { path: file.to_string_lossy().into_owned(), source: error }),
        }
    }

    /// The settings as a report of a problem says them: the names, and the values that say
    /// nothing of the person. A path is only said to be set, a list only counted.
    pub fn described(&self) -> Vec<(String, String)> {
        let table = match self.table() {
            Ok(table) => table,
            Err(error) => return vec![("settings".to_string(), error.to_string())],
        };
        let said = |value: &toml::Value| match value {
            toml::Value::String(_) => "set".to_string(),
            toml::Value::Array(list) => format!("{} entries", list.len()),
            toml::Value::Table(table) => format!("{} entries", table.len()),
            other => other.to_string(),
        };
        table.iter().map(|(name, value)| (name.clone(), said(value))).collect()
    }

    /// The path of the person's library file of a kind, when one is set. A file that cannot
    /// be read counts as no setting here; [`Settings::set_library`] reports it.
    pub fn library(&self, kind: LibraryKind) -> Option<PathBuf> {
        let table = self.table().ok()?;
        let path = table.get(kind.key())?.as_str()?.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// Sets a library file (`None` clears it), keeping the other keys of the file.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when there is no settings folder, the file is not TOML (it is then
    /// left alone) or cannot be written.
    pub fn set_library(&self, kind: LibraryKind, path: Option<&Path>) -> Result<(), SettingsError> {
        self.set(kind.key(), path.map(|path| toml::Value::String(path.to_string_lossy().into_owned())))
    }

    /// The name that signs comments and changes; `None` when it was never given on this computer, and empty when
    /// the person took it away.
    pub fn signer(&self) -> Option<String> {
        self.table().ok()?.get(NAME)?.as_str().map(str::to_string)
    }

    /// Keeps the name that signs.
    ///
    /// # Errors
    ///
    /// [`SettingsError`], as [`Settings::set_library`].
    pub fn set_signer(&self, name: &str) -> Result<(), SettingsError> {
        self.set(NAME, Some(toml::Value::String(name.trim().to_string())))
    }

    /// The language of the interface (`fr`); `None` for that of the system.
    pub fn language(&self) -> Option<String> {
        self.table().ok()?.get(LANGUAGE)?.as_str().map(str::to_string)
    }

    /// Keeps the language of the interface; `None` for that of the system.
    ///
    /// # Errors
    ///
    /// [`SettingsError`], as [`Settings::set_library`].
    pub fn set_language(&self, language: Option<&str>) -> Result<(), SettingsError> {
        self.set(LANGUAGE, language.map(|language| toml::Value::String(language.to_string())))
    }

    /// The language that new documents and presentations start in (`en-GB`); `None` for that of the interface.
    pub fn new_language(&self) -> Option<String> {
        self.table().ok()?.get(NEW_LANGUAGE)?.as_str().map(str::to_string)
    }

    /// Keeps the language that new documents start in; `None` for that of the interface.
    ///
    /// # Errors
    ///
    /// [`SettingsError`], as [`Settings::set_library`].
    pub fn set_new_language(&self, language: Option<&str>) -> Result<(), SettingsError> {
        self.set(NEW_LANGUAGE, language.map(|language| toml::Value::String(language.to_string())))
    }

    /// Writes one setting (`None` removes it), keeping the others.
    pub(crate) fn set(&self, name: &str, value: Option<toml::Value>) -> Result<(), SettingsError> {
        let file = self.file().ok_or(SettingsError::NoFolder)?;
        let mut table = self.table()?;
        match value {
            Some(value) => table.insert(name.to_string(), value),
            None => table.remove(name),
        };
        let text = toml::to_string(&table).map_err(|error| SettingsError::Io {
            path: file.to_string_lossy().into_owned(),
            source: std::io::Error::other(error),
        })?;
        write_atomic(&file, &text)
    }
}

/// Writes a file whole or not at all: the text goes to a file beside it, which then takes its
/// place. The folder of the file is made if it is not there.
pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<(), SettingsError> {
    write_bytes(path, text.as_bytes())
}

/// The work of [`write_atomic`], for a file that is not in UTF-8.
pub(crate) fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let io = |source: std::io::Error| SettingsError::Io { path: path.to_string_lossy().into_owned(), source };
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let mut beside = path.as_os_str().to_os_string();
    beside.push(".decker-new");
    let beside = PathBuf::from(beside);
    std::fs::write(&beside, bytes).map_err(io)?;
    std::fs::rename(&beside, path).map_err(|error| {
        // Do not leave the half step behind.
        let _ = std::fs::remove_file(&beside);
        io(error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_set_read_and_cleared_and_other_keys_stay() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join(SETTINGS_FILE), "theme = \"dark\"\n").expect("a file");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert_eq!(settings.library(LibraryKind::Bibliography), None);
        settings.set_library(LibraryKind::Bibliography, Some(Path::new("/x/library.bib"))).expect("written");
        settings.set_library(LibraryKind::Notations, Some(Path::new("/x/notations.toml"))).expect("written");
        assert_eq!(settings.library(LibraryKind::Bibliography), Some(PathBuf::from("/x/library.bib")));
        assert_eq!(settings.library(LibraryKind::Notations), Some(PathBuf::from("/x/notations.toml")));
        let text = std::fs::read_to_string(folder.path().join(SETTINGS_FILE)).expect("read");
        assert!(text.contains("theme = \"dark\""), "{text}");
        settings.set_library(LibraryKind::Bibliography, None).expect("cleared");
        assert_eq!(settings.library(LibraryKind::Bibliography), None);
        assert!(settings.library(LibraryKind::Notations).is_some(), "the other file's path stays");
        assert!(std::fs::read_to_string(folder.path().join(SETTINGS_FILE)).expect("read").contains("theme"));
    }

    #[test]
    fn the_name_that_signs_is_kept_and_an_empty_one_is_not_one_never_given() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert_eq!(settings.signer(), None);
        settings.set_signer(" Ana Silva ").expect("written");
        assert_eq!(settings.signer().as_deref(), Some("Ana Silva"));
        assert!(!format!("{:?}", settings.described()).contains("Ana"), "a report does not say it");
        settings.set_signer("").expect("written");
        assert_eq!(settings.signer().as_deref(), Some(""));
    }

    #[test]
    fn the_language_of_the_interface_is_kept_and_taken_away() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert_eq!(settings.language(), None);
        settings.set_language(Some("fr")).expect("written");
        assert_eq!(settings.language().as_deref(), Some("fr"));
        // That of new documents is another choice.
        assert_eq!(settings.new_language(), None);
        settings.set_new_language(Some("en-GB")).expect("written");
        settings.set_language(None).expect("written");
        assert_eq!((settings.language(), settings.new_language().as_deref()), (None, Some("en-GB")));
        settings.set_new_language(None).expect("written");
        assert_eq!(settings.new_language(), None);
    }

    #[test]
    fn a_settings_file_that_is_not_toml_is_never_overwritten() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join(SETTINGS_FILE), "this is = = not toml").expect("a file");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert!(settings.set_library(LibraryKind::Bibliography, Some(Path::new("a.bib"))).is_err());
        assert_eq!(std::fs::read_to_string(folder.path().join(SETTINGS_FILE)).expect("read"), "this is = = not toml");
    }
}
