//! The checker of a session: dictionaries loaded when a language is first used.
//!
//! Reading a dictionary takes up to half a second, too long for a key press to wait: a caller
//! who must not wait asks [`Speller::prepare`] first, which reads it on a thread aside, and checks
//! once it says yes. A dictionary is read once for all the sessions (`shelf.rs`).

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, OnceLock};

use crate::dictionary::Dictionary;
use crate::folders::Folders;
use crate::shelf;
use crate::words::words;

/// The dictionary found for a language tag: empty while it is looked for and read, `None`
/// inside when the language has none. Shared with the thread that fills it.
type Chosen = Arc<OnceLock<Option<Arc<Dictionary>>>>;

/// Checks texts in any language it has a dictionary for.
pub struct Speller {
    /// Where dictionaries are looked for.
    folders: Folders,
    /// The dictionary chosen for each language tag asked so far, so that the folders are
    /// searched once per tag.
    chosen: HashMap<String, Chosen>,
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

    /// The misspelled words of `text` in `language`, as ranges of characters, in order. Empty
    /// when the language has no dictionary or is `zxx`.
    pub fn check(&mut self, text: &str, language: &str) -> Vec<Range<usize>> {
        let Some(dictionary) = self.dictionary(language) else { return Vec::new() };
        let chars: Vec<char> = text.chars().collect();
        let mut wrong = Vec::new();
        for range in words(text) {
            let word: String = chars[range.clone()].iter().collect();
            if !is_right(&word, &dictionary, &self.known) {
                wrong.push(range);
            }
        }
        wrong
    }

    /// Up to `most` suggestions for a misspelled word, the likeliest first. Empty when the
    /// language has no dictionary.
    pub fn suggest(&mut self, word: &str, language: &str, most: usize) -> Vec<String> {
        self.dictionary(language).map(|dictionary| dictionary.suggest(word, most)).unwrap_or_default()
    }

    /// Has the dictionary of a language looked for and read on a thread of its own, and says
    /// whether that is done: from then on nothing here waits for it. For a caller who has
    /// better to do meanwhile, and asks again later.
    pub fn prepare(&mut self, language: &str) -> bool {
        if let Some(chosen) = self.chosen.get(language) {
            return chosen.get().is_some();
        }
        let chosen = self.place(language);
        let (filled, folders, tag) = (Arc::clone(&chosen), self.folders.clone(), language.to_string());
        let reader = std::thread::Builder::new().name("dictionary".to_string());
        let started = reader.spawn(move || {
            // A file that makes the reader panic is a language without a dictionary: whoever
            // waits for it must not wait for ever.
            let find = AssertUnwindSafe(|| find(&folders, &tag));
            filled.get_or_init(|| catch_unwind(find).unwrap_or(None));
        });
        // With no thread to be had, it is done here.
        started.is_err() && {
            chosen.get_or_init(|| find(&self.folders, language));
            true
        }
    }

    /// The place of the dictionary of a language, which may be empty.
    fn place(&mut self, language: &str) -> Chosen {
        Arc::clone(self.chosen.entry(language.to_string()).or_default())
    }

    /// The dictionary of a language, found and read the first time. When a thread is at it
    /// (see [`Speller::prepare`]), this waits for that thread.
    fn dictionary(&mut self, language: &str) -> Option<Arc<Dictionary>> {
        let chosen = self.place(language);
        chosen.get_or_init(|| find(&self.folders, language)).clone()
    }
}

/// Whether a word is right: in the dictionary or among the known words, as written or in
/// small letters.
fn is_right(word: &str, dictionary: &Dictionary, known: &HashSet<String>) -> bool {
    known.contains(word) || known.contains(&word.to_lowercase()) || dictionary.accepts(word)
}

/// Finds the dictionary of a language and takes it from the shelf.
fn find(folders: &Folders, language: &str) -> Option<Arc<Dictionary>> {
    folders.choose(language).and_then(|source| shelf::take(&source))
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
    fn a_dictionary_prepared_aside_comes_and_is_shared() {
        let mut one = speller();
        // Asked again until it has come, as a session does.
        while !one.prepare("en-US") {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(one.check("a tnak", "en-US"), [2..6]);
        let mut other = speller();
        let (mine, theirs) = (one.dictionary("en-US"), other.dictionary("en-US"));
        assert!(mine.zip(theirs).is_some_and(|(mine, theirs)| Arc::ptr_eq(&mine, &theirs)), "read once");
        // A language without a dictionary is ready too: there is nothing to wait for.
        while !one.prepare("de") {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!one.has_dictionary("de"));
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
