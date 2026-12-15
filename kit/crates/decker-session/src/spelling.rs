//! Spell checking in the session: which blocks to check again, in which language, and what
//! the window is told.
//!
//! The work is split in three so that typing stays fast:
//!
//! - [`Spelling`] keeps, for each text of the document (a body, a caption, a cell, a note),
//!   the text as it was last checked and the misspelt places found. A text that is equal to
//!   the one kept is not checked again: only the blocks that changed are.
//! - Checking happens in [`Spelling::report`], which the session calls when it builds a
//!   delta (after typesetting), never while a key is being applied.
//! - What is sent is only the difference with what the window already has
//!   ([`Misspellings`]).
//!
//! The text given to `decker-spell` has one character per place of the text, as
//! [`Text::to_plain`] has, but every place that is not language is a space: formulas and
//! other atoms, code, text marked as deleted, and the places of another language. So an
//! offset found in it is an offset in the document.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use decker_doc::{Block, BlockId, Document, Part, Position};
use decker_spell::{append_word, config_folder, read_words, words, Folders, SpellError, Speller};
use decker_text::Text;
use serde::Serialize;
use ts_rs::TS;

use crate::companions::Companions;
use crate::spelling_text::{known_names, places_of, texts_of, Places};

/// The file of a document's folder that holds the words the document accepts.
pub const SPELLING_FILE: &str = "spelling.txt";

/// The file of the person's settings folder that holds the words they accepted everywhere.
pub const WORDS_FILE: &str = "words.txt";

/// How many suggestions are asked of the dictionary at most.
const SUGGESTIONS: usize = 6;

/// One misspelt word: a range of places in one text of a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Misspelt {
    /// Which text of the block.
    pub part: Part,
    /// The place the word starts at (an offset of [`Position`]).
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
}

/// The misspelt words of one block, all its texts together. No words means the block is
/// clean now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct MisspeltBlock {
    /// The block.
    pub block: BlockId,
    /// Its misspelt words, in the order of its texts.
    pub words: Vec<Misspelt>,
}

/// What the window is told about misspelt words in a delta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Misspellings {
    /// Whether `blocks` lists every block that has misspelt words: the window forgets
    /// what it had. When false, `blocks` are the blocks that changed and the window
    /// replaces only those.
    pub whole: bool,
    /// The blocks to replace.
    pub blocks: Vec<MisspeltBlock>,
    /// Languages found in the text that have no dictionary, listed once each (the first
    /// time they are found): their words are not checked.
    pub no_dictionary: Vec<String>,
}

/// The word at a place, and what could replace it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Suggestion {
    /// Which text of the block the word is in.
    pub part: Part,
    /// The place the word starts at.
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

/// A language the document uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct LanguageUse {
    /// The tag: `en-GB`, `fr`, `zxx`.
    pub tag: String,
    /// Whether it is the language of the document.
    pub document: bool,
    /// Whether decker has a dictionary for it. `zxx` has none and is not checked.
    pub has_dictionary: bool,
    /// Where the dictionary comes from (a file, or "built-in English (US)"); `None` when
    /// there is none.
    pub source: Option<String>,
}

/// What was found out about one text the last time it was checked.
struct Entry {
    /// The text as it was checked.
    text: Text,
    /// The language of its block as it was then.
    block_language: Option<String>,
    /// The misspelt ranges found, as `(start, end)`.
    wrong: Vec<(usize, usize)>,
    /// The round of [`Spelling::report`] that last saw this text; older ones are dropped.
    seen: u64,
}

/// The spell checking of one open document.
pub struct Spelling {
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
    /// The language of the document as last seen: another one asks for all new checks.
    language: String,
    /// What was found about each text.
    entries: HashMap<(BlockId, Part), Entry>,
    /// What the window has been told, by block, only for blocks with misspelt words.
    sent: HashMap<BlockId, Vec<Misspelt>>,
    /// Languages already said to have no dictionary.
    said: BTreeSet<String>,
    /// Languages found without a dictionary that the next report says.
    pending: Vec<String>,
    /// The number of the present round of [`Spelling::report`].
    round: u64,
    /// Whether the next report sends everything.
    everything: bool,
    /// How many texts were checked since the document was opened.
    checks: usize,
}

impl std::fmt::Debug for Spelling {
    /// The dictionaries are large and say nothing useful: only the state is shown.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Spelling").field("on", &self.on).field("checks", &self.checks).finish_non_exhaustive()
    }
}

impl Spelling {
    /// The checking of the document in `folder`, with the usual dictionaries and the
    /// settings folder of this computer.
    pub fn new(folder: &Path) -> Spelling {
        let mut spelling = Spelling {
            on: true,
            speller: Speller::new(Folders::standard()),
            folder: folder.to_path_buf(),
            person: config_folder(),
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
        };
        spelling.read_lists();
        spelling
    }

    /// Takes another settings folder (`None` for none): where `words.txt` and the person's
    /// dictionaries are. The computer's own dictionaries are no longer read: this is for
    /// tests, and for an app that keeps its settings elsewhere.
    pub fn use_config_folder(&mut self, person: Option<PathBuf>) {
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

    /// Turns checking on or off. Off, the window is told to draw nothing.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
    }

    /// How many texts were checked since the document was opened (not how many words).
    pub fn checks(&self) -> usize {
        self.checks
    }

    /// Every misspelt word as last checked: its block, its text and its range. The window
    /// asks for their boxes on the pages (see `OpenDocument::squiggles`).
    pub fn wrong_words(&self) -> impl Iterator<Item = (BlockId, &Part, usize, usize)> {
        self.entries
            .iter()
            .flat_map(|((block, part), entry)| entry.wrong.iter().map(move |(start, end)| (*block, part, *start, *end)))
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
    /// the window was told. `None` when nothing differs.
    pub fn report(&mut self, document: &Document, companions: &Companions) -> Option<Misspellings> {
        let everything = std::mem::take(&mut self.everything);
        if !self.on {
            let had = !self.sent.is_empty();
            self.sent.clear();
            self.entries.clear();
            return had.then(|| Misspellings { whole: true, blocks: Vec::new(), no_dictionary: Vec::new() });
        }
        let names = known_names(document, companions);
        if names != self.names || document.meta.language != self.language {
            self.language = document.meta.language.clone();
            self.teach(names);
        }
        self.round += 1;
        let now = self.check_blocks(document);
        let mut blocks = Vec::new();
        for (block, words) in &now {
            if everything || self.sent.get(block) != Some(words) {
                blocks.push(MisspeltBlock { block: *block, words: words.clone() });
            }
        }
        if !everything {
            let gone = self.sent.keys().filter(|block| !now.contains_key(block));
            blocks.extend(gone.map(|block| MisspeltBlock { block: *block, words: Vec::new() }));
        }
        self.sent = now;
        let no_dictionary = self.missing();
        let something = everything || !blocks.is_empty() || !no_dictionary.is_empty();
        something.then_some(Misspellings { whole: everything, blocks, no_dictionary })
    }

    /// Checks every text that is not as it was, and gives the misspelt words of the
    /// blocks that have some.
    fn check_blocks(&mut self, document: &Document) -> HashMap<BlockId, Vec<Misspelt>> {
        let mut now: HashMap<BlockId, Vec<Misspelt>> = HashMap::new();
        for block in document.blocks() {
            for (part, text) in texts_of(block) {
                let wrong = self.wrong_in(block, &part, text, &document.meta.language);
                if !wrong.is_empty() {
                    let found = wrong.into_iter().map(|(start, end)| Misspelt { part: part.clone(), start, end });
                    now.entry(block.id).or_default().extend(found);
                }
            }
        }
        // What was not seen this round is gone from the document.
        let round = self.round;
        self.entries.retain(|_, entry| entry.seen == round);
        now
    }

    /// The misspelt ranges of one text, from what was kept when the text is as it was.
    fn wrong_in(&mut self, block: &Block, part: &Part, text: &Text, document_language: &str) -> Vec<(usize, usize)> {
        let key = (block.id, part.clone());
        if let Some(entry) = self.entries.get_mut(&key) {
            if entry.text == *text && entry.block_language == block.attrs.language {
                entry.seen = self.round;
                return entry.wrong.clone();
            }
        }
        self.checks += 1;
        let language = block.attrs.language.as_deref();
        let wrong = self.check_text(text, language, document_language);
        let entry = Entry {
            text: text.clone(),
            block_language: block.attrs.language.clone(),
            wrong: wrong.clone(),
            seen: self.round,
        };
        self.entries.insert(key, entry);
        wrong
    }

    /// The misspelt ranges of a text, language by language.
    fn check_text(
        &mut self,
        text: &Text,
        block_language: Option<&str>,
        document_language: &str,
    ) -> Vec<(usize, usize)> {
        let places = places_of(text, block_language, document_language);
        let mut wrong = Vec::new();
        for (language, plain) in self.by_language(&places) {
            wrong.extend(self.speller.check(&plain, &language).into_iter().map(|range| (range.start, range.end)));
        }
        wrong.sort_unstable();
        wrong
    }

    /// The text to check for each language that is checked and has a dictionary: the places
    /// of other languages are blanked. Languages with no dictionary are noted, to be said
    /// once; `zxx` is not checked and not noted.
    fn by_language(&mut self, places: &Places) -> Vec<(String, String)> {
        let mut texts = Vec::new();
        for (index, language) in places.languages.iter().enumerate() {
            let has_letters =
                places.list.iter().any(|place| place.language == Some(index) && place.character.is_alphabetic());
            if !has_letters || language.eq_ignore_ascii_case("zxx") {
                continue;
            }
            if !self.speller.has_dictionary(language) {
                if self.said.insert(language.clone()) {
                    self.pending.push(language.clone());
                }
                continue;
            }
            let blanked =
                |place: &crate::spelling_text::Place| if place.language == Some(index) { place.character } else { ' ' };
            texts.push((language.clone(), places.list.iter().map(blanked).collect()));
        }
        texts
    }

    /// The languages with no dictionary that were not said yet.
    fn missing(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending)
    }

    /// The word at a place of the document, with its language; `None` when the place is
    /// not in or next to a word that is checked.
    fn word_at(&mut self, document: &Document, at: &Position) -> Option<(Suggestion, String)> {
        let block = document.block(at.block)?;
        let text = document.text(at.block, &at.part)?;
        let places = places_of(text, block.attrs.language.as_deref(), &document.meta.language);
        for (language, plain) in self.by_language(&places) {
            for range in words(&plain) {
                if range.start <= at.offset && at.offset <= range.end {
                    let word: String = plain.chars().skip(range.start).take(range.len()).collect();
                    let found = Suggestion {
                        part: at.part.clone(),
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

    /// The word at a place, whether the dictionary knows it, and what could replace it.
    /// `None` when there is no word there.
    pub fn suggest(&mut self, document: &Document, at: &Position) -> Option<Suggestion> {
        let (mut found, language) = self.word_at(document, at)?;
        found.misspelt = !self.speller.check(&found.word, &language).is_empty();
        if found.misspelt {
            found.suggestions = self.speller.suggest(&found.word, &language, SUGGESTIONS);
        }
        Some(found)
    }

    /// The range of the word at a place, for replacing it.
    pub fn range_of_word(&mut self, document: &Document, at: &Position) -> Option<(usize, usize)> {
        self.word_at(document, at).map(|(found, _)| (found.start, found.end))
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
            let reason = "decker does not know where to keep your settings on this computer".to_string();
            return Err(SpellError::Write { path: PathBuf::from(WORDS_FILE), reason });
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

    /// The languages the document uses (its own, its blocks', its runs'), with whether
    /// each has a dictionary.
    pub fn languages(&mut self, document: &Document) -> Vec<LanguageUse> {
        let own = if document.meta.language.is_empty() { "en" } else { document.meta.language.as_str() };
        let mut tags = vec![own.to_string()];
        for block in document.blocks() {
            tags.extend(block.attrs.language.clone());
            for (_, text) in texts_of(block) {
                tags.extend(places_of(text, None, own).languages);
            }
        }
        let mut seen = BTreeSet::new();
        let mut used = Vec::new();
        for tag in tags {
            if seen.insert(tag.clone()) {
                let source = self.speller.source(&tag);
                let has_dictionary = !tag.eq_ignore_ascii_case("zxx") && self.speller.has_dictionary(&tag);
                used.push(LanguageUse {
                    document: tag == own,
                    has_dictionary,
                    source: source.filter(|_| has_dictionary),
                    tag,
                });
            }
        }
        used
    }
}
