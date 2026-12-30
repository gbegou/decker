//! The guard on every command: words never change readers without anybody saying so.
//!
//! A line of the key that slips into the question above it, or a paragraph left behind when the solution around it is
//! taken away, would be read by everybody. So the readers of each block are compared before and after a command,
//! whatever the command is, and one that changes them is refused.
//!
//! Two things may change them, and both are what somebody said of a block: its tags, and that it is a solution. The
//! guard sees that by itself, from what the block is before and after. What such a block holds goes with it.

use std::collections::{BTreeMap, BTreeSet};

use super::{EditError, Editor};
use crate::block::{BlockId, Part};
use crate::document::Document;
use crate::edition::Readers;
use crate::operation::Operation;

/// The conditions an edition must meet, in no order: what decides who reads a block.
type Conditions = BTreeSet<BTreeSet<String>>;

/// What the guard looks at beside the blocks that are there before and after.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Moved {
    /// The words of the first of these blocks, which goes away, end up in the second.
    pub words: Option<(BlockId, BlockId)>,
    /// Fewer people may read a block after. It is so when a change is decided: a solution that was struck comes back
    /// around what it held.
    pub may_hide: bool,
}

/// A block as the guard sees it.
struct Seen {
    /// Who reads it.
    readers: Conditions,
    /// The blocks it is in, and itself, each with what it says itself.
    chain: Vec<(BlockId, Conditions)>,
    /// Whether it has words of its own. An empty line may go anywhere.
    has_words: bool,
}

/// The conditions as a set, to compare them.
fn set(readers: &Readers<'_>) -> Conditions {
    readers.conditions().map(|any| any.iter().map(|tag| (*tag).to_string()).collect()).collect()
}

/// Each block of a document. One that is struck is taken as gone, since it will be: what it holds stays without it.
fn seen(document: &Document) -> BTreeMap<BlockId, Seen> {
    let mut open: Vec<(u8, BlockId, Conditions)> = Vec::new();
    let mut all = BTreeMap::new();
    for block in document.blocks().iter().filter(|block| !block.is_struck()) {
        let depth = block.attrs.depth();
        open.retain(|(outer, ..)| *outer < depth);
        open.push((depth, block.id, set(&block.readers())));
        let seen = Seen {
            readers: open.iter().flat_map(|(.., own)| own.clone()).collect(),
            chain: open.iter().map(|(_, id, own)| (*id, own.clone())).collect(),
            has_words: block.kind.text(&Part::Body).is_none_or(|text| !text.is_empty()),
        };
        all.insert(block.id, seen);
    }
    all
}

/// The readers of each block before a command, to compare with those after it.
pub(super) struct Before(Option<BTreeMap<BlockId, Seen>>);

impl Editor<'_> {
    /// Notes who reads what before these operations. Typing in a block changes nothing of it, and is not looked at.
    pub(super) fn readers_before(&self, operations: &[Operation], moved: Moved) -> Before {
        let is_of_blocks = |operation: &Operation| {
            matches!(
                operation,
                Operation::InsertBlock { .. }
                    | Operation::RemoveBlock { .. }
                    | Operation::MoveBlock { .. }
                    | Operation::SetAttrs { .. }
                    | Operation::SetKind { .. }
            )
        };
        let is_looked_at = moved.words.is_some() || operations.iter().any(is_of_blocks);
        let has_tags = || self.document.blocks().iter().any(|block| !block.readers().are_all());
        Before((is_looked_at && has_tags()).then(|| seen(self.document)))
    }

    /// Whether the words of the document, as it is now, have the readers they had.
    ///
    /// # Errors
    ///
    /// [`EditError::OtherEditions`].
    pub(super) fn same_readers(&self, Before(before): &Before, moved: Moved) -> Result<(), EditError> {
        // Without a tag before, one that is there now was given.
        let Some(before) = before else { return Ok(()) };
        let after = seen(self.document);
        let is_kept =
            |was: &Seen, is: &Seen| was.readers == is.readers || moved.may_hide && is.readers.is_superset(&was.readers);
        // Whether a block that one of the two is in says something else in the other document.
        let is_said = |of: &Seen, other: &BTreeMap<BlockId, Seen>| {
            let own = |id: &BlockId| other.get(id).and_then(|seen| seen.chain.last()).map(|(_, own)| own);
            of.chain.iter().any(|(id, was)| own(id).is_some_and(|own| own != was))
        };
        let is_fine = |(id, was): (&BlockId, &Seen)| {
            let Some(is) = after.get(id) else { return true };
            !was.has_words || !is.has_words || is_kept(was, is) || is_said(was, &after) || is_said(is, before)
        };
        let words_stay = moved.words.is_none_or(|(from, to)| match (before.get(&from), before.get(&to)) {
            (Some(from), Some(to)) => from.readers == to.readers,
            _ => true,
        });
        if words_stay && before.iter().all(is_fine) {
            Ok(())
        } else {
            Err(EditError::OtherEditions)
        }
    }

    /// Whether two blocks have the same readers.
    pub(super) fn read_by_the_same(&self, one: BlockId, other: BlockId) -> bool {
        let all = seen(self.document);
        all.get(&one).map(|seen| &seen.readers) == all.get(&other).map(|seen| &seen.readers)
    }
}
