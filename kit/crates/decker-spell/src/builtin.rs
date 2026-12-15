//! The dictionaries built into the program.
//!
//! English (US) and French are compiled in with `include_str!`. Their licences are in the
//! files beside them and in `docs/dev/third-party.md`.
//!
//! TODO: English (GB). No `en_GB` dictionary is in the repository, and decker never
//! downloads one. Until `dictionaries/en/en_GB.{aff,dic}` (SCOWL, `en_GB-ise`) is added
//! here, `en-GB` is checked with the US dictionary and the person can add a British one to
//! their folder of dictionaries.

/// A dictionary compiled into the program.
#[derive(Debug, PartialEq, Eq)]
pub struct BuiltIn {
    /// Its name, as a file of a folder would be named: `en_US`, `fr`.
    pub name: &'static str,
    /// The text of its `.aff` file, the rules.
    pub affix: &'static str,
    /// The text of its `.dic` file, the words.
    pub words: &'static str,
}

/// The built-in dictionaries.
static BUILT_IN: [BuiltIn; 2] = [
    BuiltIn {
        name: "en_US",
        affix: include_str!("../dictionaries/en/en_US.aff"),
        words: include_str!("../dictionaries/en/en_US.dic"),
    },
    BuiltIn {
        name: "fr",
        affix: include_str!("../dictionaries/fr/fr.aff"),
        words: include_str!("../dictionaries/fr/fr.dic"),
    },
];

/// All the built-in dictionaries.
pub fn all() -> &'static [BuiltIn] {
    &BUILT_IN
}
