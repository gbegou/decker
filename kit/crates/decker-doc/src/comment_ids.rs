//! The ids of comments in the texts of blocks: which there are, and changing them.
//!
//! The id of a comment is only good in its document. When texts of two documents meet (the
//! files of the chapters, the copies of two people), the ids of one are changed so that they
//! say the same as those of the other, or nothing the other says.

use std::collections::{BTreeMap, BTreeSet};

use crate::block::{Block, BlockKind};
use crate::comment::{Comment, CommentId};
use crate::diff::each_text;
use crate::document::Document;

/// The ids of the comments whose passages are in a block.
pub(crate) fn ids_in(kind: &BlockKind) -> BTreeSet<u64> {
    let texts = kind.parts().into_iter().filter_map(|part| kind.text(&part));
    texts.flat_map(decker_text::Text::comment_ids).collect()
}

/// Blocks with the ids of their comments changed by `id`.
pub(crate) fn renumbered(blocks: &[Block], id: &dyn Fn(u64) -> u64) -> Vec<Block> {
    let change = |block: &Block| {
        let mut block = block.clone();
        renumber(&mut block.kind, id);
        block
    };
    blocks.iter().map(change).collect()
}

/// Changes the ids of the comments of one block.
fn renumber(kind: &mut BlockKind, id: &dyn Fn(u64) -> u64) {
    if !ids_in(kind).is_empty() {
        each_text(kind, |_, text| *text = std::mem::take(text).renumber_comments(id));
    }
}

/// Gives the same id to the same comment in several documents, for a comparison of the three
/// sides of a merge.
///
/// Two copies of a document number their comments each on its own: the third comment here is
/// not the third there. A comment is known by what was said, by whom and when, which nobody
/// can change afterwards.
#[derive(Default)]
pub(crate) struct SharedIds {
    /// The comments met so far, by their id.
    known: Vec<(u64, Comment)>,
}

impl SharedIds {
    /// A document with the ids shared with those given before. The first one given keeps its
    /// ids.
    pub fn of(&mut self, document: &Document) -> Document {
        let mut ids: BTreeMap<u64, u64> = BTreeMap::new();
        for comment in &document.comments {
            let own = comment.id.0;
            let used: BTreeSet<u64> = ids.values().copied().collect();
            // Two comments that say the same are kept apart: each is met once.
            let free = || self.known.iter().filter(|(id, _)| !used.contains(id));
            let same = free().find(|(_, known)| known.note == comment.note);
            // An anonymous copy has no names: its comments kept their numbers.
            let unsigned = || free().find(|(id, known)| *id == own && known.note.text == comment.note.text);
            let id = match same.or_else(unsigned) {
                Some((id, _)) => *id,
                None => {
                    let id = if self.known.iter().any(|(id, _)| *id == own) { self.next() } else { own };
                    self.known.push((id, comment.clone()));
                    id
                }
            };
            ids.insert(own, id);
        }
        if ids.iter().all(|(own, id)| own == id) {
            return document.clone();
        }
        let new = |id: u64| ids.get(&id).copied().unwrap_or(id);
        let mut shared = document.clone();
        shared.kinds_mut().for_each(|kind| renumber(kind, &new));
        for text in [&mut shared.meta.title, &mut shared.meta.summary] {
            *text = std::mem::take(text).renumber_comments(&new);
        }
        for comment in &mut shared.comments {
            comment.id = CommentId(new(comment.id.0));
        }
        shared.comments.sort_by_key(|comment| comment.id);
        shared
    }

    /// An id no comment has yet.
    fn next(&self) -> u64 {
        self.known.iter().map(|(id, _)| *id).max().unwrap_or(0) + 1
    }
}
