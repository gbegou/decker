//! The shared places the person agreed to send documents to and receive them from.
//!
//! The address of a shared place travels with a document, so it may come from anybody. The person sees it
//! before anything is asked of it, once: the ones they agreed to are in the settings, as `shared_places`.

use crate::settings::{Settings, SettingsError};

/// The key that holds them.
const KEY: &str = "shared_places";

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
}
