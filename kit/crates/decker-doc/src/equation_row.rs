//! Rows of equations: several equations one under the other, their `=` in one column.
//!
//! An equation with `aligned` goes with the one right above it, whatever that one is aligned with
//! itself: three in a row are one row. Each keeps its own number and its own label. When the first
//! one is `lettered`, the row has a single number and each equation a letter: 3a, 3b, 3c.

use std::collections::{BTreeMap, HashMap};

use crate::block::{Block, BlockId, BlockKind};
use crate::document::Document;
use crate::editions::ApartParts;

/// Goes through the blocks of a document, one after the other, and gives the ranks of the equations that share a
/// number.
///
/// What is counted apart, such as a solution, has rows of its own, and does not cut a row of the text: an edition that
/// leaves it out has the same numbers.
///
/// ```
/// use decker_doc::{format, EquationRows};
///
/// let source = "$$ a = b $$ {.lettered}\n\n$$ c = d $$ {.aligned}\n\n$$ e = f $$\n";
/// let document = format::read(source, &Default::default()).unwrap();
/// let mut rows = EquationRows::default();
/// let ranks: Vec<_> = document.blocks().iter().map(|block| rows.next(block, None)).collect();
/// assert_eq!(ranks, [Some(0), Some(1), None]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct EquationRows {
    /// The row being read in the text.
    text: OpenRow,
    /// Those being read in what is counted apart, by the letter before its numbers.
    apart: HashMap<String, OpenRow>,
}

/// A row being read.
#[derive(Debug, Clone, Copy, Default)]
struct OpenRow {
    /// Whether the last block is an equation, which the next one can go with.
    open: bool,
    /// Whether the equations of the row have letters.
    lettered: bool,
    /// How many letters the row has given.
    letters: usize,
}

impl EquationRows {
    /// Takes the next block, and gives the rank of its letter, from 0, when it has one. `apart` is what
    /// [`crate::ApartParts`] says of the block.
    pub fn next(&mut self, block: &Block, apart: Option<&str>) -> Option<usize> {
        // What a tracked change removes takes no letter.
        self.take(block, apart, !block.is_struck())
    }

    /// Takes the next block, which has a letter only if it is `counted`.
    pub(crate) fn take(&mut self, block: &Block, apart: Option<&str>, counted: bool) -> Option<usize> {
        match apart {
            Some(letter) => self.apart.entry(letter.to_string()).or_default().take(block, counted),
            None => {
                self.apart.clear();
                self.text.take(block, counted)
            }
        }
    }
}

impl OpenRow {
    /// Takes the next block, as [`EquationRows::take`].
    fn take(&mut self, block: &Block, counted: bool) -> Option<usize> {
        let BlockKind::Equation(equation) = &block.kind else {
            self.open = false;
            return None;
        };
        if !(self.open && equation.aligned) {
            *self = OpenRow { open: true, lettered: equation.lettered, letters: 0 };
        }
        let letter = (self.lettered && equation.numbered && counted).then_some(self.letters);
        self.letters += usize::from(letter.is_some());
        letter
    }
}

impl Document {
    /// The rank of each equation among those of its row that share a number, from 0: 3a, 3b. Those of no such row have
    /// none.
    pub fn equation_ranks(&self) -> BTreeMap<BlockId, usize> {
        let (mut parts, mut rows) = (ApartParts::of(&self.meta), EquationRows::default());
        self.blocks().iter().filter_map(|block| Some((block.id, rows.next(block, parts.next(block))?))).collect()
    }
}

/// How many of the first blocks are one row of equations: 1 for an equation alone, 0 when the first is
/// no equation.
pub fn row_length(blocks: &[Block]) -> usize {
    let is_equation = |block: &Block| matches!(block.kind, BlockKind::Equation(_));
    if !blocks.first().is_some_and(is_equation) {
        return 0;
    }
    let follows = |block: &&Block| matches!(&block.kind, BlockKind::Equation(equation) if equation.aligned);
    1 + blocks[1..].iter().take_while(follows).count()
}
