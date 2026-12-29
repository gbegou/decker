//! What joins two blocks keeps the editions of their words: a line of the key never goes in the question above it,
//! which everybody reads.

use std::collections::BTreeSet;
use std::ops::Range;

use super::{EditError, Editor};
use crate::block::{Block, BlockId};

/// What decides who reads a block: its tags, and those of each block it is in.
type Readers = BTreeSet<BTreeSet<String>>;

/// Who reads each of these blocks.
fn readers<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> Vec<(BlockId, Readers)> {
    let mut open: Vec<(u8, BTreeSet<String>)> = Vec::new();
    let read = |block: &Block| {
        let depth = block.attrs.depth();
        open.retain(|(outer, _)| *outer < depth);
        open.push((depth, block.tags().map(String::from).collect()));
        (block.id, open.iter().map(|(_, tags)| tags).filter(|tags| !tags.is_empty()).cloned().collect())
    };
    blocks.into_iter().map(read).collect()
}

impl Editor<'_> {
    /// Whether the blocks at two ranks are in the same editions.
    pub(super) fn same_editions(&self, one: usize, other: usize) -> bool {
        let all = readers(self.document.blocks());
        all[one].1 == all[other].1
    }

    /// Checks that nothing changes readers when the blocks at `gone` are taken away, and, with `words`, when the text
    /// of the first of these two blocks goes in the second. What a solution holds would be left to the question before
    /// it when the solution alone goes.
    ///
    /// # Errors
    ///
    /// [`EditError::OtherEditions`].
    pub(super) fn keep_editions(&self, gone: &Range<usize>, words: Option<(usize, usize)>) -> Result<(), EditError> {
        let blocks = self.document.blocks();
        if blocks.iter().all(|block| block.tags().next().is_none()) {
            return Ok(());
        }
        let before = readers(blocks);
        let left = blocks.iter().enumerate().filter(|(rank, _)| !gone.contains(rank)).map(|(_, block)| block);
        let still = before.iter().enumerate().filter(|(rank, _)| !gone.contains(rank)).map(|(_, one)| one);
        let is_kept = readers(left).iter().eq(still) && words.is_none_or(|(from, to)| before[from].1 == before[to].1);
        if is_kept {
            Ok(())
        } else {
            Err(EditError::OtherEditions)
        }
    }
}
