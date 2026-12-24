//! The spell checking engine, shared by documents and presentations: which texts to check
//! again, in which language, with which known words, and what was found.
//!
//! A document and a presentation are made of the same texts ([`Text`]) but name them
//! differently: a block and a part, or a slide and an element and a part. So the engine
//! is written once, over two kinds of name that the caller chooses:
//!
//! - an **owner** `O`, the unit the window is told about (a block; a slide), and
//! - a **site** `K`, which text of that owner (a part of a block; a paragraph or a cell of
//!   an element of a slide, or the slide's notes).
//!
//! The document's adapter is `spelling_document.rs`, the presentation's `slides/spell.rs`;
//! each turns its model into [`Item`]s and the engine's [`Report`] into its own wire types.
//!
//! The work is split so that typing stays fast:
//!
//! - [`Checker`] keeps, for each text, the text as it was last checked and the misspelled
//!   places found. A text equal to the one kept is not checked again: only what changed is.
//! - Checking happens in [`Checker::check_items`], which a session calls when it builds a
//!   delta (after typesetting), never while a key is being applied.
//! - What is reported is only the difference with what the window already has.
//!
//! The text given to `decker-spell` has one character per place of the text, as
//! [`Text::to_plain`] has, but every place that is not language is a space: formulas and
//! other atoms, code, text marked as deleted, and the places of another language. So an
//! offset found in it is an offset in the text.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::path::{Path, PathBuf};

use decker_spell::{append_word, read_words, settings_folder, words, Folders, SpellError, Speller};
use decker_text::Text;
use serde::Serialize;
use ts_rs::TS;

use crate::spelling_text::{places_of, Place, Places};

/// The file of a document's (or presentation's) folder that holds the words it accepts.
pub const SPELLING_FILE: &str = "spelling.txt";

/// The file of the person's settings folder that holds the words they accepted everywhere.
pub const WORDS_FILE: &str = "words.txt";

/// How many suggestions are asked of the dictionary at most.
const SUGGESTIONS: usize = 6;

/// The word at a place, and what could replace it. Where it is (its text) is what the
/// caller asked at: this gives the range inside that text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Suggestion {
    /// The place the word starts at, in its text.
    pub start: usize,
    /// The place after the word.
    pub end: usize,
    /// The word as written.
    pub word: String,
    /// The language it was checked in.
    pub language: String,
    /// Whether the dictionary does not know it.
    pub misspelt: bool,
    /// Up to six words that could replace it, the likeliest first. Empty for a word that
    /// is right.
    pub suggestions: Vec<String>,
}

/// A language a document or a presentation uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct LanguageUse {
    /// The tag: `en-GB`, `fr`, `zxx`.
    pub tag: String,
    /// Whether it is the language of the document (or of the presentation).
    pub document: bool,
    /// Whether decker has a dictionary for it. `zxx` has none and is not checked.
    pub has_dictionary: bool,
    /// Where the dictionary comes from (a file, or "built-in English (US)"); `None` when
    /// there is none.
    pub source: Option<String>,
}

/// One text to check: where it is, and what to know about it.
pub(crate) struct Item<'a, O, K> {
    /// The owner the result is reported under.
    pub owner: O,
    /// Which text of the owner.
    pub site: K,
    /// The text.
    pub text: &'a Text,
    /// The language its owner gives it (a block's, a text box's); `None` for the main
    /// language. A run's own language wins over it.
    pub language: Option<&'a str>,
}

/// A text and the languages around it, for asking about one word of it.
pub(crate) struct Passage<'a> {
    /// The text.
    pub text: &'a Text,
    /// The language its owner gives it.
    pub language: Option<&'a str>,
    /// The language of the document or presentation.
    pub main: &'a str,
}

/// One misspelled word of a text: where the text is and the range in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Word<K> {
    /// Which text of the owner.
    pub site: K,
    /// The place the word starts at.
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
}

/// What a check found that the window does not know yet.
pub(crate) struct Report<O, K> {
    /// Whether `owners` lists every owner that has misspelled words (the window forgets what
    /// it had), or only those that changed.
    pub whole: bool,
    /// The owners to replace, each with all its misspelled words; none means it is clean.
    pub owners: Vec<(O, Vec<Word<K>>)>,
    /// Languages found in the text that have no dictionary, listed once each.
    pub no_dictionary: Vec<String>,
}

/// What was found out about one text the last time it was checked.
struct Entry {
    /// The text as it was checked.
    text: Text,
    /// The language its owner gave it as it was then.
    language: Option<String>,
    /// The misspelled ranges found, as `(start, end)`.
    wrong: Vec<(usize, usize)>,
    /// The round of [`Checker::check_items`] that last saw this text; older ones are dropped.
    seen: u64,
}

/// The spell checking of one open document or presentation. `O` names what the window is
/// told about, `K` which text of it (see the module).
pub struct Checker<O, K> {
    /// Whether checking is on. Off, nothing is checked and nothing is reported.
    on: bool,
    /// The checker, with its dictionaries.
    speller: Speller,
    /// The folder of the document, where `spelling.txt` is.
    folder: PathBuf,
    /// The person's settings folder, where `words.txt` and their dictionaries are.
    person: Option<PathBuf>,
    /// The words of `spelling.txt`.
    document_words: Vec<String>,
    /// The words of `words.txt`.
    person_words: Vec<String>,
    /// The words the person chose to ignore until the document is closed.
    ignored: Vec<String>,
    /// The names found in the notations, the bibliography and the title block, as last
    /// given to the speller.
    names: Vec<String>,
    /// The main language as last seen: another one asks for all new checks.
    language: String,
    /// What was found about each text.
    entries: HashMap<(O, K), Entry>,
    /// What the window has been told, by owner, only for owners with misspelled words.
    sent: HashMap<O, Vec<Word<K>>>,
    /// Languages already said to have no dictionary.
    said: BTreeSet<String>,
    /// Languages found without a dictionary that the next report says.
    pending: Vec<String>,
    /// The number of the present round of [`Checker::check_items`].
    round: u64,
    /// Whether the next report sends everything.
    everything: bool,
    /// How many texts were checked since the document was opened.
    checks: usize,
    /// Whether dictionaries are read on a thread of their own, the texts being left unchecked
    /// until they have come (see [`Checker::read_aside`]).
    aside: bool,
    /// The languages whose dictionary is being read.
    awaited: BTreeSet<String>,
}

impl<O, K> std::fmt::Debug for Checker<O, K> {
    /// The dictionaries are large and say nothing useful: only the state is shown.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Checker").field("on", &self.on).field("checks", &self.checks).finish_non_exhaustive()
    }
}

impl<O: Copy + Eq + Hash, K: Clone + Eq + Hash> Checker<O, K> {
    /// The checking of the document in `folder`, with the usual dictionaries and the
    /// settings folder of this computer.
    pub fn new(folder: &Path) -> Checker<O, K> {
        let mut checker = Checker {
            on: true,
            speller: Speller::new(Folders::standard()),
            folder: folder.to_path_buf(),
            person: settings_folder(),
            document_words: Vec::new(),
            person_words: Vec::new(),
            ignored: Vec::new(),
            names: Vec::new(),
            language: String::new(),
            entries: HashMap::new(),
            sent: HashMap::new(),
            said: BTreeSet::new(),
            pending: Vec::new(),
            round: 0,
            everything: true,
            checks: 0,
            aside: false,
            awaited: BTreeSet::new(),
        };
        checker.read_lists();
        checker
    }

    /// Takes another settings folder (`None` for none): where `words.txt` and the person's
    /// dictionaries are. The computer's own dictionaries are no longer read: this is for
    /// tests, and for an app that keeps its settings elsewhere.
    pub fn use_settings_folder(&mut self, person: Option<PathBuf>) {
        let dictionaries = person.as_ref().map(|folder| folder.join("dictionaries"));
        self.speller = Speller::new(Folders { person: dictionaries, system: Vec::new() });
        self.person = person;
        self.read_lists();
        self.forget();
    }

    /// Reads `spelling.txt` and `words.txt` again. A list that cannot be read counts as
    /// empty: the words are then checked, which is the safe side.
    pub fn read_lists(&mut self) {
        self.document_words = read_words(&self.folder.join(SPELLING_FILE)).unwrap_or_default();
        self.person_words =
            self.person.as_ref().and_then(|folder| read_words(&folder.join(WORDS_FILE)).ok()).unwrap_or_default();
        self.forget();
    }

    /// Reads the words of the document in another folder from now on: the document went on in a copy.
    pub fn goes_on(&mut self, folder: &Path) {
        self.folder = folder.to_path_buf();
        self.read_lists();
    }

    /// From now on, no check waits for a dictionary: a text in a language whose dictionary is
    /// not read yet counts as right, and [`Checker::has_come`] says when to check again. A
    /// window's session works so: reading a dictionary takes long, and the first page and the
    /// first keys would wait for it. Without this (a script, a test), a check is complete.
    pub fn read_aside(&mut self) {
        self.aside = true;
    }

    /// Whether a dictionary is being read, so that the texts are not all checked.
    pub fn awaits(&self) -> bool {
        !self.awaited.is_empty()
    }

    /// Whether a dictionary that was awaited has come since the last time: the next report
    /// then checks every text again.
    pub fn has_come(&mut self) -> bool {
        let before = self.awaited.len();
        let speller = &mut self.speller;
        self.awaited.retain(|language| !speller.prepare(language));
        let come = self.awaited.len() < before;
        if come {
            self.entries.clear();
        }
        come
    }

    /// Waits for the dictionaries being read and checks the texts with them: for a question of
    /// the person about all misspelled words. What the window is told comes with the next report,
    /// as it would have.
    pub(crate) fn complete<'a>(&mut self, items: impl Iterator<Item = Item<'a, O, K>>, language: &str) {
        if !self.on || !self.awaits() {
            return;
        }
        for awaited in &self.awaited {
            self.speller.has_dictionary(awaited);
        }
        self.entries.clear();
        self.round += 1;
        self.check_all(items, language);
    }

    /// Checks the texts that changed, for [`Checker::wrong_words`]. What the window is told
    /// comes with the next report, as it would have.
    pub(crate) fn check_again<'a>(&mut self, items: impl Iterator<Item = Item<'a, O, K>>, language: &str) {
        if self.on {
            self.round += 1;
            self.check_all(items, language);
        }
    }

    /// Turns checking on or off. Off, the window is told to draw nothing.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
    }

    /// How many texts were checked since the document was opened (not how many words).
    pub fn checks(&self) -> usize {
        self.checks
    }

    /// Every misspelled word as last checked: its owner, its text and its range. The window
    /// asks for their boxes on the pages (see `OpenDocument::squiggles`).
    pub fn wrong_words(&self) -> impl Iterator<Item = (O, &K, usize, usize)> {
        self.entries
            .iter()
            .flat_map(|((owner, site), entry)| entry.wrong.iter().map(move |(start, end)| (*owner, site, *start, *end)))
    }

    /// The folder where the person can put a dictionary (`name.dic` and `name.aff`);
    /// `None` when the person's settings folder is not known.
    pub fn dictionary_folder(&self) -> Option<PathBuf> {
        self.person.as_ref().map(|folder| folder.join("dictionaries"))
    }

    /// Makes the next report send everything: a window was opened.
    pub fn resend(&mut self) {
        self.everything = true;
    }

    /// Drops what was found, so that every text is checked again at the next report.
    fn forget(&mut self) {
        self.entries.clear();
        self.names.clear();
    }

    /// Gives the speller the words it accepts everywhere.
    fn teach(&mut self, names: Vec<String>) {
        self.speller.clear_known_words();
        let lists = [&names, &self.document_words, &self.person_words, &self.ignored];
        for list in lists {
            self.speller.add_known_words(list.iter().map(String::as_str));
        }
        self.names = names;
        self.entries.clear();
    }

    /// Checks the texts that changed since the last time, and says what differs from what
    /// the window was told. `None` when nothing differs. `names` are the words that are right
    /// whatever the language (see `known_names`), `language` the main language.
    pub(crate) fn check_items<'a>(
        &mut self,
        items: impl Iterator<Item = Item<'a, O, K>>,
        names: Vec<String>,
        language: &str,
    ) -> Option<Report<O, K>> {
        let everything = std::mem::take(&mut self.everything);
        if !self.on {
            let had = !self.sent.is_empty();
            self.sent.clear();
            self.entries.clear();
            self.awaited.clear();
            return had.then(|| Report { whole: true, owners: Vec::new(), no_dictionary: Vec::new() });
        }
        if names != self.names || language != self.language {
            self.language = language.to_string();
            self.teach(names);
        }
        self.round += 1;
        let now = self.check_all(items, language);
        let mut owners = Vec::new();
        for (owner, words) in &now {
            if everything || self.sent.get(owner) != Some(words) {
                owners.push((*owner, words.clone()));
            }
        }
        if !everything {
            let gone = self.sent.keys().filter(|owner| !now.contains_key(owner));
            owners.extend(gone.map(|owner| (*owner, Vec::new())));
        }
        self.sent = now;
        let no_dictionary = std::mem::take(&mut self.pending);
        let something = everything || !owners.is_empty() || !no_dictionary.is_empty();
        something.then_some(Report { whole: everything, owners, no_dictionary })
    }

    /// Checks every text that is not as it was, and gives the misspelled words of the owners
    /// that have some.
    fn check_all<'a>(&mut self, items: impl Iterator<Item = Item<'a, O, K>>, main: &str) -> HashMap<O, Vec<Word<K>>> {
        let mut now: HashMap<O, Vec<Word<K>>> = HashMap::new();
        for item in items {
            let wrong = self.wrong_in(&item, main);
            if !wrong.is_empty() {
                let found = wrong.into_iter().map(|(start, end)| Word { site: item.site.clone(), start, end });
                now.entry(item.owner).or_default().extend(found);
            }
        }
        // What was not seen this round is gone.
        let round = self.round;
        self.entries.retain(|_, entry| entry.seen == round);
        now
    }

    /// The misspelled ranges of one text, from what was kept when the text is as it was.
    fn wrong_in(&mut self, item: &Item<'_, O, K>, main: &str) -> Vec<(usize, usize)> {
        let key = (item.owner, item.site.clone());
        if let Some(entry) = self.entries.get_mut(&key) {
            if entry.text == *item.text && entry.language.as_deref() == item.language {
                entry.seen = self.round;
                return entry.wrong.clone();
            }
        }
        self.checks += 1;
        let wrong = self.check_text(item.text, item.language, main);
        let entry = Entry {
            text: item.text.clone(),
            language: item.language.map(str::to_string),
            wrong: wrong.clone(),
            seen: self.round,
        };
        self.entries.insert(key, entry);
        wrong
    }

    /// The misspelled ranges of a text, language by language.
    fn check_text(&mut self, text: &Text, language: Option<&str>, main: &str) -> Vec<(usize, usize)> {
        let places = places_of(text, language, main);
        let mut wrong = Vec::new();
        for (language, plain) in self.by_language(&places, self.aside) {
            wrong.extend(self.speller.check(&plain, &language).into_iter().map(|range| (range.start, range.end)));
        }
        wrong.sort_unstable();
        wrong
    }

    /// The text to check for each language that is checked and has a dictionary: the places
    /// of other languages are blanked. Languages with no dictionary are noted, to be said
    /// once; `zxx` is not checked and not noted. With `aside`, a language whose dictionary is
    /// not read yet is left out and awaited.
    fn by_language(&mut self, places: &Places, aside: bool) -> Vec<(String, String)> {
        let mut texts = Vec::new();
        for (index, language) in places.languages.iter().enumerate() {
            let has_letters =
                places.list.iter().any(|place| place.language == Some(index) && place.character.is_alphabetic());
            if !has_letters || language.eq_ignore_ascii_case("zxx") {
                continue;
            }
            if aside && !self.speller.prepare(language) {
                self.awaited.insert(language.clone());
                continue;
            }
            if !self.speller.has_dictionary(language) {
                if self.said.insert(language.clone()) {
                    self.pending.push(language.clone());
                }
                continue;
            }
            let blanked = |place: &Place| if place.language == Some(index) { place.character } else { ' ' };
            texts.push((language.clone(), places.list.iter().map(blanked).collect()));
        }
        texts
    }

    /// The word at a place of a text, with its language; `None` when the place is not in or
    /// next to a word that is checked.
    fn word_at(&mut self, passage: &Passage<'_>, offset: usize) -> Option<(Suggestion, String)> {
        let places = places_of(passage.text, passage.language, passage.main);
        // The person asks about this word: that waits for its dictionary.
        for (language, plain) in self.by_language(&places, false) {
            for range in words(&plain) {
                if range.start <= offset && offset <= range.end {
                    let word: String = plain.chars().skip(range.start).take(range.len()).collect();
                    let found = Suggestion {
                        start: range.start,
                        end: range.end,
                        word,
                        language: language.clone(),
                        misspelt: false,
                        suggestions: Vec::new(),
                    };
                    return Some((found, language));
                }
            }
        }
        None
    }

    /// The word at a place of a text, whether the dictionary knows it, and what could replace
    /// it. `None` when there is no word there.
    pub(crate) fn suggest_in(&mut self, passage: &Passage<'_>, offset: usize) -> Option<Suggestion> {
        let (mut found, language) = self.word_at(passage, offset)?;
        found.misspelt = !self.speller.check(&found.word, &language).is_empty();
        if found.misspelt {
            found.suggestions = self.speller.suggest(&found.word, &language, SUGGESTIONS);
        }
        Some(found)
    }

    /// The range of the word at a place of a text, for replacing it.
    pub(crate) fn range_in(&mut self, passage: &Passage<'_>, offset: usize) -> Option<(usize, usize)> {
        self.word_at(passage, offset).map(|(found, _)| (found.start, found.end))
    }

    /// Accepts a word until the document is closed.
    pub fn ignore_once(&mut self, word: &str) {
        self.ignored.push(word.trim().to_string());
        self.relearn();
    }

    /// Accepts a word in this document for good: it is added to `spelling.txt`, which is
    /// written whole beside the old one and then put in its place.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be read or written.
    pub fn ignore_in_document(&mut self, word: &str) -> Result<(), SpellError> {
        append_word(&self.folder.join(SPELLING_FILE), word)?;
        self.document_words = read_words(&self.folder.join(SPELLING_FILE))?;
        self.relearn();
        Ok(())
    }

    /// Accepts a word in every document: it is added to `words.txt` of the settings folder.
    ///
    /// # Errors
    ///
    /// [`SpellError`] when the file cannot be read or written, or this computer has no
    /// settings folder.
    pub fn add_to_dictionary(&mut self, word: &str) -> Result<(), SpellError> {
        let Some(folder) = &self.person else {
            return Err(SpellError::NoFolder);
        };
        let path = folder.join(WORDS_FILE);
        append_word(&path, word)?;
        self.person_words = read_words(&path)?;
        self.relearn();
        Ok(())
    }

    /// Gives the speller its words again after one was added, and checks everything anew.
    fn relearn(&mut self) {
        let names = std::mem::take(&mut self.names);
        self.teach(names);
    }

    /// The languages in use, given by their tags (the main one is added first), with whether
    /// each has a dictionary. Each appears once.
    pub(crate) fn languages_of(&mut self, main: &str, tags: Vec<String>) -> Vec<LanguageUse> {
        let main = if main.is_empty() { "en" } else { main };
        let mut seen = BTreeSet::new();
        let mut used = Vec::new();
        for tag in std::iter::once(main.to_string()).chain(tags) {
            if seen.insert(tag.clone()) {
                let source = self.speller.source(&tag);
                // One that is being read is there: whether it loads is known when it has come.
                let reading = self.aside && !self.speller.prepare(&tag);
                let has_dictionary = !tag.eq_ignore_ascii_case("zxx")
                    && if reading { source.is_some() } else { self.speller.has_dictionary(&tag) };
                used.push(LanguageUse {
                    document: tag == main,
                    has_dictionary,
                    source: source.filter(|_| has_dictionary),
                    tag,
                });
            }
        }
        used
    }
}

/// The tags of the languages a text uses in its runs, for [`Checker::languages_of`].
pub(crate) fn tags_of(text: &Text, block_language: Option<&str>, main: &str) -> Vec<String> {
    block_language.map(str::to_string).into_iter().chain(places_of(text, None, main).languages).collect()
}
