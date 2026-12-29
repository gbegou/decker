//! Blocks inside others, in a document that is a flat list.
//!
//! A block says how deep it is: 0 for one that stands by itself, 1 for one inside the theorem or the list item
//! before it, 2 for one inside a solution that is itself in a list item, and so on. What a block holds is what
//! follows it and is deeper. [`BlockAttrs::continues`] and [`BlockAttrs::deeper`] keep that depth; the code
//! that goes down one level reads it here.

use crate::block::{Block, BlockAttrs, BlockKind};

impl BlockAttrs {
    /// How many blocks this one is inside of.
    pub fn depth(&self) -> u8 {
        if self.continues {
            self.deeper.saturating_add(1)
        } else {
            0
        }
    }

    /// The same attributes at another depth.
    ///
    /// ```
    /// use decker_doc::BlockAttrs;
    ///
    /// let inside = BlockAttrs::default().at_depth(2);
    /// assert!(inside.continues);
    /// assert_eq!((inside.depth(), inside.clone().out().depth(), inside.within().depth()), (2, 1, 3));
    /// ```
    #[must_use]
    pub fn at_depth(self, depth: u8) -> BlockAttrs {
        BlockAttrs { continues: depth > 0, deeper: depth.saturating_sub(1), ..self }
    }

    /// The same attributes, one block further inside.
    #[must_use]
    pub fn within(self) -> BlockAttrs {
        let depth = self.depth().saturating_add(1);
        self.at_depth(depth)
    }

    /// The same attributes, for a block looked at from inside the one that holds it.
    #[must_use]
    pub fn out(self) -> BlockAttrs {
        let depth = self.depth().saturating_sub(1);
        self.at_depth(depth)
    }
}

/// The rank after the last block that is inside the one at `at`: `at + 1` when nothing is. It does not look at
/// whether a block of that kind can hold others.
///
/// ```
/// use decker_doc::{format::read, group_end};
///
/// let text = "1. Question.\n\n    ::: {.solution}\n    One.\n\n    Two.\n    :::\n\nNext.\n";
/// let document = read(text, &Default::default())?;
/// let depths: Vec<_> = document.blocks().iter().map(|block| block.attrs.depth()).collect();
/// assert_eq!(depths, [0, 1, 2, 0]);
/// assert_eq!((group_end(document.blocks(), 0), group_end(document.blocks(), 1)), (3, 3));
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn group_end(blocks: &[Block], at: usize) -> usize {
    let Some(head) = blocks.get(at) else { return at };
    let depth = head.attrs.depth();
    at + 1 + blocks[at + 1..].iter().take_while(|block| block.attrs.depth() > depth).count()
}

/// How deep what is written next to a block goes, once the caret is in it: beside it, or inside when it holds
/// others. What comes after an item of a list is not in it.
pub fn depth_next_to(block: &Block) -> u8 {
    let goes_in = block.kind.holds_blocks() && !matches!(block.kind, BlockKind::ListItem(_));
    block.attrs.depth().saturating_add(u8::from(goes_in))
}

/// The blocks inside another, as they are looked at from there.
#[must_use]
pub fn from_inside(inside: &[Block]) -> Vec<Block> {
    inside.iter().map(|block| Block { attrs: block.attrs.clone().out(), ..block.clone() }).collect()
}
