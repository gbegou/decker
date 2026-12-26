//! What a person looks for in a paper, written once: their field, their questions, what a
//! summary should tell them. An assistant reads it before it summarizes a paper, so that the
//! summary answers this person and not anybody.
//!
//! It is kept in the settings file with the other choices about libraries: how the citation keys
//! are made, where attached files are kept, and whether DOIs may be looked up. decker sends it nowhere; the assistant the person
//! connected asks for it.

use decker_science::bib::{is_file_pattern, is_folder_pattern, is_key_pattern, KeyClash, KeyRule};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::storing::FileRule;
use crate::settings::{Settings, SettingsError};

/// The table of the settings file with the profile.
const TABLE: &str = "research";
/// The setting that says whether DOIs may be looked up.
const LOOKUP: &str = "doi_lookup";
/// The setting with the pattern of the keys.
const PATTERN: &str = "key_pattern";
/// The setting that says what tells two equal keys apart: `letter`, or nothing for a word of the title.
const CLASH: &str = "key_clash";
/// The table with how the attached files are kept.
const FILES: &str = "attached_files";
/// What it holds for a letter.
const LETTER: &str = "letter";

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

    /// How citation keys are made: in a library, and in the documents of this person.
    #[must_use]
    pub fn key_rule(&self) -> KeyRule {
        let table = self.table().unwrap_or_default();
        let word = |name: &str| table.get(name).and_then(toml::Value::as_str);
        let standard = KeyRule::default();
        KeyRule {
            pattern: word(PATTERN).filter(|one| is_key_pattern(one)).map_or(standard.pattern, str::to_string),
            clash: if word(CLASH) == Some(LETTER) { KeyClash::Letter } else { KeyClash::TitleWord },
        }
    }

    /// Chooses how citation keys are made; a pattern that cannot be used gives back the standard one.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the settings cannot be written.
    pub fn set_key_rule(&self, rule: &KeyRule) -> Result<(), SettingsError> {
        // The standard pattern is not written: whoever never chose one follows decker's.
        let own = is_key_pattern(&rule.pattern) && rule.pattern.trim() != KeyRule::default().pattern;
        self.set(PATTERN, own.then(|| toml::Value::String(rule.pattern.trim().to_string())))?;
        self.set(CLASH, (rule.clash == KeyClash::Letter).then(|| toml::Value::String(LETTER.to_string())))
    }
}

impl Settings {
    /// How attached files are kept. What cannot be used has its standard value.
    #[must_use]
    pub fn file_rule(&self) -> FileRule {
        let table = self.table().unwrap_or_default();
        let standard = FileRule::default();
        let Some(mut rule) = table.get(FILES).cloned().and_then(|value| value.try_into::<FileRule>().ok()) else {
            return standard;
        };
        if rule.folder.trim().is_empty() {
            rule.folder = standard.folder;
        }
        if !is_file_pattern(&rule.name) {
            rule.name = standard.name;
        }
        if !is_folder_pattern(&rule.subfolder) {
            rule.subfolder = standard.subfolder;
        }
        rule
    }

    /// Chooses how attached files are kept.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the settings cannot be written.
    pub fn set_file_rule(&self, rule: &FileRule) -> Result<(), SettingsError> {
        let own = *rule != FileRule::default();
        self.set(FILES, if own { toml::Value::try_from(rule).ok() } else { None })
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
        assert_eq!(settings.key_rule(), KeyRule::default());
        let focus = vec![Focus { keyword: "tides".into(), text: "Which slopes?".into() }];
        let profile = Profile { text: "I study waves.\n\nTell me the limits.".into(), focus };
        settings.set_profile(&profile).expect("kept");
        settings.allow_look_up(true).expect("kept");
        let own = KeyRule { pattern: "[auth][year]".into(), clash: KeyClash::Letter };
        settings.set_key_rule(&own).expect("kept");
        assert_eq!(settings.profile(), profile);
        assert!(settings.may_look_up());
        assert_eq!(settings.key_rule(), own);
        let nonsense = KeyRule { pattern: "nonsense".into(), clash: KeyClash::TitleWord };
        settings.set_key_rule(&nonsense).expect("cleared");
        assert_eq!(settings.key_rule(), KeyRule::default());
        let files = FileRule { kept: true, subfolder: "[year]".into(), ..FileRule::default() };
        settings.set_file_rule(&files).expect("kept");
        assert_eq!(settings.file_rule(), files);
        settings.set_file_rule(&FileRule { name: "[nothing]".into(), ..files.clone() }).expect("kept");
        assert_eq!(settings.file_rule(), files, "a pattern that cannot be used is the standard one");
        let text = std::fs::read_to_string(place.path().join(crate::SETTINGS_FILE)).expect("read");
        assert!(text.contains("theme"), "{text}");
    }
}
