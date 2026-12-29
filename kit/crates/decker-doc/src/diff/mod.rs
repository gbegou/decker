//! The difference between two documents, shown as tracked changes.
//!
//! [`diff`] takes a document as it was and as it is, and gives the document as it is
//! with everything that changed marked: words and blocks that are new as inserted, words
//! and blocks that are gone put back and marked as deleted. It is how a version of the
//! history, or the copy a co-author sends back, is reviewed: with the same marks, and the
//! same Accept and Reject, as changes tracked while typing.
//!
//! Accepting every change of the result gives the new document; rejecting them gives the
//! text of the old one.
//!
//! # How documents are compared
//!
//! 1. The blocks are lined up: those that are exactly the same in both are found first
//!    (`align.rs`).
//! 2. Between them, a block that is gone and a block that is new are taken as one block
//!    that was edited when they are of the same kind and alike: two paragraphs that share
//!    half their words, two tables of the same shape. Their texts are then compared word
//!    by word (`words.rs`).
//! 3. What is left is a block removed or a block added, marked as a whole.
//!
//! A change of style alone (a word made bold) is not shown; the result has the style of the
//! new document. Neither is a change in the title block.
//!
//! ```
//! use decker_doc::edit::Stamp;
//! use decker_doc::{diff, BlockKind, Document, Paragraph};
//! use decker_text::Text;
//!
//! let paragraph = |text: &str| BlockKind::Paragraph(Paragraph { text: Text::plain(text) });
//! let (mut before, mut after) = (Document::new(), Document::new());
//! before.push(paragraph("The deep water"));
//! after.push(paragraph("The deep cold water"));
//!
//! let compared = diff(&before, &after, &Stamp { author: "Ana".into(), date: String::new() });
//! let BlockKind::Paragraph(result) = &compared.blocks()[0].kind else { unreachable!() };
//! let changes = result.text.revisions();
//! assert_eq!(changes.len(), 1);
//! assert_eq!(changes[0].0, 9..14, "the word that was added, with its space");
//! ```

mod align;
mod compare;
mod merge;
mod signed;
mod signed_words;
mod words;

use decker_text::{Change, Text};

use crate::block::{Block, BlockAttrs, BlockKind, Part};
use crate::document::Document;
use crate::edit::Stamp;
use crate::operation::Operation;

use align::align_by_worth;
pub(crate) use align::{align, Step};
pub use compare::{compare, Comparison, TitleChange, VersionState};
pub(crate) use merge::{each_formula, each_inline};
pub use merge::{merge, resaved, translated, Merged};
pub use signed_words::{signed_words, SignedWords};
pub(crate) use words::retyped;
pub(crate) use words::without_comments;

/// Whether two blocks are the same, unchanged. The file their chapter is kept in is not
/// looked at: nothing a reader sees differs.
fn exact(a: &Block, b: &Block) -> bool {
    a.attrs == b.attrs
        && match (&a.kind, &b.kind) {
            (BlockKind::Heading(a), BlockKind::Heading(b)) => {
                (a.level, a.numbered, a.appendix, &a.text) == (b.level, b.numbered, b.appendix, &b.text)
            }
            (a, b) => a == b,
        }
}

/// How alike two texts must be, from 0 to 1, for their blocks to be taken as one block
/// that was edited rather than one removed and one added.
const ALIKE: f64 = 0.5;

/// A block of the result, before the document gives it an id.
type Draft = (BlockAttrs, BlockKind);

/// Compares two documents: gives `after` with what differs from `before` shown as tracked
/// changes signed by `stamp`.
pub fn diff(before: &Document, after: &Document, stamp: &Stamp) -> Document {
    let (old, new) = (before.blocks(), after.blocks());
    let steps = align(old, new, exact);
    let mut drafts: Vec<Draft> = Vec::new();
    // The blocks removed and added since the last block that is the same in both.
    let (mut removed, mut added): (Vec<&Block>, Vec<&Block>) = (Vec::new(), Vec::new());
    for step in steps {
        match step {
            Step::Removed(a) => removed.push(&old[a]),
            Step::Added(b) => added.push(&new[b]),
            Step::Same(_, b) => {
                drafts.extend(changed(&removed, &added, stamp));
                removed.clear();
                added.clear();
                drafts.push((new[b].attrs.clone(), new[b].kind.clone()));
            }
        }
    }
    drafts.extend(changed(&removed, &added, stamp));
    let mut result = Document::new();
    result.meta = after.meta.clone();
    result.layout = after.layout.clone();
    result.proposals.clone_from(&after.proposals);
    result.differences.clone_from(&after.differences);
    for (attrs, kind) in drafts {
        result.insert(usize::MAX, attrs, kind);
    }
    for comment in &after.comments {
        // Putting a comment cannot fail.
        let _ = result.apply(Operation::PutComment { comment: comment.clone() });
    }
    result
}

/// The blocks that stand for a stretch where the documents differ: `removed` in the old
/// one, `added` in the new. Blocks alike are paired and compared inside; the others are
/// marked as a whole.
fn changed(removed: &[&Block], added: &[&Block], stamp: &Stamp) -> Vec<Draft> {
    let mut drafts = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < removed.len() && b < added.len() {
        if alike(removed[a], added[b]) {
            drafts.push(edited(removed[a], added[b], stamp));
            (a, b) = (a + 1, b + 1);
        } else if added[b + 1..].iter().any(|later| alike(removed[a], later)) {
            // The old block has its pair further on: the new one here came before it.
            drafts.push(whole(added[b], Change::Inserted, stamp));
            b += 1;
        } else {
            drafts.push(whole(removed[a], Change::Deleted, stamp));
            a += 1;
        }
    }
    drafts.extend(removed[a..].iter().map(|block| whole(block, Change::Deleted, stamp)));
    drafts.extend(added[b..].iter().map(|block| whole(block, Change::Inserted, stamp)));
    drafts
}

/// A block marked as inserted or deleted as a whole.
fn whole(block: &Block, change: Change, stamp: &Stamp) -> Draft {
    let revision = decker_text::Revision { change, author: stamp.author.clone(), date: stamp.date.clone() };
    let mut kind = block.kind.clone();
    if change == Change::Deleted {
        // A block of the old document comes back without its comments: they were the old
        // document's.
        each_text(&mut kind, |_, text| *text = words::without_comments(text));
    }
    (BlockAttrs { revision: Some(revision), ..block.attrs.clone() }, kind)
}

/// Calls `change` for each text of a kind of block, with which text it is.
pub(crate) fn each_text(kind: &mut BlockKind, mut change: impl FnMut(&Part, &mut Text)) {
    let mut parts = kind.parts();
    // The caption a lone picture lost must show as a change: `parts` leaves out an empty one.
    if matches!(kind, BlockKind::Figure(_)) && !parts.contains(&Part::Picture(0)) {
        parts.insert(0, Part::Picture(0));
    }
    for part in parts {
        if let Some(text) = kind.text_mut(&part) {
            change(&part, text);
        }
    }
}

/// A kind of block with all its texts emptied: what is left is its shape (the size of a
/// table, the file of a picture, the level of a heading).
fn shape(kind: &BlockKind) -> BlockKind {
    let mut shape = kind.clone();
    each_text(&mut shape, |_, text| *text = Text::new());
    shape
}

/// Whether an old block and a new one are taken as the same block, edited.
fn alike(old: &Block, new: &Block) -> bool {
    // `discriminant` tells which variant of the enum a value is, whatever it holds.
    if std::mem::discriminant(&old.kind) != std::mem::discriminant(&new.kind) {
        return false;
    }
    match (old.kind.text(&Part::Body), new.kind.text(&Part::Body)) {
        // Blocks that are a text: alike when their words are.
        (Some(old_text), Some(new_text)) => words::likeness(old_text, new_text) >= ALIKE,
        // The others (figures, tables, code): alike when only their texts differ.
        _ => !old.kind.parts().is_empty() && shape(&old.kind) == shape(&new.kind),
    }
}

/// The new block with each of its texts compared with the same text of the old block.
fn edited(old: &Block, new: &Block, stamp: &Stamp) -> Draft {
    let mut kind = new.kind.clone();
    each_text(&mut kind, |part, text| {
        // A text the old block does not have is compared with nothing: all of it is new.
        let before = old.kind.text(part).cloned().unwrap_or_default();
        *text = words::diff_text(&before, text, &stamp.author, &stamp.date);
    });
    (new.attrs.clone(), kind)
}
