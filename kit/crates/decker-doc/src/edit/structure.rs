//! Commands on blocks: splitting and joining them, changing what they are, lists, adding,
//! removing and moving them.
//!
//! These are the keys Enter ([`Editor::split`]), Backspace at the start of a block
//! ([`Editor::join_backward`]), Delete at its end ([`Editor::join_forward`]) and Tab in a list
//! ([`Editor::indent`]), the menu of kinds ([`Editor::reshape`], to a [`Shape`]), and deleting a
//! selection of several blocks ([`Editor::delete_between`]).
//!
//! Each command has the same three steps: look at the block and refuse what makes no sense (an
//! [`EditError`]), write the few [`Operation`]s that do it, and give them to `Editor::commit`,
//! with the name the **Edit** menu shows after "Undo" and the place of the caret. What a key does
//! in a case of its own (Enter in an empty item leaves the list) is decided here, not in the
//! page: a script that sends the same command gets the same result.

use decker_text::{Change as Tracked, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{BlockAttrs, BlockId, BlockKind, Heading, ListItem, Paragraph, Part, Quote, Styled, Theorem};
use crate::document::Position;
use crate::nesting::{depth_next_to, group_end};
use crate::operation::Operation;

use super::{Change, EditError, Editor, Span};

/// The deepest a list item can be nested.
const DEEPEST_ITEM: u8 = 8;

/// What a block with a text can be turned into, keeping its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Shape {
    /// A paragraph.
    Paragraph,
    /// A heading of a level, 1 for a section.
    Heading(u8),
    /// A list item.
    Item {
        /// Numbered rather than bulleted.
        ordered: bool,
    },
    /// A quotation.
    Quote,
    /// A theorem of a kind: `theorem`, `proof`…
    Theorem(String),
    /// A paragraph in a named style.
    Styled(String),
}

impl Shape {
    /// The shape a block has, or `None` for a block that is not a text of one of these
    /// kinds (an equation, a figure, a table). The reverse of [`Editor::reshape`]: a
    /// window shows it as the "paragraph style" of the block the caret is in.
    ///
    /// ```
    /// use decker_doc::edit::Shape;
    /// use decker_doc::{BlockKind, Heading};
    ///
    /// let heading = BlockKind::Heading(Heading { level: 2, ..Heading::default() });
    /// assert_eq!(Shape::of(&heading), Some(Shape::Heading(2)));
    /// ```
    pub fn of(kind: &BlockKind) -> Option<Shape> {
        Some(match kind {
            BlockKind::Paragraph(_) => Shape::Paragraph,
            BlockKind::Heading(heading) => Shape::Heading(heading.level),
            BlockKind::ListItem(item) => Shape::Item { ordered: item.ordered },
            BlockKind::Quote(_) => Shape::Quote,
            BlockKind::Theorem(theorem) => Shape::Theorem(theorem.kind.clone()),
            BlockKind::Styled(styled) => Shape::Styled(styled.style.clone()),
            _ => return None,
        })
    }
}

/// Which way a block moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Direction {
    /// Towards the start of the document.
    Up,
    /// Towards its end.
    Down,
}

impl Editor<'_> {
    /// Splits a block in two at a position of its text: the Enter key.
    ///
    /// What follows the position goes to a new block of the kind that suits: a paragraph
    /// gives a paragraph, a list item an item, the end of a heading a paragraph, and
    /// inside a theorem or a quotation the new paragraph stays inside. Enter in an empty
    /// list item leaves the list instead, and in an empty paragraph that ends a theorem, the theorem. The caret goes to the start of the new block.
    ///
    /// # Errors
    ///
    /// [`EditError::NotBody`] in a caption or a cell, which do not split.
    pub fn split(&mut self, at: &Position) -> Result<Change, EditError> {
        if at.part != Part::Body {
            return Err(EditError::NotBody(at.part.clone()));
        }
        let (index, block) = self.find(at.block)?;
        let text = self.text(at.block, &Part::Body)?;
        match &block.kind {
            BlockKind::ListItem(item) if text.is_empty() => return self.leave_list(at.block, &item.clone()),
            // Enter before a heading makes room above it and leaves the heading whole.
            BlockKind::Heading(_) if at.offset == 0 && !text.is_empty() => {
                let above = self.document.new_block(BlockAttrs::default(), BlockKind::Paragraph(Paragraph::default()));
                return self.commit("New paragraph", vec![Operation::InsertBlock { index, block: above }], None);
            }
            // Enter in the empty paragraph that ends a theorem or a solution leaves it, as Enter leaves a list.
            BlockKind::Paragraph(_) if text.is_empty() && self.ends_what_holds_it(index) => {
                let attrs = block.attrs.clone().out();
                let caret = Position::body(at.block, 0);
                return self.commit("Leave block", vec![Operation::SetAttrs { block: at.block, attrs }], Some(caret));
            }
            _ => {}
        }
        let tail = text.slice(at.offset..text.len())?;
        let cut = Operation::ReplaceText {
            block: at.block,
            part: Part::Body,
            start: at.offset,
            end: text.len(),
            with: Text::new(),
        };
        // What is inside a theorem or a quotation stays inside.
        let depth = depth_next_to(block);
        let kind = kind_after(&block.kind, tail);
        let attrs = BlockAttrs { only: self.document.only_beside(index + 1, depth), ..BlockAttrs::default() };
        let new = self.document.new_block(attrs.at_depth(depth), kind);
        let caret = Position::body(new.id, 0);
        self.commit("New paragraph", vec![cut, Operation::InsertBlock { index: index + 1, block: new }], Some(caret))
    }

    /// Joins a block to the one before it: the Backspace key at the start of a block.
    ///
    /// A list item or a heading first becomes a paragraph (a nested item first moves out
    /// one level); a paragraph is joined to the text of the block before. The caret goes
    /// where the two texts meet.
    ///
    /// # Errors
    ///
    /// [`EditError::NothingToJoin`] when the block is the first, or when the block before
    /// has no text of its own (a figure, a formula) and this one is not empty;
    /// [`EditError::OtherEditions`] when the two are not in the same editions.
    pub fn join_backward(&mut self, block: BlockId) -> Result<Change, EditError> {
        let (index, found) = self.find(block)?;
        match &found.kind {
            BlockKind::ListItem(item) => return self.leave_list(block, &item.clone()),
            BlockKind::Heading(heading) => {
                let kind = BlockKind::Paragraph(Paragraph { text: heading.text.clone() });
                return self.set_kind("Change style", block, kind);
            }
            _ => {}
        }
        let before = index.checked_sub(1).ok_or(EditError::NothingToJoin(block))?;
        let before = self.document.blocks()[before].id;
        self.join(before, block)
    }

    /// Joins the block after a block to it: the Delete key at the end of a block.
    ///
    /// # Errors
    ///
    /// [`EditError::NothingToJoin`] when the block is the last, or when one of the two
    /// has no text of its own and the other is not empty; [`EditError::OtherEditions`] when the two are not in the
    /// same editions.
    pub fn join_forward(&mut self, block: BlockId) -> Result<Change, EditError> {
        let (index, _) = self.find(block)?;
        let after = self.document.blocks().get(index + 1).ok_or(EditError::NothingToJoin(block))?.id;
        self.join(block, after)
    }

    /// Moves the text of `second` to the end of `first` and removes `second`.
    fn join(&mut self, first: BlockId, second: BlockId) -> Result<Change, EditError> {
        let moved = self.text(second, &Part::Body).map_err(|_| EditError::NothingToJoin(second))?.clone();
        let remove = Operation::RemoveBlock { block: second };
        let (at_first, at_second) = (self.find(first)?.0, self.find(second)?.0);
        let gone = at_second..at_second + 1;
        match self.text(first, &Part::Body) {
            // An empty line before words of other editions goes, and they stay as they are.
            Ok(text) if text.is_empty() && !moved.is_empty() && !self.same_editions(at_first, at_second) => {
                self.keep_editions(&(at_first..at_first + 1), None)?;
                let remove = Operation::RemoveBlock { block: first };
                self.commit("Join paragraphs", vec![remove], Some(Position::body(second, 0)))
            }
            Ok(text) => {
                self.keep_editions(&gone, (!moved.is_empty()).then_some((at_second, at_first)))?;
                let end = text.len();
                let add = Operation::ReplaceText { block: first, part: Part::Body, start: end, end, with: moved };
                self.commit("Join paragraphs", vec![add, remove], Some(Position::body(first, end)))
            }
            // After a figure or a formula, an empty paragraph simply goes away.
            Err(_) if moved.is_empty() => {
                self.keep_editions(&gone, None)?;
                self.commit("Join paragraphs", vec![remove], None)
            }
            Err(_) => Err(EditError::NothingToJoin(second)),
        }
    }

    /// Whether a block is the last of those inside another.
    fn ends_what_holds_it(&self, index: usize) -> bool {
        let blocks = self.document.blocks();
        let depth = blocks[index].attrs.depth();
        depth > 0 && blocks.get(index + 1).is_none_or(|next| next.attrs.depth() < depth)
    }

    /// Takes an item out of its list: one level up when it is nested, to a paragraph
    /// otherwise.
    fn leave_list(&mut self, block: BlockId, item: &ListItem) -> Result<Change, EditError> {
        let kind = match item.level.checked_sub(1) {
            Some(level) => BlockKind::ListItem(ListItem { level, ..item.clone() }),
            None => BlockKind::Paragraph(Paragraph { text: item.text.clone() }),
        };
        self.set_kind("Leave list", block, kind)
    }

    /// Gives a block another kind, as a command of its own, the caret at its start.
    fn set_kind(&mut self, name: &str, block: BlockId, kind: BlockKind) -> Result<Change, EditError> {
        self.commit(name, vec![Operation::SetKind { block, kind }], Some(Position::body(block, 0)))
    }

    /// Turns a block with a text into another kind of block with the same text: a
    /// paragraph into a heading, a list item, a quotation…
    ///
    /// What the new kind shares with the old is kept: a heading that changes level stays
    /// numbered or not, an item that changes sign stays at its level.
    ///
    /// # Errors
    ///
    /// [`EditError::NoText`] for a block with no text of its own (a figure, a table).
    pub fn reshape(&mut self, block: BlockId, shape: &Shape) -> Result<Change, EditError> {
        let text = self.text(block, &Part::Body)?.clone();
        let (_, found) = self.find(block)?;
        let kind = match (shape, &found.kind) {
            (Shape::Paragraph, _) => BlockKind::Paragraph(Paragraph { text }),
            (Shape::Heading(level), BlockKind::Heading(old)) => {
                BlockKind::Heading(Heading { level: *level, text, ..old.clone() })
            }
            (Shape::Heading(level), _) => BlockKind::Heading(Heading { level: *level, text, ..Heading::default() }),
            (Shape::Item { ordered }, BlockKind::ListItem(old)) => {
                BlockKind::ListItem(ListItem { ordered: *ordered, start: None, text, ..old.clone() })
            }
            (Shape::Item { ordered }, _) => {
                BlockKind::ListItem(ListItem { ordered: *ordered, text, ..ListItem::default() })
            }
            (Shape::Quote, _) => BlockKind::Quote(Quote { text }),
            (Shape::Theorem(kind), BlockKind::Theorem(old)) => {
                BlockKind::Theorem(Theorem { kind: kind.clone(), undeclared: false, text, ..old.clone() })
            }
            (Shape::Theorem(kind), _) => BlockKind::Theorem(Theorem { kind: kind.clone(), text, ..Theorem::default() }),
            (Shape::Styled(style), _) => BlockKind::Styled(Styled { style: style.clone(), text }),
        };
        self.commit("Change style", vec![Operation::SetKind { block, kind }], None)
    }

    /// Nests a list item one level deeper, or brings it one level out: the Tab key in a
    /// list. Out of the outermost level, the item becomes a paragraph.
    ///
    /// # Errors
    ///
    /// [`EditError::NotAnItem`] for another kind of block; [`EditError::CannotMove`] for
    /// an item already as deep as items go.
    pub fn indent(&mut self, block: BlockId, deeper: bool) -> Result<Change, EditError> {
        let (_, found) = self.find(block)?;
        let BlockKind::ListItem(item) = &found.kind else { return Err(EditError::NotAnItem(block)) };
        let item = item.clone();
        if !deeper {
            return self.leave_list(block, &item);
        }
        if item.level >= DEEPEST_ITEM {
            return Err(EditError::CannotMove(block));
        }
        let kind = BlockKind::ListItem(ListItem { level: item.level + 1, ..item });
        self.commit("Indent", vec![Operation::SetKind { block, kind }], None)
    }

    /// Adds a new block after a block (first in the document when `after` is `None`):
    /// a figure, a table, a formula… `continues` puts it inside the theorem, quotation or
    /// list item that `after` is part of; `deeper`, when it is given, says how much further (see
    /// [`BlockAttrs::deeper`]). The caret goes to the first text of the new
    /// block, when it has one.
    ///
    /// Between two blocks of the same tags it has them too: what is added in a part for some readers is for them.
    ///
    /// When changes are tracked, the block is marked as inserted.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] if `after` is not in the document.
    pub fn insert_block(
        &mut self,
        after: Option<BlockId>,
        kind: BlockKind,
        continues: bool,
        deeper: Option<u8>,
    ) -> Result<Change, EditError> {
        let index = match after {
            Some(id) => self.find(id)?.0 + 1,
            None => 0,
        };
        // A chapter that is pasted is another chapter: the file stays that of the first.
        let kind = match kind {
            BlockKind::Heading(heading) => BlockKind::Heading(Heading { file: None, ..heading }),
            other => other,
        };
        let revision = self.tracking().then(|| self.stamp.revision(Tracked::Inserted));
        // Inside the block it comes after, when that one holds others; beside it when it is itself inside one.
        let beside = after.and_then(|id| self.document.block(id));
        let inferred = || beside.map_or(1, |block| block.attrs.depth() + u8::from(block.kind.holds_blocks())).max(1);
        let depth = deeper.map_or_else(inferred, |deeper| deeper.saturating_add(1));
        let depth = if continues { depth } else { 0 };
        let only = self.document.only_between(index, depth);
        let attrs = BlockAttrs { revision, only, ..BlockAttrs::default() }.at_depth(depth);
        let block = self.document.new_block(attrs, kind);
        let caret = block.kind.parts().into_iter().next().map(|part| Position { block: block.id, part, offset: 0 });
        self.commit("Insert", vec![Operation::InsertBlock { index, block }], caret)
    }

    /// Removes a block, with the blocks that continue it (a theorem goes with what is
    /// inside it).
    ///
    /// When changes are tracked, the blocks stay, marked as deleted.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] if the block is not in the document.
    pub fn remove_block(&mut self, block: BlockId) -> Result<Change, EditError> {
        let group = self.document.group(block).ok_or(EditError::NoBlock(block))?;
        let operations = self.document.blocks()[group].iter().filter_map(|block| self.removal(block)).collect();
        self.commit("Delete", operations, None)
    }

    /// Moves a block one place up or down, with the blocks that continue it; it steps
    /// over the block next to it and all that continues that one. A block inside a
    /// theorem, a quotation or a list item moves among the blocks inside.
    ///
    /// # Errors
    ///
    /// [`EditError::CannotMove`] when there is nowhere further to go.
    pub fn move_block(&mut self, block: BlockId, direction: Direction) -> Result<Change, EditError> {
        let (index, found) = self.find(block)?;
        let blocks = self.document.blocks();
        let stuck = || EditError::CannotMove(block);
        let depth = found.attrs.depth();
        let group = self.document.group(block).ok_or(EditError::NoBlock(block))?;
        // It steps over a block as deep as itself: what holds it is not left. Moving down is moving up the group
        // that follows.
        let (target, moving) = match direction {
            Direction::Up => {
                let above = (0..index).rev().find(|at| blocks[*at].attrs.depth() <= depth).ok_or_else(stuck)?;
                (above, group)
            }
            Direction::Down => (group.start, group.end..group_end(blocks, group.end)),
        };
        let beside = if direction == Direction::Up { target } else { moving.start };
        blocks.get(beside).filter(|other| other.attrs.depth() == depth).ok_or_else(stuck)?;
        let moves = blocks[moving]
            .iter()
            .enumerate()
            .map(|(rank, block)| Operation::MoveBlock { block: block.id, to: target + rank });
        let operations = moves.collect();
        self.commit("Move", operations, None)
    }

    /// Deletes a selection that starts in the text of one block and ends in the text of
    /// another: the end of the first, the blocks between, the start of the last, whose
    /// rest joins the first. The caret goes where the selection started.
    ///
    /// When changes are tracked, all of this stays, marked as deleted, and the blocks are
    /// not joined.
    ///
    /// # Errors
    ///
    /// [`EditError::NotBody`] if an end is in a caption or a cell;
    /// [`EditError::Backwards`] if `to` is before `from`; [`EditError::OtherEditions`] if words would go to a block
    /// that is not in the same editions.
    pub fn delete_between(&mut self, from: &Position, to: &Position) -> Result<Change, EditError> {
        if from.block == to.block && from.part == to.part {
            let span = Span { block: from.block, part: from.part.clone(), start: from.offset, end: to.offset };
            return self.delete(&span);
        }
        for end in [from, to] {
            if end.part != Part::Body {
                return Err(EditError::NotBody(end.part.clone()));
            }
        }
        let (first, last) = (self.find(from.block)?.0, self.find(to.block)?.0);
        if last <= first {
            return Err(EditError::Backwards);
        }
        let head = self.text(from.block, &Part::Body)?;
        let tail = self.text(to.block, &Part::Body)?;
        let (head_end, tail_end) = (head.len(), tail.len());
        if self.tracking() {
            self.keep_editions(&(first + 1..last), None)?;
        } else {
            self.keep_editions(&(first + 1..last + 1), (to.offset < tail_end).then_some((last, first)))?;
        }
        let between = &self.document.blocks()[first + 1..last];
        let author = (&self.stamp.author, &self.stamp.date);
        let mut operations = Vec::new();
        let in_head = |with| Operation::ReplaceText {
            block: from.block,
            part: Part::Body,
            start: from.offset,
            end: head_end,
            with,
        };
        if self.tracking() {
            operations.push(in_head(head.slice(from.offset..head_end)?.deleted_by(author.0, author.1)));
            operations.extend(between.iter().filter_map(|block| self.removal(block)));
            let with = tail.slice(0..to.offset)?.deleted_by(author.0, author.1);
            operations.push(Operation::ReplaceText {
                block: to.block,
                part: Part::Body,
                start: 0,
                end: to.offset,
                with,
            });
        } else {
            operations.push(in_head(tail.slice(to.offset..tail_end)?));
            operations.extend(between.iter().map(|block| Operation::RemoveBlock { block: block.id }));
            operations.push(Operation::RemoveBlock { block: to.block });
        }
        self.commit("Delete", operations, Some(from.clone()))
    }
}

/// The kind of the block that takes what follows the caret when a block is split.
fn kind_after(kind: &BlockKind, tail: Text) -> BlockKind {
    match kind {
        // A heading cut in its middle gives two headings; Enter at its end starts the
        // text of the section.
        BlockKind::Heading(heading) if !tail.is_empty() => {
            BlockKind::Heading(Heading { text: tail, appendix: false, file: None, ..heading.clone() })
        }
        BlockKind::ListItem(item) => BlockKind::ListItem(ListItem { text: tail, start: None, ..item.clone() }),
        _ => BlockKind::Paragraph(Paragraph { text: tail }),
    }
}
