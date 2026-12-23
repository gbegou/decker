//! What a person looks for in a paper, written once: their field, their questions, what a
//! summary should tell them. An assistant reads it before it summarizes a paper, so that the
//! summary answers this person and not anybody.
//!
//! It is kept in the settings file with the other choices about libraries: the pattern of the
//! keys, and whether DOIs may be looked up. decker sends it nowhere; the assistant the person
//! connected asks for it.

use decker_science::bib::{is_key_pattern, KEY_PATTERN};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::settings::{Settings, SettingsError};

/// The table of the settings file with the profile.
const TABLE: &str = "research";
/// The setting that says whether DOIs may be looked up.
const LOOKUP: &str = "doi_lookup";
/// The setting with the pattern of the keys.
const PATTERN: &str = "key_pattern";

/// What to look at in the papers of one keyword.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Focus {
    /// The keyword.
    pub keyword: String,
    /// What matters in papers that have it.
    pub text: String,
}

/// What a person looks for in a paper.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Profile {
    /// Their field, their questions, what they want from a paper, in their words.
    pub text: String,
    /// What matters for some keywords.
    pub focus: Vec<Focus>,
}

impl Settings {
    /// The research profile; empty when none is written.
    #[must_use]
    pub fn profile(&self) -> Profile {
        let table = self.table().unwrap_or_default();
        let read = table.get(TABLE).cloned().and_then(|value| value.try_into::<Kept>().ok()).unwrap_or_default();
        Profile { text: read.profile, focus: read.focus }
    }

    /// Writes the research profile.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the settings cannot be written.
    pub fn set_profile(&self, profile: &Profile) -> Result<(), SettingsError> {
        let focus = profile.focus.iter().filter(|one| !one.keyword.trim().is_empty() && !one.text.trim().is_empty());
        let kept = Kept { profile: profile.text.trim().to_string(), focus: focus.cloned().collect() };
        let empty = kept.profile.is_empty() && kept.focus.is_empty();
        self.set(TABLE, if empty { None } else { toml::Value::try_from(kept).ok() })
    }

    /// Whether the person allowed decker to look up DOIs: not before they said so.
    #[must_use]
    pub fn may_look_up(&self) -> bool {
        self.table().ok().and_then(|table| table.get(LOOKUP)?.as_bool()).unwrap_or(false)
    }

    /// Allows or forbids looking up DOIs.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the settings cannot be written.
    pub fn allow_look_up(&self, allowed: bool) -> Result<(), SettingsError> {
        self.set(LOOKUP, Some(toml::Value::Boolean(allowed)))
    }

    /// The pattern citation keys are made by.
    #[must_use]
    pub fn key_pattern(&self) -> String {
        let kept = self.table().ok().and_then(|table| Some(table.get(PATTERN)?.as_str()?.to_string()));
        kept.filter(|pattern| is_key_pattern(pattern)).unwrap_or_else(|| KEY_PATTERN.to_string())
    }

    /// Chooses the pattern citation keys are made by; one that cannot be used clears it.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the settings cannot be written.
    pub fn set_key_pattern(&self, pattern: &str) -> Result<(), SettingsError> {
        let usable = is_key_pattern(pattern).then(|| toml::Value::String(pattern.trim().to_string()));
        self.set(PATTERN, usable)
    }
}

/// The profile as the settings file has it.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// The text.
    #[serde(default)]
    profile: String,
    /// The keywords.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    focus: Vec<Focus>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_and_the_choices_are_kept_beside_the_other_settings() {
        let place = tempfile::tempdir().expect("a folder");
        std::fs::write(place.path().join(crate::SETTINGS_FILE), "theme = \"dark\"\n").expect("written");
        let settings = Settings::at(Some(place.path().to_path_buf()));
        assert_eq!(settings.profile(), Profile::default());
        assert!(!settings.may_look_up());
        assert_eq!(settings.key_pattern(), KEY_PATTERN);
        let focus = vec![Focus { keyword: "tides".into(), text: "Which slopes?".into() }];
        let profile = Profile { text: "I study waves.\n\nTell me the limits.".into(), focus };
        settings.set_profile(&profile).expect("kept");
        settings.allow_look_up(true).expect("kept");
        settings.set_key_pattern("[auth][year]").expect("kept");
        assert_eq!(settings.profile(), profile);
        assert!(settings.may_look_up());
        assert_eq!(settings.key_pattern(), "[auth][year]");
        settings.set_key_pattern("nonsense").expect("cleared");
        assert_eq!(settings.key_pattern(), KEY_PATTERN);
        let text = std::fs::read_to_string(place.path().join(crate::SETTINGS_FILE)).expect("read");
        assert!(text.contains("theme"), "{text}");
    }
}
