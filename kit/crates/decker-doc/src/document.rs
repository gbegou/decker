//! The document: its blocks, in order, and what goes with them.
//!
//! [`Document`] is all that `document.md` says, in memory. Its blocks are private on purpose:
//! they are changed by operations only (`operation.rs`), each of which knows how to undo
//! itself. A change made any other way could not be undone, nor shown as a tracked change.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;
use ts_rs::TS;

use decker_layout::Layout;
use decker_text::Text;

use crate::block::{Block, BlockAttrs, BlockId, BlockKind, Paragraph, Part};
use crate::comment::Comment;
use crate::diagnostic::Diagnostic;
use crate::difference::Difference;
use crate::layout_proposal::LayoutProposal;
use crate::meta::Metadata;
use crate::nesting::group_end;

/// A place in the text of a document: where a caret can stand.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Position {
    /// The block the text belongs to, by its id: a block moved elsewhere keeps its positions.
    pub block: BlockId,
    /// Which text of the block.
    pub part: Part,
    /// The offset in that text (see [`decker_text::Text`] for how offsets count).
    pub offset: usize,
}

impl Position {
    /// A position in the body of a block.
    pub fn body(block: BlockId, offset: usize) -> Position {
        Position { block, part: Part::Body, offset }
    }
}

/// A document.
///
/// The blocks are private: they change only through [`Document::insert`] and the
/// operations (`operation.rs`), which keep every id unique. Read them with
/// [`Document::blocks`].
///
/// Two documents are equal when they say the same: the count that gives new ids is not
/// compared, since undoing a command does not give its ids back.
#[derive(Debug, Clone, Default)]
pub struct Document {
    /// The title block and what applies to the whole document.
    pub meta: Metadata,
    /// How the document looks on the page: the options the author chose, starting from a
    /// base layout.
    pub layout: Layout,
    /// The blocks, in reading order.
    blocks: Vec<Block>,
    /// The comments, in the order of their ids. Where each applies is in the text (see
    /// [`crate::Comment`]).
    pub comments: Vec<Comment>,
    /// The changes of the layout that wait for a decision, oldest first.
    pub proposals: Vec<LayoutProposal>,
    /// What a co-author changed otherwise than we did outside the text, until somebody chooses.
    pub differences: Vec<Difference>,
    /// What was written in the file and could not be used, such as a page 0 points wide, with what
    /// is used instead: for the person to see. Empty for a document that was not just read.
    pub put_right: Vec<Diagnostic>,
    /// The last id given to a block or a comment.
    next_id: u64,
}

impl PartialEq for Document {
    /// Compares what the documents hold, not what was said of the file they were read from.
    ///
    /// `PartialEq` is written by hand here, where `#[derive(PartialEq)]` would compare
    /// every field, `next_id` included.
    fn eq(&self, other: &Document) -> bool {
        self.meta == other.meta
            && self.layout == other.layout
            && self.blocks == other.blocks
            && self.comments == other.comments
            && self.proposals == other.proposals
            && self.differences == other.differences
    }
}

impl Document {
    /// An empty document.
    pub fn new() -> Document {
        Document::default()
    }

    /// The blocks, in reading order.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The blocks, to change them where they are: their ids stay.
    pub(crate) fn blocks_mut(&mut self) -> &mut [Block] {
        &mut self.blocks
    }

    /// The block whose page is numbered 1, when the layout numbers the pages before it i, ii, iii: the first
    /// numbered section. `None` when it does not, or when there is no such section to tell them from.
    pub fn main_matter(&self) -> Option<BlockId> {
        let starts = |block: &&Block| block.kind.starts_main_matter();
        self.layout.numbering.roman_front_matter.then(|| self.blocks.iter().find(starts))?.map(|block| block.id)
    }

    /// A block by its id.
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.iter().find(|block| block.id == id)
    }

    /// A document of the same title block and layout that holds only these blocks, under the
    /// ids they have: a part of a document to typeset by itself.
    #[must_use]
    pub fn excerpt(&self, blocks: &[Block]) -> Document {
        Document {
            meta: self.meta.clone(),
            layout: self.layout.clone(),
            blocks: blocks.to_vec(),
            comments: Vec::new(),
            proposals: Vec::new(),
            differences: Vec::new(),
            put_right: Vec::new(),
            next_id: self.next_id,
        }
    }

    /// The document with what is printed as plain text (see [`crate::Theorem::is_plain`]) made of paragraphs: what
    /// an export writes, so that none has to know of these blocks.
    #[must_use]
    pub fn with_plain_paragraphs(&self) -> Cow<'_, Document> {
        let is_plain = |block: &Block| matches!(&block.kind, BlockKind::Theorem(theorem) if theorem.is_plain());
        if !self.blocks.iter().any(is_plain) {
            return Cow::Borrowed(self);
        }
        let mut document = self.clone();
        // Whether what continues the block before is in one that is no more.
        let mut inside = false;
        for block in &mut document.blocks {
            if is_plain(block) {
                let text = block.kind.text(&Part::Body).cloned().unwrap_or_default();
                block.kind = BlockKind::Paragraph(Paragraph { text });
                // One that stood in an item of a list goes on doing so, with all it held.
                inside = !block.attrs.continues;
            } else if block.attrs.continues {
                if inside {
                    block.attrs = std::mem::take(&mut block.attrs).out();
                }
            } else {
                inside = false;
            }
        }
        Cow::Owned(document)
    }

    /// A block by its id, lent for changing.
    pub(crate) fn block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|block| block.id == id)
    }

    /// What each block holds, lent for changing: the ids stay as they are.
    pub(crate) fn kinds_mut(&mut self) -> impl Iterator<Item = &mut BlockKind> {
        self.identified_kinds_mut().map(|(_, kind)| kind)
    }

    /// The same, each with its id.
    pub(crate) fn identified_kinds_mut(&mut self) -> impl Iterator<Item = (BlockId, &mut BlockKind)> {
        self.blocks.iter_mut().map(|block| (block.id, &mut block.kind))
    }

    /// The rank of a block in the document, from 0.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|block| block.id == id)
    }

    /// An id nothing has yet.
    pub(crate) fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Notes an id that is in use, so that [`Document::fresh_id`] never gives it: an id
    /// read from a file may be larger than any given so far.
    pub(crate) fn keep_above(&mut self, id: u64) {
        self.next_id = self.next_id.max(id);
    }

    /// Adds a new block at a rank (at the end when the rank is past it) and gives its id.
    ///
    /// This is how a document is built when it is read from a file or imported. An open
    /// document is changed with operations instead, so that every change can be undone.
    pub fn insert(&mut self, index: usize, attrs: BlockAttrs, kind: BlockKind) -> BlockId {
        let id = BlockId(self.fresh_id());
        self.put_block(index, Block { id, attrs, kind });
        id
    }

    /// Adds a new block at the end, with no attributes, and gives its id.
    pub fn push(&mut self, kind: BlockKind) -> BlockId {
        self.insert(self.blocks.len(), BlockAttrs::default(), kind)
    }

    /// Puts a block, with the id it has, at a rank. The id must not be in the document.
    pub(crate) fn put_block(&mut self, index: usize, block: Block) {
        self.keep_above(block.id.0);
        let index = index.min(self.blocks.len());
        self.blocks.insert(index, block);
    }

    /// Changes the attributes of each block. For a copy: it cannot be undone.
    pub(crate) fn each_attrs(&mut self, change: impl FnMut(&mut BlockAttrs)) {
        self.blocks.iter_mut().map(|block| &mut block.attrs).for_each(change);
    }

    /// Leaves out the blocks that are not to be kept. For a copy: it cannot be undone.
    pub(crate) fn keep_blocks(&mut self, keep: impl FnMut(&Block) -> bool) {
        self.blocks.retain(keep);
    }

    /// Takes a block out of the document and gives it, with the rank it had.
    pub(crate) fn take_block(&mut self, id: BlockId) -> Option<(usize, Block)> {
        let index = self.index_of(id)?;
        Some((index, self.blocks.remove(index)))
    }

    /// The ranks of a block and of the blocks that continue it: what moves or goes away
    /// together.
    ///
    /// `Range<usize>` is the type of `3..6`: a first rank and the rank after the last.
    pub fn group(&self, id: BlockId) -> Option<Range<usize>> {
        let index = self.index_of(id)?;
        let end = if self.blocks[index].kind.holds_blocks() { group_end(&self.blocks, index) } else { index + 1 };
        Some(index..end)
    }

    /// The text at a block and a part, when there is one.
    pub fn text(&self, block: BlockId, part: &Part) -> Option<&Text> {
        self.block(block)?.kind.text(part)
    }

    /// The labels of the document: those of its blocks and of the panels of its figures.
    /// This is what tells a cross-reference from a citation when a text is read (see
    /// [`decker_text::markdown::Names`]).
    pub fn labels(&self) -> BTreeSet<String> {
        let mut labels = BTreeSet::new();
        for block in &self.blocks {
            labels.extend(block.attrs.label.clone());
            if let BlockKind::Figure(figure) = &block.kind {
                labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.clone()));
            }
        }
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{Heading, Paragraph};
    use crate::figure::{Figure, Picture};

    #[test]
    fn blocks_keep_their_ids_when_others_are_added_before_them() {
        let mut document = Document::new();
        let second = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Two") }));
        let first = document.insert(0, BlockAttrs::default(), BlockKind::Heading(Heading::default()));
        assert_ne!(first, second);
        assert_eq!((document.index_of(first), document.index_of(second)), (Some(0), Some(1)));
        assert_eq!(document.text(second, &Part::Body), Some(&Text::plain("Two")));
        assert_eq!(document.text(second, &Part::Caption), None);
    }

    #[test]
    fn labels_are_those_of_blocks_and_of_panels() {
        let mut document = Document::new();
        let panel = Picture { label: Some("fig:tank-a".into()), ..Picture::default() };
        let figure = Figure { pictures: vec![panel, Picture::default()], ..Figure::default() };
        let attrs = BlockAttrs { label: Some("fig:tank".into()), ..BlockAttrs::default() };
        document.insert(0, attrs, BlockKind::Figure(figure));
        document.push(BlockKind::PageBreak);
        assert_eq!(document.labels().into_iter().collect::<Vec<_>>(), ["fig:tank", "fig:tank-a"]);
    }

    #[test]
    fn an_id_read_from_a_file_is_never_given_again() {
        let mut document = Document::new();
        let block = Block { id: BlockId(40), attrs: BlockAttrs::default(), kind: BlockKind::PageBreak };
        document.put_block(0, block);
        assert_eq!(document.push(BlockKind::PageBreak), BlockId(41));
    }
}
