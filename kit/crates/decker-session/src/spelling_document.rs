//! Spell checking of a document: what the shared engine ([`crate::spelling`]) is given
//! (the blocks' texts) and what the window is told (misspelt words by block).
//!
//! A document names a text by a block and a [`Part`]; the engine is told so by
//! instantiating it with those: [`Spelling`] is the engine for documents.

use decker_doc::{Block, BlockId, Document, Part, Position};
use serde::Serialize;
use ts_rs::TS;

use crate::companions::Companions;
use crate::spelling::{tags_of, Checker, Item, LanguageUse, Passage, Suggestion, Word};
use crate::spelling_text::{known_names, texts_of};

/// The spell checking of one open document: the engine, with blocks as owners and parts of
/// blocks as sites.
pub type Spelling = Checker<BlockId, Part>;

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

/// The texts of a document, for the engine.
fn items(document: &Document) -> impl Iterator<Item = Item<'_, BlockId, Part>> {
    document.blocks().iter().flat_map(|block| {
        let language = block.attrs.language.as_deref();
        texts_of(block).into_iter().map(move |(site, text)| Item { owner: block.id, site, text, language })
    })
}

/// A word of the engine's, as the window is told it.
fn misspelt(word: Word<Part>) -> Misspelt {
    Misspelt { part: word.site, start: word.start, end: word.end }
}

impl Checker<BlockId, Part> {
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
        let passage = Passage { text, language: block.attrs.language.as_deref(), main: &document.meta.language };
        self.suggest_in(&passage, at.offset)
    }

    /// The range of the word at a place, for replacing it.
    pub fn range_of_word(&mut self, document: &Document, at: &Position) -> Option<(usize, usize)> {
        let (block, text) = Self::passage(document, at)?;
        let passage = Passage { text, language: block.attrs.language.as_deref(), main: &document.meta.language };
        self.range_in(&passage, at.offset)
    }

    /// The languages the document uses (its own, its blocks', its runs'), with whether
    /// each has a dictionary.
    pub fn languages(&mut self, document: &Document) -> Vec<LanguageUse> {
        let main = &document.meta.language;
        let mut tags = Vec::new();
        for block in document.blocks() {
            for (_, text) in texts_of(block) {
                tags.extend(tags_of(text, block.attrs.language.as_deref(), main));
            }
            tags.extend(block.attrs.language.clone());
        }
        self.languages_of(main, tags)
    }
}
