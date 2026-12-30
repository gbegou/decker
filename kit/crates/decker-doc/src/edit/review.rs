//! Commands of review: accepting and rejecting tracked changes, comments.
//!
//! What is waiting for a decision is marked in the texts themselves (a [`decker_text::Revision`] on
//! an element, or on a block), and a decision rewrites the texts it is about: accepted words lose
//! their mark, rejected ones go. These commands are never tracked, or a review would leave marks
//! to review.

use decker_text::{Change as Tracked, InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{Block, BlockId, BlockKind, Part};
use crate::comment::{Comment, CommentId, Message};
use crate::difference::Difference;
use crate::document::Document;
use crate::operation::Operation;
use crate::table::Table;

use super::guard::Moved;
use super::typing::replace_text;
use super::{Change, EditError, Editor, Span};

/// What is decided of a tracked change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Decision {
    /// The change is made: what was inserted stays, what was deleted goes.
    Accept,
    /// The change is taken back: what was inserted goes, what was deleted stays.
    Reject,
}

/// Which changes a decision is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Scope {
    /// All those of the document, of its layout too.
    All,
    /// Those of a block: its texts, and the block itself when it was added or removed.
    Block(BlockId),
    /// Those of a stretch of text.
    Span(Span),
    /// A change proposed for the layout, by its id.
    Layout(u64),
    /// A change proposed for a line of the title block, by the id of its [`Difference`].
    Difference(u64),
}

impl Decision {
    /// A text with its tracked changes decided; those of its notes are not looked at.
    fn settle(self, text: Text) -> Text {
        match self {
            Decision::Accept => text.accepted(),
            Decision::Reject => text.rejected(),
        }
    }

    /// Whether a block that was added (or removed) as a whole stays in the document.
    fn keeps(self, change: Tracked) -> bool {
        matches!((self, change), (Decision::Accept, Tracked::Inserted) | (Decision::Reject, Tracked::Deleted))
    }
}

/// Changes a text and, first, the texts of the notes inside it.
///
/// `&dyn Fn(Text) -> Text` is a loan of "some function from a text to a text", whichever
/// it is: `dyn` lets this function call itself for the notes without knowing more.
fn deep(text: &Text, change: &dyn Fn(Text) -> Text) -> Text {
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        if let InlineKind::Note(note) = &mut inline.kind {
            note.content = deep(&note.content, change);
        }
    }
    change(Text::from_inlines(inlines))
}

/// The operations that change every text of a block that `change` changes.
fn in_texts(block: &Block, change: &dyn Fn(Text) -> Text, operations: &mut Vec<Operation>) {
    for part in block.kind.parts() {
        let Some(text) = block.kind.text(&part) else { continue };
        let new = deep(text, change);
        if new != *text {
            operations.push(Operation::ReplaceText { block: block.id, part, start: 0, end: text.len(), with: new });
        }
    }
}

impl Editor<'_> {
    /// Accepts or rejects tracked changes, and changes proposed for the layout.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the block, the stretch or the proposal named is not in the document;
    /// [`EditError::Stale`] if a proposal no longer applies.
    pub fn decide(&mut self, scope: &Scope, decision: Decision) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        match scope {
            Scope::Span(span) => {
                let old = self.text(span.block, &span.part)?.slice(span.start..span.end)?;
                let new = replace_text(span, deep(&old, &|text| decision.settle(text)));
                operations.push(self.without_emptied(span, new)?);
            }
            Scope::Block(id) => decide_block(self.find(*id)?.1, decision, &mut operations),
            Scope::All => {
                self.document.blocks().iter().for_each(|block| decide_block(block, decision, &mut operations));
                self.decide_layout(None, decision, &mut operations)?;
                self.decide_title(None, decision, &mut operations)?;
            }
            Scope::Difference(id) => {
                let known = self.document.differences.iter().any(|one| one.id == *id && one.proposed);
                known.then_some(()).ok_or(EditError::NoProposal(*id))?;
                self.decide_title(Some(*id), decision, &mut operations)?;
            }
            Scope::Layout(id) => {
                let known = self.document.proposals.iter().any(|one| one.id == *id);
                known.then_some(()).ok_or(EditError::NoProposal(*id))?;
                self.decide_layout(Some(*id), decision, &mut operations)?;
            }
        }
        let name = match decision {
            Decision::Accept => "Accept changes",
            Decision::Reject => "Reject changes",
        };
        self.commit_moved(name, operations, None, Moved { may_hide: true, ..Moved::default() })
    }

    /// The operation that decides a stretch of text, or the one that takes the row away with it: the last words of a
    /// row that somebody added and somebody else refuses.
    fn without_emptied(&self, span: &Span, decided: Operation) -> Result<Operation, EditError> {
        let block = self.find(span.block)?.1;
        let (BlockKind::Table(old), Part::Cell { row, column }) = (&block.kind, &span.part) else { return Ok(decided) };
        let Operation::ReplaceText { with, .. } = &decided else { return Ok(decided) };
        let mut table = old.clone();
        if let Some(cell) = table.cell_mut(*row, *column) {
            cell.replace(span.start..span.end, with.clone())?;
        }
        let is_emptied = without_emptied(old, &mut table);
        Ok(if is_emptied { Operation::SetKind { block: block.id, kind: BlockKind::Table(table) } } else { decided })
    }

    /// The operations that decide the changes proposed for the layout: one, or all.
    fn decide_layout(
        &self,
        id: Option<u64>,
        decision: Decision,
        operations: &mut Vec<Operation>,
    ) -> Result<(), EditError> {
        let (decided, left): (Vec<_>, Vec<_>) =
            self.document.proposals.iter().cloned().partition(|one| id.is_none_or(|id| one.id == id));
        if decided.is_empty() {
            return Ok(());
        }
        if decision == Decision::Accept {
            let mut layout = self.document.layout.clone();
            for proposal in decided {
                layout = proposal.over(&layout).map_err(|_| EditError::Stale)?;
            }
            operations.push(Operation::SetLayout { layout: Box::new(layout) });
        }
        operations.push(Operation::SetProposals { proposals: left });
        Ok(())
    }

    /// The operations that decide what is proposed for the title block: one line, or all.
    fn decide_title(
        &self,
        id: Option<u64>,
        decision: Decision,
        operations: &mut Vec<Operation>,
    ) -> Result<(), EditError> {
        // What two people changed differently is a choice between two, not a change to accept.
        let is_decided = |one: &Difference| one.proposed && id.is_none_or(|id| one.id == id);
        let (decided, left): (Vec<_>, Vec<_>) = self.document.differences.iter().cloned().partition(is_decided);
        if decided.is_empty() {
            return Ok(());
        }
        if decision == Decision::Accept {
            let mut with = Document::new();
            with.meta = self.document.meta.clone();
            for one in &decided {
                with.meta = with.meta_with_theirs(one, &self.acronyms).ok_or(EditError::Stale)?;
            }
            operations.push(Operation::SetMetadata { meta: Box::new(with.meta) });
        }
        operations.push(Operation::SetDifferences { differences: left });
        Ok(())
    }

    /// Adds a comment on a stretch of text, and gives its id.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the document.
    pub fn add_comment(&mut self, span: &Span, words: &str) -> Result<(CommentId, Change), EditError> {
        let passage = self.text(span.block, &span.part)?.slice(span.start..span.end)?;
        let id = self.document.new_comment_id();
        let comment = Comment { id, note: self.note(words), replies: Vec::new(), resolved: false };
        let operations = vec![Operation::PutComment { comment }, replace_text(span, passage.with_comment(id.0))];
        Ok((id, self.commit("Add comment", operations, None)?))
    }

    /// Removes a comment, and its mark from the passage it was on.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if the document has no such comment.
    pub fn remove_comment(&mut self, id: CommentId) -> Result<Change, EditError> {
        self.comment(id)?;
        let mut operations = vec![Operation::RemoveComment { id }];
        for block in self.document.blocks() {
            in_texts(block, &|text| text.without_comment(id.0), &mut operations);
        }
        self.commit("Delete comment", operations, None)
    }

    /// Adds a reply to a comment.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if the document has no such comment.
    pub fn reply(&mut self, id: CommentId, words: &str) -> Result<Change, EditError> {
        let mut comment = self.comment(id)?.clone();
        comment.replies.push(self.note(words));
        self.commit("Reply", vec![Operation::PutComment { comment }], None)
    }

    /// Marks a comment as dealt with, or as open again.
    ///
    /// # Errors
    ///
    /// [`EditError::NoComment`] if the document has no such comment.
    pub fn set_resolved(&mut self, id: CommentId, resolved: bool) -> Result<Change, EditError> {
        let comment = Comment { resolved, ..self.comment(id)?.clone() };
        self.commit("Resolve comment", vec![Operation::PutComment { comment }], None)
    }

    /// A comment by its id.
    fn comment(&self, id: CommentId) -> Result<&Comment, EditError> {
        self.document.comments.iter().find(|comment| comment.id == id).ok_or(EditError::NoComment(id))
    }

    /// Words signed by who is editing.
    fn note(&self, words: &str) -> Message {
        Message {
            text: words.to_string(),
            author: self.stamp.author.clone(),
            date: self.stamp.date.clone(),
            ..Message::default()
        }
    }
}

/// The operations that decide the tracked changes of a block: of the block as a whole,
/// then of its texts if it stays.
fn decide_block(block: &Block, decision: Decision, operations: &mut Vec<Operation>) {
    if let Some(revision) = &block.attrs.revision {
        if !decision.keeps(revision.change) {
            operations.push(Operation::RemoveBlock { block: block.id });
            return;
        }
        let mut attrs = block.attrs.clone();
        attrs.revision = None;
        operations.push(Operation::SetAttrs { block: block.id, attrs });
    }
    if let BlockKind::Table(old) = &block.kind {
        let mut table = old.clone();
        table.rows.iter_mut().flatten().for_each(|cell| *cell = deep(cell, &|text| decision.settle(text)));
        if without_emptied(old, &mut table) {
            table.caption = deep(&table.caption, &|text| decision.settle(text));
            operations.push(Operation::SetKind { block: block.id, kind: BlockKind::Table(table) });
            return;
        }
    }
    in_texts(block, &|text| decision.settle(text), operations);
}

/// Takes out of a table the rows and the columns that a tracked change added or removed and that a decision emptied,
/// and says whether the table is changed. A row somebody added has no mark of its own: all its words are inserted, and
/// once they are refused nothing of it stays. So does a row removed, once that is accepted. A table keeps one row and
/// one column at least.
fn without_emptied(old: &Table, table: &mut Table) -> bool {
    let (height, width) = (table.rows.len(), table.columns.len());
    // Whether some cells, given by their row and their column, had words and have none left.
    let is_emptied = |cells: &[(usize, usize)]| {
        let has_words = |table: &Table, (row, column): (usize, usize)| !table.rows[row][column].is_empty();
        cells.iter().any(|cell| has_words(old, *cell)) && !cells.iter().any(|cell| has_words(table, *cell))
    };
    let row_of = |row: usize| (0..width).map(|column| (row, column)).collect::<Vec<_>>();
    let column_of = |column: usize| (0..height).map(|row| (row, column)).collect::<Vec<_>>();
    let rows: Vec<usize> = old.revised_rows.iter().copied().filter(|row| is_emptied(&row_of(*row))).collect();
    let columns: Vec<usize> =
        old.revised_columns.iter().copied().filter(|column| is_emptied(&column_of(*column))).collect();
    // One with no change left to decide is a row like the others from now on.
    let waits = |cells: &[(usize, usize)]| cells.iter().any(|(row, column)| table.rows[*row][*column].has_revisions());
    let still_rows =
        old.revised_rows.iter().copied().filter(|row| rows.contains(row) || waits(&row_of(*row))).collect();
    let still_columns =
        old.revised_columns.iter().copied().filter(|one| columns.contains(one) || waits(&column_of(*one))).collect();
    (table.revised_rows, table.revised_columns) = (still_rows, still_columns);
    let is_changed = old.revised_rows != table.revised_rows || old.revised_columns != table.revised_columns;
    if rows.len() == height || columns.len() == width {
        return is_changed;
    }
    // From the last: taking one out changes the ranks of those after it.
    rows.iter().rev().for_each(|row| {
        table.remove_row(*row);
    });
    columns.iter().rev().for_each(|column| {
        table.remove_column(*column);
    });
    is_changed || !rows.is_empty() || !columns.is_empty()
}
