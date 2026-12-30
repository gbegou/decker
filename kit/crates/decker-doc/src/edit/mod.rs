//! Editing commands: what a person does to a document, as transactions.
//!
//! An [`Operation`] is a small, exact change; a command is what a key or a menu asks for:
//! "type this here", "split the paragraph", "add a row". A command looks at the document,
//! works out the operations, applies them together and gives back a [`Change`]: the
//! transaction that undoes it, and where the caret goes.
//!
//! The commands are methods of [`Editor`], grouped in files by what they act on:
//!
//! | File | Commands |
//! |---|---|
//! | `typing.rs` | typing, deleting, replacing a selection, character styles |
//! | `structure.rs` | splitting and joining blocks, changing their kind, lists, adding, removing and moving blocks |
//! | `tables.rs` | rows, columns, merged cells |
//! | `review.rs` | accepting and rejecting tracked changes, comments |
//! | `properties.rs` | what a block holds and its attributes, as an inspector changes them |
//! | `whole.rs` | the title block, the layout |
//! | `citations.rs` | the key of an entry changed: every citation of it follows |
//! | `labels.rs` | the label of a block or of a panel: every cross-reference to it follows |
//! | `notations.rs` | the name of a notation changed: every formula that uses it follows |
//!
//! [`Command`] is the same list as data, for a window to send: `command.rs`.
//!
//! # Tracked changes
//!
//! When the document tracks changes ([`crate::Metadata::track_changes`]), text typed is
//! marked as inserted and text deleted stays, marked as deleted; a block added or removed
//! is marked as a whole. A formula, a code or a picture changed for another is one block struck and
//! one inserted. Changes of structure (a paragraph split in two, a row added to a
//! table) and of formatting are made directly and are not tracked.
//!
//! ```
//! use decker_doc::edit::{Editor, Stamp};
//! use decker_doc::{BlockKind, Document, Paragraph, Part, Position};
//! use decker_text::Text;
//!
//! let mut document = Document::new();
//! let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water") }));
//!
//! let mut editor = Editor::new(&mut document, Stamp::default());
//! let change = editor.insert(&Position::body(block, 4), Text::plain(" cold"))?;
//! assert_eq!(change.caret, Some(Position::body(block, 9)));
//! assert_eq!(document.text(block, &Part::Body).unwrap().to_plain(), "Deep cold water");
//!
//! // Undoing is applying the transaction the command gave back.
//! document.apply_all(change.undo)?;
//! assert_eq!(document.text(block, &Part::Body).unwrap().to_plain(), "Deep water");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod awaited;
mod chapters;
mod citations;
mod command;
mod draft;
mod find;
mod guard;
mod labels;
mod notations;
mod pictures;
mod properties;
mod review;
mod rewrite;
mod structure;
mod tables;
mod typing;
mod whole;

use std::collections::BTreeSet;

use decker_text::{Change as Tracked, Revision, Text, TextError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use self::guard::Moved;
use crate::block::{Block, BlockId, Part};
use crate::comment::CommentId;
use crate::document::{Document, Position};
use crate::operation::{Operation, OperationError, Transaction};

pub use chapters::ChapterFileError;
pub use command::Command;
pub use draft::Draft;
pub use find::{in_place_of, Query};
pub use labels::LabelError;
pub use pictures::plain_caption;
pub use review::{Decision, Scope};
pub use structure::{Direction, Shape};

/// Who is editing and when: what a tracked change or a comment is signed with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stamp {
    /// The name of the person.
    pub author: String,
    /// The date and time, as ISO 8601 in UTC (`2026-12-07T14:30:00Z`).
    pub date: String,
}

impl Stamp {
    /// The tracked change this person makes now.
    fn revision(&self, change: Tracked) -> Revision {
        Revision { change, author: self.author.clone(), date: self.date.clone() }
    }
}

/// A stretch of one text: a selection that stays inside a paragraph, a cell, a caption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Span {
    /// The block the text belongs to.
    pub block: BlockId,
    /// Which text of the block.
    pub part: Part,
    /// The offset where the stretch starts.
    pub start: usize,
    /// The offset where it ends, not before `start`.
    pub end: usize,
}

impl Span {
    /// A stretch of the body of a block.
    pub fn body(block: BlockId, start: usize, end: usize) -> Span {
        Span { block, part: Part::Body, start, end }
    }

    /// The empty stretch at a position: a caret.
    pub fn at(position: &Position) -> Span {
        Span { block: position.block, part: position.part.clone(), start: position.offset, end: position.offset }
    }

    /// A position in the same text.
    fn position(&self, offset: usize) -> Position {
        Position { block: self.block, part: self.part.clone(), offset }
    }
}

/// What a command did.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The transaction that undoes the command. Applying it gives, in turn, the
    /// transaction that does the command again.
    pub undo: Transaction,
    /// Where the caret goes after the command; `None` when the command does not say (the
    /// selection then stays where it was).
    pub caret: Option<Position>,
}

/// Why a command could not be done. Nothing is changed then.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditError {
    /// An operation could not be applied.
    #[error(transparent)]
    Operation(#[from] OperationError),
    /// A range is not inside its text.
    #[error(transparent)]
    Text(#[from] TextError),
    /// A tag cannot have this name, or keeps the one it has.
    #[error("A tag needs a name of its own, and solution keeps its name.")]
    NoTag,
    /// The document has no such block.
    #[error("the document has no block {0:?}")]
    NoBlock(BlockId),
    /// The block has no such text.
    #[error("the block {block:?} has no text {part:?}")]
    NoText {
        /// The block that was named.
        block: BlockId,
        /// The text asked for.
        part: Part,
    },
    /// The command works on the body of a block, and was asked for another text (a
    /// caption, a cell).
    #[error("this is done in the text of a paragraph, not in {0:?}")]
    NotBody(Part),
    /// There is nothing to join the block with.
    #[error("the block {0:?} has nothing to be joined with")]
    NothingToJoin(BlockId),
    /// The block cannot go further that way.
    #[error("the block {0:?} cannot be moved further")]
    CannotMove(BlockId),
    /// The block is not a list item.
    #[error("the block {0:?} is not a list item")]
    NotAnItem(BlockId),
    /// The block is not a table.
    #[error("the block {0:?} is not a table")]
    NotATable(BlockId),
    /// The row, the column or the cells named are not in the table.
    #[error("the table {0:?} has no such row, column or cells")]
    OutOfTable(BlockId),
    /// Words would go from a block to one that is not in the same editions, where others read them.
    #[error("These two paragraphs are not in the same editions.")]
    OtherEditions,
    /// A selection across blocks must start before it ends.
    #[error("the selection ends before it starts")]
    Backwards,
    /// The document has no such comment.
    #[error("the document has no comment {0:?}")]
    NoComment(CommentId),
    /// The document has no such proposal.
    #[error("the document has no proposal {0}")]
    NoProposal(u64),
    /// A change proposed for the layout cannot be made any more.
    #[error(
        "What this proposal changes has changed since. Reject the proposal, or undo the other change \
         first."
    )]
    Stale,
    /// A page could not be made with the layout asked for.
    #[error("{0}")]
    Layout(String),
    /// The label asked for cannot be given, or the one there cannot be removed.
    #[error(transparent)]
    Label(#[from] LabelError),
    /// A chapter cannot be kept in the file asked for.
    #[error(transparent)]
    ChapterFile(#[from] ChapterFileError),
    /// A chapter is open alone, and what the command changes is of the whole document.
    #[error("Could not change {0} here: only this chapter is open. Change it in the main document.")]
    InMain(&'static str),
    /// A file beside the document (a bibliography) could not be written while an undo or
    /// a redo put it back as it was.
    #[error("{0}")]
    File(String),
}

/// Edits a document: holds it for the time of a few commands, with who is editing.
///
/// `&'a mut Document` is an exclusive loan: while the editor lives, nothing else can read
/// or change the document. Make one, call its commands, and let it go.
pub struct Editor<'a> {
    /// The document being edited.
    document: &'a mut Document,
    /// Who is editing, and when.
    stamp: Stamp,
    /// The files that are in the folder and are no chapter of the document: see
    /// [`Editor::beside`].
    beside: BTreeSet<String>,
    /// The names of the acronyms, which tell an acronym from a citation in a line that is read: see
    /// [`Editor::knowing`].
    acronyms: BTreeSet<String>,
}

impl<'a> Editor<'a> {
    /// An editor of a document, for a person at a time.
    pub fn new(document: &'a mut Document, stamp: Stamp) -> Editor<'a> {
        Editor { document, stamp, beside: BTreeSet::new(), acronyms: BTreeSet::new() }
    }

    /// The same editor, told which files are in the folder and are no chapter of the document.
    /// The commands that name the file of a chapter then keep away from them: the document
    /// does not know the disk, and saving over a file nobody read would lose what is in it.
    #[must_use]
    pub fn beside<'n>(mut self, files: impl IntoIterator<Item = &'n str>) -> Editor<'a> {
        self.beside = files.into_iter().map(crate::same_file_key).collect();
        self
    }

    /// The same editor, told the names of the acronyms of the document.
    #[must_use]
    pub fn knowing(mut self, acronyms: BTreeSet<String>) -> Editor<'a> {
        self.acronyms = acronyms;
        self
    }

    /// Whether changes are tracked.
    fn tracking(&self) -> bool {
        self.document.meta.track_changes
    }

    /// A block and its rank.
    fn find(&self, id: BlockId) -> Result<(usize, &Block), EditError> {
        let index = self.document.index_of(id).ok_or(EditError::NoBlock(id))?;
        Ok((index, &self.document.blocks()[index]))
    }

    /// A text of a block.
    fn text(&self, block: BlockId, part: &Part) -> Result<&Text, EditError> {
        let (_, found) = self.find(block)?;
        found.kind.text(part).ok_or_else(|| EditError::NoText { block, part: part.clone() })
    }

    /// Applies the operations of a command together and gives what the command did.
    fn commit(&mut self, name: &str, operations: Vec<Operation>, caret: Option<Position>) -> Result<Change, EditError> {
        self.commit_moved(name, operations, caret, Moved::default())
    }

    /// The same for a command that joins two blocks, or that decides a change. Every command ends here, so here is where
    /// one that would give words other readers is refused (`guard.rs`).
    fn commit_moved(
        &mut self,
        name: &str,
        operations: Vec<Operation>,
        caret: Option<Position>,
        moved: Moved,
    ) -> Result<Change, EditError> {
        let labels = awaited::labels_given(&operations);
        let before = self.readers_before(&operations, moved);
        let mut undo = self.document.apply_all(Transaction { name: name.to_string(), operations })?;
        if let Err(refused) = self.same_readers(&before, moved) {
            self.document.apply_all(undo)?;
            return Err(refused);
        }
        let settled = awaited::references_to(self.document, &labels);
        if !settled.is_empty() {
            let mut first = self.document.apply_all(Transaction { name: name.to_string(), operations: settled })?;
            // What was done last is undone first.
            first.operations.append(&mut undo.operations);
            undo = first;
        }
        Ok(Change { undo, caret })
    }

    /// The operation that takes a block away: for good, or, when changes are tracked, by
    /// marking it as deleted. A block someone added and that is still pending goes for
    /// good; one already marked as deleted needs nothing (`None`).
    fn removal(&self, block: &Block) -> Option<Operation> {
        let pending = block.attrs.revision.as_ref().map(|revision| revision.change);
        match (self.tracking(), pending) {
            (false, _) | (true, Some(Tracked::Inserted)) => Some(Operation::RemoveBlock { block: block.id }),
            (true, Some(Tracked::Deleted)) => None,
            (true, None) => {
                let mut attrs = block.attrs.clone();
                attrs.revision = Some(self.stamp.revision(Tracked::Deleted));
                Some(Operation::SetAttrs { block: block.id, attrs })
            }
        }
    }
}
