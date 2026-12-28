//! Operations: every change to a document, as data, with its inverse.
//!
//! There are few operations, on purpose. Each does one simple thing and knows how to undo
//! it; everything a person does in the editor (typing, splitting a paragraph, merging
//! cells, making words bold) is a short list of these, built by the commands of the
//! `edit` module. Undo, tracked changes, the comparison of two versions and the merging of
//! someone else's revision are written once, for these few cases.

use decker_layout::Layout;
use decker_text::{Text, TextError};

use crate::block::{Block, BlockAttrs, BlockId, BlockKind, Part};
use crate::comment::{Comment, CommentId};
use crate::difference::Difference;
use crate::document::Document;
use crate::layout_proposal::LayoutProposal;
use crate::meta::Metadata;

/// One change to a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    /// Puts `with` in place of the range `start..end` of a text. All editing of text is
    /// this (see [`decker_text::Text::replace`]).
    ReplaceText {
        /// The block the text belongs to.
        block: BlockId,
        /// Which text of the block.
        part: Part,
        /// The offset where the range starts.
        start: usize,
        /// The offset where it ends.
        end: usize,
        /// What takes its place.
        with: Text,
    },
    /// Adds a block at a rank. The block comes with its id, which nothing in the document
    /// may have: use [`Document::new_block`] to make one.
    InsertBlock {
        /// The rank the block takes, from 0; the blocks from there on move down by one.
        index: usize,
        /// The block to add, whole.
        block: Block,
    },
    /// Takes a block out.
    RemoveBlock {
        /// The block to take out.
        block: BlockId,
    },
    /// Moves a block to another rank.
    MoveBlock {
        /// The block that moves.
        block: BlockId,
        /// The rank it has after the move.
        to: usize,
    },
    /// Gives a block a new content: another kind, or the same with other values (the
    /// level of a heading, the source of an equation, the columns of a table). The texts
    /// inside are better changed with [`Operation::ReplaceText`], which is finer.
    SetKind {
        /// The block that changes; it keeps its id, its rank and its attributes.
        block: BlockId,
        /// Its new content.
        kind: BlockKind,
    },
    /// Gives a block new attributes: its label, its placement, its tracked change.
    SetAttrs {
        /// The block that changes; what it holds stays.
        block: BlockId,
        /// Its new attributes.
        attrs: BlockAttrs,
    },
    /// Replaces the title block.
    SetMetadata {
        /// The new title block. It is in a `Box` (behind a pointer) because it is large,
        /// and an enum is as big as its biggest variant.
        meta: Box<Metadata>,
    },
    /// Replaces the layout: every change of an option of the page is this.
    SetLayout {
        /// The new layout, in a `Box` for the same reason.
        layout: Box<Layout>,
    },
    /// Replaces the changes proposed for the layout.
    SetProposals {
        /// The new list.
        proposals: Vec<LayoutProposal>,
    },
    /// Replaces what a co-author changed otherwise than we did, and waits for a choice.
    SetDifferences {
        /// The new list.
        differences: Vec<Difference>,
    },
    /// Adds a comment, or replaces the one with the same id (a reply added, resolved).
    PutComment {
        /// The comment as it is to be, whole; its id says which one it replaces.
        comment: Comment,
    },
    /// Removes a comment. Its passage in the text is a separate matter, taken off with
    /// [`Operation::ReplaceText`].
    RemoveComment {
        /// The comment.
        id: CommentId,
    },
}

/// Why an operation cannot be applied. The document is then unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    /// No block has this id.
    #[error("the document has no block {0:?}")]
    NoBlock(BlockId),
    /// The block has no such text.
    #[error("block {block:?} has no text {part:?}")]
    NoPart {
        /// The block that was named.
        block: BlockId,
        /// The part asked for.
        part: Part,
    },
    /// The range is not inside the text.
    ///
    /// `#[from]` lets `?` turn a [`TextError`] into this error by itself.
    #[error(transparent)]
    Text(#[from] TextError),
    /// A block to insert has the id of a block of the document.
    #[error("the document already has a block {0:?}")]
    BlockExists(BlockId),
    /// A rank is past the end of the document.
    #[error("the rank {index} is past the end of a document of {length} blocks")]
    NoRank {
        /// The rank asked for.
        index: usize,
        /// The number of blocks.
        length: usize,
    },
    /// No comment has this id.
    #[error("the document has no comment {0:?}")]
    NoComment(CommentId),
}

impl Document {
    /// Applies an operation and gives its inverse: the operation that, applied next,
    /// brings the document back exactly as it was.
    ///
    /// ```
    /// use decker_doc::{BlockKind, Document, Operation, Paragraph, Part};
    /// use decker_text::Text;
    ///
    /// let mut document = Document::new();
    /// let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water") }));
    /// let before = document.clone();
    ///
    /// let typing = Operation::ReplaceText { block, part: Part::Body, start: 4, end: 4, with: Text::plain(" cold") };
    /// let undo = document.apply(typing)?;
    /// assert_eq!(document.text(block, &Part::Body).unwrap().to_plain(), "Deep cold water");
    ///
    /// document.apply(undo)?;
    /// assert_eq!(document, before);
    /// # Ok::<(), decker_doc::OperationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// An [`OperationError`] when the operation names something the document does not
    /// have; nothing is changed then.
    pub fn apply(&mut self, operation: Operation) -> Result<Operation, OperationError> {
        match operation {
            Operation::ReplaceText { block, part, start, end, with } => {
                let length = with.len();
                let found = self.block_mut(block).ok_or(OperationError::NoBlock(block))?;
                let text = found.kind.text_mut(&part).ok_or(OperationError::NoPart { block, part: part.clone() })?;
                let removed = text.replace(start..end, with)?;
                Ok(Operation::ReplaceText { block, part, start, end: start + length, with: removed })
            }
            Operation::InsertBlock { index, block } => self.insert_block(index, block),
            Operation::RemoveBlock { block } => {
                let (index, block) = self.take_block(block).ok_or(OperationError::NoBlock(block))?;
                Ok(Operation::InsertBlock { index, block })
            }
            Operation::MoveBlock { block, to } => self.move_block(block, to),
            Operation::SetKind { block, kind } => {
                let found = self.block_mut(block).ok_or(OperationError::NoBlock(block))?;
                // `replace` puts the new value in and hands back the old one.
                let old = std::mem::replace(&mut found.kind, kind);
                Ok(Operation::SetKind { block, kind: old })
            }
            Operation::SetAttrs { block, attrs } => {
                let found = self.block_mut(block).ok_or(OperationError::NoBlock(block))?;
                let old = std::mem::replace(&mut found.attrs, attrs);
                Ok(Operation::SetAttrs { block, attrs: old })
            }
            Operation::SetMetadata { meta } => {
                let old = std::mem::replace(&mut self.meta, *meta);
                Ok(Operation::SetMetadata { meta: Box::new(old) })
            }
            Operation::SetLayout { layout } => {
                let old = std::mem::replace(&mut self.layout, *layout);
                Ok(Operation::SetLayout { layout: Box::new(old) })
            }
            Operation::SetProposals { proposals } => {
                Ok(Operation::SetProposals { proposals: std::mem::replace(&mut self.proposals, proposals) })
            }
            Operation::SetDifferences { differences } => {
                Ok(Operation::SetDifferences { differences: std::mem::replace(&mut self.differences, differences) })
            }
            Operation::PutComment { comment } => Ok(self.put_comment(comment)),
            Operation::RemoveComment { id } => {
                let at = self.comments.iter().position(|comment| comment.id == id);
                let at = at.ok_or(OperationError::NoComment(id))?;
                Ok(Operation::PutComment { comment: self.comments.remove(at) })
            }
        }
    }

    /// Adds a block that comes with its id.
    fn insert_block(&mut self, index: usize, block: Block) -> Result<Operation, OperationError> {
        if self.block(block.id).is_some() {
            return Err(OperationError::BlockExists(block.id));
        }
        if index > self.blocks().len() {
            return Err(OperationError::NoRank { index, length: self.blocks().len() });
        }
        let id = block.id;
        self.put_block(index, block);
        Ok(Operation::RemoveBlock { block: id })
    }

    /// Moves a block to a rank.
    fn move_block(&mut self, id: BlockId, to: usize) -> Result<Operation, OperationError> {
        let length = self.blocks().len();
        if self.block(id).is_some() && to >= length {
            return Err(OperationError::NoRank { index: to, length });
        }
        let (from, block) = self.take_block(id).ok_or(OperationError::NoBlock(id))?;
        self.put_block(to, block);
        Ok(Operation::MoveBlock { block: id, to: from })
    }

    /// Adds a comment or replaces the one with its id. The comments are kept in the order
    /// of their ids, so that undoing a removal puts a comment back where it was.
    fn put_comment(&mut self, comment: Comment) -> Operation {
        let id = comment.id;
        self.keep_above(id.0);
        // `binary_search_by_key` finds the comment in a sorted list, or where it belongs.
        match self.comments.binary_search_by_key(&id, |own| own.id) {
            Ok(at) => Operation::PutComment { comment: std::mem::replace(&mut self.comments[at], comment) },
            Err(at) => {
                self.comments.insert(at, comment);
                Operation::RemoveComment { id }
            }
        }
    }

    /// Makes a block with an id nothing in the document has, ready for
    /// [`Operation::InsertBlock`].
    pub fn new_block(&mut self, attrs: BlockAttrs, kind: BlockKind) -> Block {
        Block { id: BlockId(self.fresh_id()), attrs, kind }
    }

    /// An id for a new comment.
    pub fn new_comment_id(&mut self) -> CommentId {
        CommentId(self.fresh_id())
    }
}

/// What a person does in one go: a few operations with a name, undone together.
#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    /// What the action is called in the Edit menu: "Typing", "Merge cells".
    pub name: String,
    /// The operations, in the order they are applied.
    pub operations: Vec<Operation>,
}

impl Document {
    /// Applies the operations of a transaction, all or none, and gives the transaction
    /// that undoes it.
    ///
    /// # Errors
    ///
    /// The error of the first operation that cannot be applied. Those applied before it
    /// are undone: the document is unchanged.
    pub fn apply_all(&mut self, transaction: Transaction) -> Result<Transaction, OperationError> {
        let mut inverses = Vec::with_capacity(transaction.operations.len());
        for operation in transaction.operations {
            match self.apply(operation) {
                Ok(inverse) => inverses.push(inverse),
                Err(error) => {
                    self.undo(inverses);
                    return Err(error);
                }
            }
        }
        // To undo, the inverses are applied last first.
        inverses.reverse();
        Ok(Transaction { name: transaction.name, operations: inverses })
    }

    /// Applies inverses, the last one first, to take back operations just applied.
    fn undo(&mut self, inverses: Vec<Operation>) {
        for inverse in inverses.into_iter().rev() {
            // An inverse names exactly what its operation left behind, so it applies. If
            // it ever did not, stopping here loses less than going on.
            if self.apply(inverse).is_err() {
                debug_assert!(false, "the inverse of an applied operation did not apply");
                return;
            }
        }
    }
}
