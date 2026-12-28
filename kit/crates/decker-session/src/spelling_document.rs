//! Spell checking of a document: what the shared engine ([`crate::spelling`]) is given
//! (the blocks' texts) and what the window is told (misspelled words by block).
//!
//! A document names a text by a block and a [`Part`]; the engine is told so by
//! instantiating it with those: [`Spelling`] is the engine for documents.

use std::collections::HashMap;

use decker_doc::{Block, BlockId, Document, Part, Position};
use serde::Serialize;
use ts_rs::TS;

use crate::companions::Companions;
use crate::spelling::{tags_of, Checker, Item, LanguageUse, Passage, Suggestion, Word};
use crate::spelling_text::{known_names, texts_of};

/// The spell checking of one open document: the engine, with blocks as owners and parts of
/// blocks as sites.
pub type Spelling = Checker<BlockId, Part>;

/// One misspelled word: a range of places in one text of a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Misspelt {
    /// Which text of the block.
    pub part: Part,
    /// The place the word starts at (an offset of [`Position`]).
    pub start: usize,
    /// The place after its last letter.
    pub end: usize,
}

/// The misspelled words of one block, all its texts together. No words means the block is
/// clean now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct MisspeltBlock {
    /// The block.
    pub block: BlockId,
    /// Its misspelled words, in the order of its texts.
    pub words: Vec<Misspelt>,
}

/// What the window is told about misspelled words in a delta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Misspellings {
    /// Whether `blocks` lists every block that has misspelled words: the window forgets
    /// what it had. When false, `blocks` are the blocks that changed and the window
    /// replaces only those.
    pub whole: bool,
    /// The blocks to replace.
    pub blocks: Vec<MisspeltBlock>,
    /// Languages found in the text that have no dictionary, listed once each (the first
    /// time they are found): their words are not checked.
    pub no_dictionary: Vec<String>,
}

/// A misspelled word found by "next misspelled word" (F7): where it starts and ends, and whether
/// the search went round the end (or the start) of the document to find it, which the window
/// says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct FoundMisspelt {
    /// The place of its first letter.
    pub start: Position,
    /// The place after its last letter.
    pub end: Position,
    /// Whether the search started again from the other end of the document.
    pub wrapped: bool,
}

/// Where a place is in reading order: the block's rank, the text's rank in the block, the
/// offset. Words and the selection are compared by it.
pub(crate) type Rank = (usize, usize, usize);

/// The reading order of a document's texts: for each block, its rank and its texts' parts in
/// order. Made once for a search.
pub(crate) struct Order {
    /// The blocks by id, with their rank and the parts of their texts.
    blocks: HashMap<BlockId, (usize, Vec<Part>)>,
}

impl Order {
    /// The order of the texts of `document`.
    pub(crate) fn new(document: &Document) -> Order {
        let blocks = document
            .blocks()
            .iter()
            .enumerate()
            .map(|(rank, block)| (block.id, (rank, texts_of(block).into_iter().map(|(part, _)| part).collect())))
            .collect();
        Order { blocks }
    }

    /// The rank of a place; `None` for a block that is not there any more.
    pub(crate) fn rank(&self, block: BlockId, part: &Part, offset: usize) -> Option<Rank> {
        let (rank, parts) = self.blocks.get(&block)?;
        Some((*rank, parts.iter().position(|each| each == part).unwrap_or(0), offset))
    }
}

/// The texts of a document, for the engine.
fn items(document: &Document) -> impl Iterator<Item = Item<'_, BlockId, Part>> {
    let mut sections = decker_doc::SectionLanguages::default();
    document.blocks().iter().flat_map(move |block| {
        let language = sections.next(block);
        texts_of(block).into_iter().map(move |(site, text)| Item { owner: block.id, site, text, language })
    })
}

/// A word of the engine's, as the window is told it.
fn misspelt(word: Word<Part>) -> Misspelt {
    Misspelt { part: word.site, start: word.start, end: word.end }
}

impl Checker<BlockId, Part> {
    /// Waits for the dictionaries being read, and checks the document with them (see
    /// [`Checker::complete`]).
    pub(crate) fn complete_in(&mut self, document: &Document) {
        self.complete(items(document), &document.meta.language);
    }

    /// Checks the texts that changed since the last time, without telling (see
    /// [`Checker::check_again`]).
    pub(crate) fn look_again(&mut self, document: &Document) {
        self.check_again(items(document), &document.meta.language);
    }

    /// Checks the texts of the document that changed since the last time, and says what
    /// differs from what the window was told. `None` when nothing differs.
    pub fn report(&mut self, document: &Document, companions: &Companions) -> Option<Misspellings> {
        let names = known_names(&document.meta, companions);
        let report = self.check_items(items(document), names, &document.meta.language)?;
        let blocks = report
            .owners
            .into_iter()
            .map(|(block, words)| MisspeltBlock { block, words: words.into_iter().map(misspelt).collect() })
            .collect();
        Some(Misspellings { whole: report.whole, blocks, no_dictionary: report.no_dictionary })
    }

    /// The text at a place of the document, with the languages around it.
    fn passage<'a>(document: &'a Document, at: &Position) -> Option<(&'a Block, &'a decker_text::Text)> {
        Some((document.block(at.block)?, document.text(at.block, &at.part)?))
    }

    /// The word at a place of the document, whether the dictionary knows it, and what could
    /// replace it. `None` when there is no word there.
    pub fn suggest(&mut self, document: &Document, at: &Position) -> Option<Suggestion> {
        let (block, text) = Self::passage(document, at)?;
        let passage = Passage { text, language: document.language_of(block.id), main: &document.meta.language };
        self.suggest_in(&passage, at.offset)
    }

    /// The range of the word at a place, for replacing it.
    pub fn range_of_word(&mut self, document: &Document, at: &Position) -> Option<(usize, usize)> {
        let (block, text) = Self::passage(document, at)?;
        let passage = Passage { text, language: document.language_of(block.id), main: &document.meta.language };
        self.range_in(&passage, at.offset)
    }

    /// The misspelled word after (`forward`) or before the places given (the ends of the
    /// selection), as last checked: the first one starting at or after the last place, or
    /// the last one starting before the first place. With no place the search starts at the
    /// start (or end) of the document. Past the end it goes round, and says so. `None` when
    /// nothing is misspelled.
    pub fn next_after(&self, document: &Document, places: &[Position], forward: bool) -> Option<FoundMisspelt> {
        let order = Order::new(document);
        let mut words: Vec<(Rank, BlockId, &Part, usize, usize)> = self
            .wrong_words()
            .filter_map(|(block, part, start, end)| Some((order.rank(block, part, start)?, block, part, start, end)))
            .collect();
        words.sort_by_key(|word| word.0);
        let ranks = places.iter().filter_map(|at| order.rank(at.block, &at.part, at.offset));
        let from = if forward { ranks.max() } else { ranks.min() };
        let found = match (from, forward) {
            (Some(from), true) => words.iter().find(|word| word.0 >= from),
            (Some(from), false) => words.iter().rev().find(|word| word.0 < from),
            (None, _) => None,
        };
        let wrapped = found.is_none() && from.is_some();
        let found = found.or(if forward { words.first() } else { words.last() })?;
        let (_, block, part, start, end) = found;
        let at = |offset: usize| Position { block: *block, part: (*part).clone(), offset };
        Some(FoundMisspelt { start: at(*start), end: at(*end), wrapped })
    }

    /// The languages the document uses (its own, its blocks', its runs'), with whether
    /// each has a dictionary.
    pub fn languages(&mut self, document: &Document) -> Vec<LanguageUse> {
        let main = &document.meta.language;
        let mut tags = Vec::new();
        let mut sections = decker_doc::SectionLanguages::default();
        for block in document.blocks() {
            let language = sections.next(block);
            for (_, text) in texts_of(block) {
                tags.extend(tags_of(text, language, main));
            }
            tags.extend(language.map(str::to_string));
        }
        self.languages_of(main, tags)
    }
}
