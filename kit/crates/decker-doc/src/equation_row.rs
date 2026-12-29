//! Rows of equations: several equations one under the other, their `=` in one column.
//!
//! An equation with `aligned` goes with the one right above it, whatever that one is aligned with
//! itself: three in a row are one row. Each keeps its own number and its own label. When the first
//! one is `lettered`, the row has a single number and each equation a letter: 3a, 3b, 3c.

use crate::block::{Block, BlockKind};

/// Goes through the blocks of a document, one after the other, and says which equations are in one row.
///
/// ```
/// use decker_doc::{format, EquationRows};
///
/// let source = "$$ a = b $$ {.lettered}\n\n$$ c = d $$ {.aligned}\n\n$$ e = f $$\n";
/// let document = format::read(source, &Default::default()).unwrap();
/// let mut rows = EquationRows::default();
/// let letters: Vec<_> = document.blocks().iter().map(|block| rows.next(block).letter).collect();
/// assert_eq!(letters, [Some(0), Some(1), None]);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct EquationRows {
    /// Whether the last block is an equation, which the next one can go with.
    open: bool,
    /// Whether the equations of the row have letters.
    lettered: bool,
    /// How many letters the row has given.
    letters: usize,
}

/// Where a block stands in a row of equations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InRow {
    /// Whether it goes with the equation right above it.
    pub follows: bool,
    /// The rank of its letter, from 0, when it has one.
    pub letter: Option<usize>,
}

impl EquationRows {
    /// Takes the next block.
    pub fn next(&mut self, block: &Block) -> InRow {
        // What a tracked change removes takes no letter.
        self.take(block, !block.is_struck())
    }

    /// Takes the next block, which has a letter only if it is `counted`.
    pub(crate) fn take(&mut self, block: &Block, counted: bool) -> InRow {
        let BlockKind::Equation(equation) = &block.kind else {
            self.open = false;
            return InRow { follows: false, letter: None };
        };
        let follows = self.open && equation.aligned;
        if !follows {
            *self = EquationRows { open: true, lettered: equation.lettered, letters: 0 };
        }
        let letter = (self.lettered && equation.numbered && counted).then_some(self.letters);
        self.letters += usize::from(letter.is_some());
        InRow { follows, letter }
    }
}

/// How many of the first blocks are one row of equations: 1 for an equation alone, 0 when the first is
/// no equation.
pub fn row_length(blocks: &[Block]) -> usize {
    let Some(first) = blocks.first().filter(|first| matches!(first.kind, BlockKind::Equation(_))) else { return 0 };
    let mut rows = EquationRows::default();
    rows.next(first);
    1 + blocks[1..].iter().take_while(|block| rows.next(block).follows).count()
}
