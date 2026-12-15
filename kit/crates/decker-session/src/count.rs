//! Counting words.

use decker_doc::{Block, BlockId, BlockKind, Document, Part};
use decker_text::{InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How long a document, or a part of it, is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Counts {
    /// The words. A formula, a citation or a reference counts as one.
    pub words: usize,
    /// The characters, spaces included.
    pub characters: usize,
}

impl Counts {
    /// Adds the counts of a text, notes included. Text marked as deleted is not counted:
    /// it is no longer part of what the document says.
    fn add(&mut self, text: &Text) {
        // Whether the element before ended inside a word: a word may be cut in several
        // elements (half of it in italics), and is still one word.
        let mut inside = false;
        for inline in text.inlines() {
            let deleted =
                inline.revision.as_ref().is_some_and(|revision| revision.change == decker_text::Change::Deleted);
            if deleted {
                continue;
            }
            match &inline.kind {
                InlineKind::Run(run) => {
                    for character in run.text.chars() {
                        let letter = !character.is_whitespace();
                        self.words += usize::from(letter && !inside);
                        self.characters += 1;
                        inside = letter;
                    }
                }
                InlineKind::Note(note) => self.add(&note.content),
                // Marks print nothing; a line break separates words.
                InlineKind::IndexMark(_) => {}
                InlineKind::LineBreak => inside = false,
                _ => {
                    self.words += usize::from(!inside);
                    inside = true;
                }
            }
        }
    }
}

/// The counts of a block: its texts, captions and cells included.
pub fn count_block(block: &Block) -> Counts {
    let mut counts = Counts::default();
    // Code is not prose: a listing counts for its caption alone.
    for part in block.kind.parts() {
        if matches!((&block.kind, &part), (BlockKind::Code(_), Part::Body)) {
            continue;
        }
        if let Some(text) = block.kind.text(&part) {
            counts.add(text);
        }
    }
    counts
}

/// The counts of a piece of text, notes included.
pub fn count_text(text: &Text) -> Counts {
    let mut counts = Counts::default();
    counts.add(text);
    counts
}

/// The counts of the section a block is in: from the title above it (or the start of
/// the document) up to the next title of the same level or a higher one, sub-sections
/// included. Blocks marked as deleted are left out.
pub fn count_section(document: &Document, block: BlockId) -> Counts {
    let blocks = document.blocks();
    let at = document.index_of(block).unwrap_or(0);
    let level_of = |block: &Block| match &block.kind {
        BlockKind::Heading(heading) => Some(heading.level),
        _ => None,
    };
    // The title the section starts with, and its level; 0 before the first title.
    let (start, level) =
        (0..=at).rev().find_map(|rank| level_of(&blocks[rank]).map(|level| (rank, level))).unwrap_or((0, 0));
    let mut total = Counts::default();
    for (rank, block) in blocks.iter().enumerate().skip(start) {
        // The next title that is not below this one ends the section; before the first
        // title, any title does.
        if rank > start && level_of(block).is_some_and(|other| level == 0 || other <= level) {
            break;
        }
        let deleted =
            block.attrs.revision.as_ref().is_some_and(|revision| revision.change == decker_text::Change::Deleted);
        if !deleted {
            let counts = count_block(block);
            total.words += counts.words;
            total.characters += counts.characters;
        }
    }
    total
}

/// The counts of a document: the sum of its blocks. Blocks marked as deleted are left
/// out; the title block is not counted.
///
/// ```
/// let document = decker_doc::format::read("# Deep water\n\nWaves *travel* far.\n", &Default::default())?;
/// let counts = decker_session::count(&document);
/// assert_eq!((counts.words, counts.characters), (5, 27));
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn count(document: &Document) -> Counts {
    let mut total = Counts::default();
    for block in document.blocks() {
        let deleted =
            block.attrs.revision.as_ref().is_some_and(|revision| revision.change == decker_text::Change::Deleted);
        if !deleted {
            let counts = count_block(block);
            total.words += counts.words;
            total.characters += counts.characters;
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The number of words of a document given as its text.
    fn words(text: &str) -> usize {
        count(&decker_doc::format::read(text, &BTreeSet::new()).expect("a document")).words
    }

    #[test]
    fn a_word_cut_by_a_change_of_style_is_one_word() {
        assert_eq!(words("An un**believ**able wave.\n"), 3);
    }

    #[test]
    fn formulas_and_citations_count_as_one_word_and_notes_are_counted() {
        assert_eq!(words("The speed $c = sqrt(g h)$ [@lamb1932].^[Two words.]\n"), 6);
    }

    #[test]
    fn deleted_text_is_not_counted() {
        assert_eq!(words("Deep [cold ]{.deletion author=\"A\"}[dark ]{.insertion author=\"A\"}water.\n"), 3);
    }
}
