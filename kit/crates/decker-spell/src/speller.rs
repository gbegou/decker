//! The checker of a session: dictionaries loaded when a language is first used.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::dictionary::Dictionary;
use crate::folders::{Folders, Source};
use crate::words::words;

/// Checks texts in any language it has a dictionary for.
pub struct Speller {
    /// Where dictionaries are looked for.
    folders: Folders,
    /// The dictionary chosen for each language tag asked so far (`None` when there is none
    /// or it did not load), so that the folders are searched once per tag.
    chosen: HashMap<String, Option<Dictionary>>,
    /// The words accepted whatever the language: names, `spelling.txt`, `words.txt`.
    known: HashSet<String>,
}

impl Speller {
    /// A speller that looks for dictionaries in `folders`. Nothing is loaded yet.
    pub fn new(folders: Folders) -> Speller {
        Speller { folders, chosen: HashMap::new(), known: HashSet::new() }
    }

    /// Adds words that are always right: a name, an acronym, a word the person added. A
    /// word given in capitals or with a capital is accepted only so; one in small letters
    /// is accepted with a capital too (`tank` and `Tank`).
    pub fn add_known_words<'a>(&mut self, words: impl IntoIterator<Item = &'a str>) {
        self.known.extend(words.into_iter().map(str::trim).filter(|word| !word.is_empty()).map(str::to_string));
    }

    /// Forgets every known word added so far: the caller gives the new list after.
    pub fn clear_known_words(&mut self) {
        self.known.clear();
    }

    /// Forgets the dictionaries found, so that the folders are searched again: after the
    /// person added one.
    pub fn refresh(&mut self) {
        self.chosen.clear();
    }

    /// Where the dictionary of `language` comes from, or `None` when it has none (a language
    /// with no dictionary is not checked; the window can say so).
    pub fn source(&mut self, language: &str) -> Option<String> {
        self.folders.choose(language).map(|source| source.describe())
    }

    /// Whether `language` has a dictionary that loads.
    pub fn has_dictionary(&mut self, language: &str) -> bool {
        self.dictionary(language).is_some()
    }

    /// The misspelt words of `text` in `language`, as ranges of characters, in order. Empty
    /// when the language has no dictionary or is `zxx`.
    pub fn check(&mut self, text: &str, language: &str) -> Vec<Range<usize>> {
        self.load_once(language);
        let Some(dictionary) = self.chosen.get(language).and_then(Option::as_ref) else { return Vec::new() };
        let chars: Vec<char> = text.chars().collect();
        let mut wrong = Vec::new();
        for range in words(text) {
            let word: String = chars[range.clone()].iter().collect();
            if !is_right(&word, dictionary, &self.known) {
                wrong.push(range);
            }
        }
        wrong
    }

    /// Up to `most` suggestions for a misspelt word, the likeliest first. Empty when the
    /// language has no dictionary.
    pub fn suggest(&mut self, word: &str, language: &str, most: usize) -> Vec<String> {
        self.dictionary(language).map(|dictionary| dictionary.suggest(word, most)).unwrap_or_default()
    }

    /// Loads the dictionary of a language if that was not done yet.
    fn load_once(&mut self, language: &str) {
        if !self.chosen.contains_key(language) {
            let loaded = self.folders.choose(language).and_then(|source| load(&source));
            self.chosen.insert(language.to_string(), loaded);
        }
    }

    /// The dictionary of a language, loaded the first time.
    fn dictionary(&mut self, language: &str) -> Option<&Dictionary> {
        self.load_once(language);
        self.chosen.get(language).and_then(Option::as_ref)
    }
}

/// Whether a word is right: in the dictionary or among the known words, as written or in
/// small letters.
fn is_right(word: &str, dictionary: &Dictionary, known: &HashSet<String>) -> bool {
    known.contains(word) || known.contains(&word.to_lowercase()) || dictionary.accepts(word)
}

/// Loads the dictionary of a source; `None` when it does not load.
fn load(source: &Source) -> Option<Dictionary> {
    match source {
        Source::File(path) => Dictionary::from_files(path).ok(),
        Source::BuiltIn(built_in) => Dictionary::from_text(built_in.affix, built_in.words, &source.describe()).ok(),
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// A speller with only the built-in dictionaries.
    fn speller() -> Speller {
        Speller::new(Folders::default())
    }

    #[test]
    fn english_words_are_checked_and_suggested() {
        let mut speller = speller();
        let text = "Waves in a tnak, and the sea doesn't mind.";
        assert_eq!(speller.check(text, "en-US"), [11..15]);
        assert!(speller.suggest("wavse", "en", 5).contains(&"waves".to_string()));
        assert!(speller.has_dictionary("en"));
    }

    #[test]
    fn british_spelling_is_checked_with_its_own_dictionaries() {
        let mut speller = Speller::new(Folders { person: None, system: vec![] });
        let text = "The colour of the sea we organise.";
        assert!(speller.check(text, "en-GB").is_empty(), "-ise and -our are British");
        assert_eq!(speller.check(text, "en-US"), [4..10, 25..33], "colour and organise are not American");
        assert_eq!(speller.check("We organize.", "en-GB"), [3..11], "the -ise dictionary wants organise");
        assert!(speller.check("The colour we organize.", "en-GB-oxendict").is_empty(), "Oxford: -our and -ize");
        assert!(speller.check("The colour we organize.", "en-CA").is_empty());
        assert!(speller.check("The colour we organise.", "en-AU").is_empty());
    }

    #[test]
    fn french_words_are_checked_with_both_apostrophes() {
        let mut speller = speller();
        assert!(speller.check("Les vagues dans l'eau et l\u{2019}eau du bassin.", "fr").is_empty());
        assert_eq!(speller.check("Les vaguse du bassin", "fr"), [4..10]);
        assert!(speller.suggest("vaguse", "fr-CA", 5).contains(&"vague".to_string()));
    }

    #[test]
    fn a_language_without_a_dictionary_and_zxx_are_not_checked() {
        let mut speller = speller();
        assert!(speller.check("Hier ist ein Fehlr", "de").is_empty());
        assert!(!speller.has_dictionary("de"));
        assert!(speller.check("tnak", "zxx").is_empty());
        assert!(speller.suggest("tnak", "de", 3).is_empty());
    }

    #[test]
    fn known_words_are_accepted_in_any_language() {
        let mut speller = speller();
        speller.add_known_words(["tnak", "Poincar\u{e9}", ""]);
        assert!(speller.check("A tnak, a Tnak.", "en").is_empty());
        assert!(speller.check("Poincar\u{e9} wrote.", "en").is_empty());
        assert_eq!(speller.check("A Poincar\u{e9}s tnaks.", "en").len(), 2);
    }

    #[test]
    fn skipped_words_are_not_checked() {
        let mut speller = speller();
        assert!(speller.check("DNS at https://qwzx.org with x_1 and @fig:qwzx in H2O.", "en").is_empty());
    }

    #[test]
    fn a_dictionary_of_the_person_is_used_and_found_after_a_refresh() {
        let folder = std::env::temp_dir().join(format!("decker-spell-speller-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut speller = Speller::new(Folders { person: Some(folder.clone()), system: vec![] });
        assert!(!speller.has_dictionary("it"));
        std::fs::write(folder.join("it_IT.aff"), "SET UTF-8\n").unwrap();
        std::fs::write(folder.join("it_IT.dic"), "2\nacqua\nonda\n").unwrap();
        assert!(!speller.has_dictionary("it"), "the answer is kept until a refresh");
        speller.refresh();
        assert_eq!(speller.check("acqua e onda e mare", "it-IT"), [15..19]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
