//! The shared places the person agreed to send documents to and receive them from.
//!
//! The address of a shared place travels with a document, so it may come from anybody. The person sees it
//! before anything is asked of it, once: the ones they agreed to are in the settings, as `shared_places`.
//!
//! An address of the web is agreed to for every document. A folder of this computer is agreed to for one document
//! (`shared_folders`): what a folder holds changes, and another document could name it to have its contents.

use std::path::Path;

use crate::macros::key_of;
use crate::settings::{Settings, SettingsError};

/// The key that holds the addresses of the web.
const KEY: &str = "shared_places";

/// The key that holds the folders: each text is the document, [`BETWEEN`] and the folder.
const FOLDERS: &str = "shared_folders";

/// What stands between a document and its folder.
const BETWEEN: &str = " | ";

impl Settings {
    /// The addresses the person agreed to.
    pub fn shared_places(&self) -> Vec<String> {
        self.texts(KEY)
    }

    /// Remembers that the person agreed to an address.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn agree_to_share(&self, address: &str) -> Result<(), SettingsError> {
        self.add(KEY, address.to_string())
    }

    /// The folders the person agreed to share `document` through: a `.dkw` file, or the folder of a document.
    pub fn shared_folders(&self, document: &Path) -> Vec<String> {
        let start = key_of(document) + BETWEEN;
        self.texts(FOLDERS).iter().filter_map(|text| text.strip_prefix(&start)).map(str::to_string).collect()
    }

    /// Remembers that the person agreed to share `document` through a folder.
    ///
    /// # Errors
    ///
    /// As [`Settings::set_python`].
    pub fn agree_to_share_through(&self, document: &Path, folder: &str) -> Result<(), SettingsError> {
        self.add(FOLDERS, key_of(document) + BETWEEN + folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_agreed_to_once() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        assert!(settings.shared_places().is_empty());
        settings.agree_to_share("https://a.org/x").expect("written");
        settings.agree_to_share("https://a.org/x").expect("known");
        assert_eq!(settings.shared_places(), ["https://a.org/x"]);
    }

    #[test]
    fn a_folder_is_agreed_to_for_one_document() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        let (paper, other) = (folder.path().join("paper.dkw"), folder.path().join("other.dkw"));
        settings.agree_to_share_through(&paper, "/shared/paper").expect("written");
        assert_eq!(settings.shared_folders(&paper), ["/shared/paper"]);
        assert!(settings.shared_folders(&other).is_empty() && settings.shared_places().is_empty());
    }
}
