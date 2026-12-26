//! One Hunspell dictionary, loaded and ready to check words.
//!
//! It is the only file that knows the library that reads them (`spellbook`): changing the library
//! is changing this file.

use std::path::Path;

use crate::error::SpellError;

/// A dictionary of one language: the words it accepts and the suggestions it gives.
pub struct Dictionary {
    /// The engine; it reads the Hunspell `.aff` and `.dic` files.
    engine: spellbook::Dictionary,
    /// Where it came from: a file name, or `built-in`; shown to the person.
    source: String,
}

impl Dictionary {
    /// A dictionary from the text of its two Hunspell files, `.aff` (the rules) and `.dic`
    /// (the words). `source` says where they came from.
    ///
    /// # Errors
    ///
    /// [`SpellError::Dictionary`] when the files are not a valid Hunspell dictionary.
    pub fn from_text(affix: &str, words: &str, source: &str) -> Result<Dictionary, SpellError> {
        let engine = spellbook::Dictionary::new(affix, words)
            .map_err(|error| SpellError::Dictionary { origin: source.to_string(), reason: error.to_string() })?;
        Ok(Dictionary { engine, source: source.to_string() })
    }

    /// A dictionary from a `.dic` file and the `.aff` file beside it.
    ///
    /// # Errors
    ///
    /// [`SpellError::Read`] when a file cannot be read, [`SpellError::Dictionary`] when
    /// they are not a valid dictionary (spellbook reads UTF-8 files only).
    pub fn from_files(words: &Path) -> Result<Dictionary, SpellError> {
        let affix = words.with_extension("aff");
        let read = |path: &Path| {
            std::fs::read_to_string(path).map_err(|source| SpellError::Read { path: path.to_path_buf(), source })
        };
        Dictionary::from_text(&read(&affix)?, &read(words)?, &words.to_string_lossy())
    }

    /// Where the dictionary came from.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Whether the dictionary accepts `word`. Typographic apostrophes are tried as straight
    /// ones and the other way round, since French dictionaries use one or the other.
    pub fn accepts(&self, word: &str) -> bool {
        let straight = word.replace('\u{2019}', "'");
        self.engine.check(&straight)
            || (straight.contains('\'') && self.engine.check(&straight.replace('\'', "\u{2019}")))
    }

    /// Up to `most` words spelled like `word`, the likeliest first.
    pub fn suggest(&self, word: &str, most: usize) -> Vec<String> {
        let mut found = Vec::new();
        self.engine.suggest(&word.replace('\u{2019}', "'"), &mut found);
        found.truncate(most);
        found
    }
}
