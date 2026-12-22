//! The dictionaries built into the program.
//!
//! Compiled in with `include_str!`: English from SCOWL 2020.12.07 (United States, United
//! Kingdom with "-ise" spellings, United Kingdom with Oxford "-ize" spellings, Canada,
//! Australia) and French (Grammalecte). Their licences are in the files beside them and in
//! `docs/dev/third-party.md`.
//!
//! British academic writing uses both spellings: `en-GB` ("organise") is SCOWL's
//! `en_GB-ise`, and the registered variant `en-GB-oxendict` ("organize", the Oxford
//! spelling many journals ask for) is SCOWL's `en_GB-ize`.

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
static BUILT_IN: [BuiltIn; 6] = [
    BuiltIn {
        name: "en_US",
        affix: include_str!("../dictionaries/en/en_US.aff"),
        words: include_str!("../dictionaries/en/en_US.dic"),
    },
    BuiltIn {
        name: "en_GB",
        affix: include_str!("../dictionaries/en/en_GB.aff"),
        words: include_str!("../dictionaries/en/en_GB.dic"),
    },
    BuiltIn {
        name: "en_GB_oxendict",
        affix: include_str!("../dictionaries/en/en_GB-oxendict.aff"),
        words: include_str!("../dictionaries/en/en_GB-oxendict.dic"),
    },
    BuiltIn {
        name: "en_CA",
        affix: include_str!("../dictionaries/en/en_CA.aff"),
        words: include_str!("../dictionaries/en/en_CA.dic"),
    },
    BuiltIn {
        name: "en_AU",
        affix: include_str!("../dictionaries/en/en_AU.aff"),
        words: include_str!("../dictionaries/en/en_AU.dic"),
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
