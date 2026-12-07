//! The words decker prints by itself, in the language of the document: "Figure" before
//! the number of a figure, "Contents" above the table of contents.
//!
//! Each language is a file under `words/`, named by its code. To add a language, add its
//! file and one line to [`FILES`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// The words of a language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    /// What a figure is called before its number.
    pub figure: String,
    /// What a table is called.
    pub table: String,
    /// What a listing of code is called.
    pub listing: String,
    /// What an equation is called.
    pub equation: String,
    /// What a section is called.
    pub section: String,
    /// What a chapter is called.
    pub chapter: String,
    /// What an appendix is called.
    pub appendix: String,
    /// The word before the number of a page, in the sentence: *page 3*.
    pub page: String,
    /// The title of the table of contents.
    pub contents: String,
    /// The title of the list of figures.
    pub figures: String,
    /// The title of the list of tables.
    pub tables: String,
    /// The title of the list of listings.
    pub listings: String,
    /// The title of the index.
    pub index: String,
    /// The title of the list of symbols.
    pub symbols: String,
    /// The title of the list of acronyms.
    pub acronyms: String,
    /// The title of the bibliography.
    pub references: String,
    /// The title of the endnotes.
    pub notes: String,
    /// The title of the abstract.
    #[serde(rename = "abstract")]
    pub summary: String,
    /// The word before the keywords.
    pub keywords: String,
    /// What each kind of theorem is called: `theorem`, `lemma`, `proof`…
    pub theorems: BTreeMap<String, String>,
}

impl Words {
    /// What a kind of theorem is called. A kind the language has no word for (one the
    /// author made up) is called by its own name, with a capital.
    pub fn theorem(&self, kind: &str) -> String {
        if let Some(word) = self.theorems.get(kind) {
            return word.clone();
        }
        let mut letters = kind.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => String::new(),
        }
    }
}

/// The languages decker has words for: the code of each and its file. English is first
/// and stands in for the languages that are not here.
///
/// `include_str!` puts the content of a file in the program when it is compiled: nothing
/// is read from the disk when decker runs.
const FILES: [(&str, &str); 6] = [
    ("en", include_str!("../words/en.toml")),
    ("fr", include_str!("../words/fr.toml")),
    ("de", include_str!("../words/de.toml")),
    ("es", include_str!("../words/es.toml")),
    ("it", include_str!("../words/it.toml")),
    ("pt", include_str!("../words/pt.toml")),
];

/// The words of every language, read once.
///
/// A `OnceLock` holds a value that is worked out the first time it is asked for, then
/// kept for as long as the program runs.
fn all() -> &'static Vec<(&'static str, Words)> {
    static ALL: OnceLock<Vec<(&'static str, Words)>> = OnceLock::new();
    ALL.get_or_init(|| {
        // A file that cannot be read is left out; a test makes sure none is.
        FILES.iter().filter_map(|(code, file)| Some((*code, toml::from_str(file).ok()?))).collect()
    })
}

/// The words of a language, given as a code (`fr`, `pt-BR`): those of English when decker
/// has none for it.
///
/// ```
/// assert_eq!(decker_layout::words("fr-CA").table, "Tableau");
/// assert_eq!(decker_layout::words("xx").table, "Table");
/// ```
pub fn words(language: &str) -> &'static Words {
    let code = language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    let all = all();
    let found = all.iter().find(|(own, _)| *own == code).or(all.first());
    // `all` always has English: `the_file_of_every_language_is_complete` checks it.
    static NONE: OnceLock<Words> = OnceLock::new();
    found.map_or_else(|| NONE.get_or_init(empty), |(_, words)| words)
}

/// Words with nothing in them: what [`words`] would give if no file could be read, which
/// the tests rule out.
fn empty() -> Words {
    Words {
        figure: String::new(),
        table: String::new(),
        listing: String::new(),
        equation: String::new(),
        section: String::new(),
        chapter: String::new(),
        appendix: String::new(),
        page: String::new(),
        contents: String::new(),
        figures: String::new(),
        tables: String::new(),
        listings: String::new(),
        index: String::new(),
        symbols: String::new(),
        acronyms: String::new(),
        references: String::new(),
        notes: String::new(),
        summary: String::new(),
        keywords: String::new(),
        theorems: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_every_language_is_complete() {
        for (code, file) in FILES {
            let words: Words = toml::from_str(file).unwrap_or_else(|error| panic!("words/{code}.toml: {error}"));
            assert_eq!(words.theorems.len(), 8, "{code}");
        }
        assert_eq!(all().len(), FILES.len());
    }

    #[test]
    fn a_language_is_found_by_the_start_of_its_code() {
        assert_eq!(words("de").chapter, "Kapitel");
        assert_eq!(words("pt_BR").chapter, "Capítulo");
        assert_eq!(words("").chapter, "Chapter");
    }

    #[test]
    fn a_kind_of_theorem_without_a_word_is_called_by_its_name() {
        assert_eq!(words("fr").theorem("lemma"), "Lemme");
        assert_eq!(words("fr").theorem("conjecture"), "Conjecture");
    }
}
