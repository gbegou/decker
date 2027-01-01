//! The yes of a person to the macros of an extension that did not come with decker.
//!
//! It is kept for the folder of the extension and for the files it has at that moment: when one of them is another by
//! now, or when there is one more, the next macro asks again.

use std::path::{Path, PathBuf};

use decker_session::{Settings, SettingsError};

use super::find::{of_person, read, Beside, FOLDER};
use super::types::ExtensionScope;

/// The folder where Python puts what it made from the files beside it, each time it runs them: it is no change.
const MADE_BY_PYTHON: &str = "__pycache__";

/// An extension whose macros the person must have agreed to run.
pub(crate) struct Agreement {
    /// Its name; that of its folder when its `extension.toml` cannot be read.
    pub name: String,
    /// Its folder, where its files are.
    pub folder: PathBuf,
    /// What the yes is kept for: its folder, or its place in the file of the document.
    pub key: PathBuf,
    /// The fingerprint of its files.
    fingerprint: String,
}

impl Agreement {
    /// The extension a macro is in; `None` when it is in none, or in one of decker's.
    pub(crate) fn of(file: &Path, settings: &Settings, beside: &Beside) -> Option<Agreement> {
        let places = [
            (of_person(settings), ExtensionScope::Person),
            (Some(beside.folder.join(FOLDER)), ExtensionScope::Document),
        ];
        let inside =
            |file: &Path, folder: &Path| Some(folder.join(file.strip_prefix(folder).ok()?.components().next()?));
        let mut found = places.into_iter().filter_map(|(folder, scope)| {
            let folder = folder?;
            // As it is written first: the folder of an extension can be a link to where its author works on it.
            let real = || inside(&file.canonicalize().ok()?, &folder.canonicalize().ok()?);
            Some((inside(file, &folder).or_else(real)?, scope))
        });
        let (folder, scope) = found.next()?;
        let name = read(&folder, scope, settings, Some(beside)).name;
        let (key, fingerprint) = (key_of(&folder, scope, Some(beside)), fingerprint_of(&folder));
        Some(Agreement { name, folder, key, fingerprint })
    }

    /// Whether the person agreed to run its macros, with the files it has now.
    pub(crate) fn is_agreed(&self, settings: &Settings) -> bool {
        settings.extension_trusted(&self.key, &self.fingerprint)
    }

    /// Remembers that they did.
    ///
    /// # Errors
    ///
    /// When the settings cannot be written.
    pub(crate) fn agree(&self, settings: &Settings) -> Result<(), SettingsError> {
        settings.trust_extension(&self.key, &self.fingerprint)
    }
}

/// Whether the macros of the extension in `folder` run without a question.
pub(super) fn is_agreed(folder: &Path, scope: ExtensionScope, settings: &Settings, beside: Option<&Beside>) -> bool {
    let key = key_of(folder, scope, beside);
    scope == ExtensionScope::Decker || settings.extension_trusted(&key, &fingerprint_of(folder))
}

/// What a yes is kept for. A document in a `.dkw` file is unpacked in another folder each time: its file counts.
fn key_of(folder: &Path, scope: ExtensionScope, beside: Option<&Beside>) -> PathBuf {
    match beside.filter(|_| scope == ExtensionScope::Document) {
        Some(beside) => beside.key.join(FOLDER).join(folder.file_name().unwrap_or_default()),
        None => folder.to_path_buf(),
    }
}

/// The fingerprint of the files in a folder: their names from there, and what is in them.
fn fingerprint_of(folder: &Path) -> String {
    let mut files = Vec::new();
    files_in(folder, &mut files);
    files.sort();
    let mut said = String::new();
    for file in files {
        let name = file.strip_prefix(folder).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let mark = std::fs::read(&file).map(|bytes| crate::scripting::fingerprint_of_bytes(&bytes));
        said.push_str(&format!("{name} {}\n", mark.unwrap_or_default()));
    }
    crate::scripting::fingerprint(&said)
}

/// Adds the files in a folder, and in those inside it. A link to a folder is not followed: it could lead anywhere.
pub(crate) fn files_in(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if entry.file_name() != MADE_BY_PYTHON {
                files_in(&entry.path(), files);
            }
        } else {
            files.push(entry.path());
        }
    }
}
