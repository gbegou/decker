//! What a window is told while a macro runs, and the settings macros need.
//!
//! A macro is a Python script the person runs from the Macros menu of decker Write or Stage
//! (see `docs/dev/python.md`). The host starts the interpreter and tells the window of the run
//! as it goes, with pushes that carry a [`MacroEvent`]. The settings, kept in the file of
//! [`Settings`] beside the others, are the Python the person chose (`python`), those they chose for one
//! document (`document_pythons`) and the folders
//! of documents whose own macros they agreed to run (`macro_folders`).

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

use crate::macro_form::MacroForm;
use crate::settings::{write_atomic, Settings, SettingsError};

/// The key that holds the path of the Python interpreter.
const PYTHON_KEY: &str = "python";

/// The key that holds the Pythons chosen for one document each: a table, by the path of the document.
const PYTHONS_KEY: &str = "document_pythons";

/// The key that holds the folders whose macros the person agreed to run.
const FOLDERS_KEY: &str = "macro_folders";

/// The key that holds the extensions whose macros the person agreed to run: for the folder of each, the fingerprint of
/// its files when they did.
const EXTENSIONS_KEY: &str = "extensions_agreed";

/// The key that holds the documents whose drawings in LaTeX's own words the person agreed to typeset.
const DRAWINGS_KEY: &str = "drawing_folders";

/// The key that holds the ids of the extensions the person turned off.
const EXTENSIONS_OFF_KEY: &str = "extensions_off";

/// How a run of a macro ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub enum MacroOutcome {
    /// The script ran to its end: what it did is one step of undo.
    Done,
    /// The script raised an error: the document is as before the run.
    Failed,
    /// The script stopped itself on purpose (`decker.Abort`): the document is as before.
    Aborted,
    /// The person stopped it: the document is as before the run.
    Stopped,
}

/// How a run ended, as the window shows it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroEnd {
    /// What happened.
    pub outcome: MacroOutcome,
    /// A sentence for the person: the message of an abort, the last line of an error
    /// (`ValueError: no such figure`), or why the script could not even start.
    pub message: String,
    /// The line of the macro's file where an error was raised, when the traceback says.
    pub line: Option<u32>,
    /// Whether the document was put back as it was before the run (always when the run did not
    /// end in [`MacroOutcome::Done`]).
    pub restored: bool,
    /// Whether it changed the document, so that there is something for Undo to take back.
    pub changed: bool,
}

/// What happens in a run, in order.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum MacroEvent {
    /// A macro began. Edits of the person are refused until it ends.
    Started {
        /// The name of the macro: its first line of description, or its file's name.
        name: String,
    },
    /// A line the script printed, or that Python wrote about an error.
    Output {
        /// Whether it came on the error output (the traceback is there).
        error: bool,
        /// The line, without its end.
        text: String,
    },
    /// decker's own Python is being fetched: how far that is. The answer of the call says how it ended.
    GettingPython {
        /// How many bytes came.
        #[ts(type = "number")]
        done: u64,
        /// How many there are.
        #[ts(type = "number")]
        total: u64,
    },
    /// The macro asks the person something, and waits.
    Asks(MacroForm),
    /// The run ended.
    Finished(MacroEnd),
}

impl Settings {
    /// The path of the Python the person chose for macros, when one is set.
    pub fn python(&self) -> Option<PathBuf> {
        let table = self.table().ok()?;
        let path = table.get(PYTHON_KEY)?.as_str()?.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// Sets the Python of macros (`None` clears it, and decker looks for one), keeping the
    /// other keys of the file.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when there is no settings folder, the file is not TOML (it is then
    /// left alone) or cannot be written.
    pub fn set_python(&self, path: Option<&Path>) -> Result<(), SettingsError> {
        let value = path.map(|path| toml::Value::String(path.to_string_lossy().into_owned()));
        self.put(PYTHON_KEY, value)
    }

    /// The path of the Python the person chose for one document, when there is one. It is in the settings of the person
    /// and not in the document: a path means nothing on another computer, and a document that came from somebody else
    /// must not say what is started here.
    pub fn python_for(&self, document: &Path) -> Option<PathBuf> {
        let table = self.table().ok()?;
        let path = table.get(PYTHONS_KEY)?.get(key_of(document))?.as_str()?;
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// Sets the Python of one document; `None` gives it that of all the others.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn set_python_for(&self, document: &Path, path: Option<&Path>) -> Result<(), SettingsError> {
        let mut kept = self.table()?.remove(PYTHONS_KEY).and_then(|all| all.try_into::<toml::Table>().ok());
        if path.is_none() && kept.is_none() {
            return Ok(());
        }
        let all = kept.get_or_insert_default();
        match path {
            Some(path) => all.insert(key_of(document), toml::Value::String(path.to_string_lossy().into_owned())),
            None => all.remove(&key_of(document)),
        };
        self.put(PYTHONS_KEY, kept.filter(|all| !all.is_empty()).map(toml::Value::Table))
    }

    /// Forgets that this Python was chosen, for all documents and for each: it is about to be removed.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn forget_python(&self, path: &Path) -> Result<(), SettingsError> {
        if self.python().as_deref() == Some(path) {
            self.set_python(None)?;
        }
        let Some(kept) = self.table()?.remove(PYTHONS_KEY).and_then(|all| all.try_into::<toml::Table>().ok()) else {
            return Ok(());
        };
        let named = path.to_string_lossy();
        for (document, _) in kept.iter().filter(|(_, python)| python.as_str() == Some(named.as_ref())) {
            self.set_python_for(Path::new(document), None)?;
        }
        Ok(())
    }

    /// Whether the person agreed to run the macros that come with the document in `folder`.
    pub fn macros_trusted(&self, folder: &Path) -> bool {
        self.texts(FOLDERS_KEY).contains(&key_of(folder))
    }

    /// Whether the person agreed to have the LaTeX of the computer typeset the drawings of the document in `folder`.
    pub fn drawings_trusted(&self, folder: &Path) -> bool {
        self.texts(DRAWINGS_KEY).contains(&key_of(folder))
    }

    /// Remembers that the person agreed to that.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn trust_drawings(&self, folder: &Path) -> Result<(), SettingsError> {
        self.add(DRAWINGS_KEY, key_of(folder))
    }

    /// Remembers that the person agreed to run the macros of the document in `folder`.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn trust_macros(&self, folder: &Path) -> Result<(), SettingsError> {
        self.add(FOLDERS_KEY, key_of(folder))
    }

    /// Whether the person agreed to run the macros of the extension in `folder`, whose files had this fingerprint.
    pub fn extension_trusted(&self, folder: &Path, fingerprint: &str) -> bool {
        let agreed = self.table().ok().and_then(|table| table.get(EXTENSIONS_KEY)?.get(key_of(folder)).cloned());
        agreed.is_some_and(|agreed| agreed.as_str() == Some(fingerprint))
    }

    /// Remembers that the person agreed to that, for the files that have this fingerprint.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn trust_extension(&self, folder: &Path, fingerprint: &str) -> Result<(), SettingsError> {
        let mut agreed = self.table()?.get(EXTENSIONS_KEY).and_then(toml::Value::as_table).cloned().unwrap_or_default();
        agreed.insert(key_of(folder), toml::Value::String(fingerprint.to_string()));
        self.put(EXTENSIONS_KEY, Some(toml::Value::Table(agreed)))
    }

    /// Whether the person turned an extension off.
    pub fn extension_is_off(&self, id: &str) -> bool {
        self.texts(EXTENSIONS_OFF_KEY).iter().any(|off| off == id)
    }

    /// Turns an extension on or off.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn set_extension(&self, id: &str, on: bool) -> Result<(), SettingsError> {
        if !on {
            return self.add(EXTENSIONS_OFF_KEY, id.to_string());
        }
        let left: Vec<_> =
            self.texts(EXTENSIONS_OFF_KEY).into_iter().filter(|off| off != id).map(toml::Value::String).collect();
        self.put(EXTENSIONS_OFF_KEY, (!left.is_empty()).then_some(toml::Value::Array(left)))
    }

    /// Adds a text to a list of the file, once.
    pub(crate) fn add(&self, key: &str, text: String) -> Result<(), SettingsError> {
        let mut texts = self.texts(key);
        if texts.contains(&text) {
            return Ok(());
        }
        texts.push(text);
        self.put(key, Some(toml::Value::Array(texts.into_iter().map(toml::Value::String).collect())))
    }

    /// The texts of a list of the file; none when it is not there.
    pub(crate) fn texts(&self, key: &str) -> Vec<String> {
        let Ok(table) = self.table() else { return Vec::new() };
        let Some(list) = table.get(key).and_then(toml::Value::as_array) else { return Vec::new() };
        list.iter().filter_map(|text| text.as_str().map(String::from)).collect()
    }

    /// Sets (or removes) a key of the file, keeping the others.
    fn put(&self, key: &str, value: Option<toml::Value>) -> Result<(), SettingsError> {
        let file = self.file().ok_or(SettingsError::NoFolder)?;
        let mut table = self.table()?;
        match value {
            Some(value) => table.insert(key.to_string(), value),
            None => table.remove(key),
        };
        let text = toml::to_string(&table).map_err(|error| SettingsError::Io {
            path: file.to_string_lossy().into_owned(),
            source: std::io::Error::other(error),
        })?;
        write_atomic(&file, &text)
    }
}

/// How a folder is written in the list of folders agreed to: its real path when it can be
/// found (so that a link or `..` does not make it two), as it is otherwise.
pub(crate) fn key_of(folder: &Path) -> String {
    crate::full_path(folder).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_python_and_the_trusted_folders_are_kept_beside_other_keys() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join(crate::SETTINGS_FILE), "theme = \"dark\"\n").expect("a file");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert_eq!(settings.python(), None);
        settings.set_python(Some(Path::new("/usr/bin/python3"))).expect("written");
        assert_eq!(settings.python(), Some(PathBuf::from("/usr/bin/python3")));

        let doc = folder.path().join("doc");
        std::fs::create_dir(&doc).expect("a folder");
        assert!(!settings.macros_trusted(&doc));
        settings.trust_macros(&doc).expect("written");
        settings.trust_macros(&doc).expect("written twice");
        assert!(settings.macros_trusted(&doc));
        assert!(settings.macros_trusted(&doc.join("..").join("doc")));

        assert!(!settings.extension_trusted(&doc, "a1"), "a document's own macros are another question");
        settings.trust_extension(&doc, "a1").expect("written");
        assert!(settings.extension_trusted(&doc, "a1") && !settings.extension_trusted(&doc, "b2"));
        settings.trust_extension(&doc, "b2").expect("written");
        assert!(!settings.extension_trusted(&doc, "a1") && settings.extension_trusted(&doc, "b2"));

        settings.set_extension("exams", false).expect("written");
        assert!(settings.extension_is_off("exams") && !settings.extension_is_off("labs"));
        settings.set_extension("exams", true).expect("written");
        assert!(!settings.extension_is_off("exams"));

        assert!(!settings.drawings_trusted(&doc), "that is another question");
        settings.set_python(None).expect("cleared");
        assert_eq!(settings.python(), None);
        let text = std::fs::read_to_string(folder.path().join(crate::SETTINGS_FILE)).expect("read");
        assert!(text.contains("theme") && text.contains("macro_folders"), "{text}");
        assert_eq!(text.matches("doc").count(), 2, "{text}");
    }
}
