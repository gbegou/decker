//! The keyboard and the mouse: what a key or a click does to an open document.
//!
//! A window does not decide what Backspace means at the start of a paragraph, or where
//! the caret goes after the last cell of a table. It sends what the person did as an
//! [`Input`], and the open document works out the rest: it keeps the [`Selection`],
//! moves it, and runs the editing commands. The window then draws what
//! [`OpenDocument::shown`] gives it.
//!
//! This keeps every rule of editing in one place, tested without a window.

use decker_doc::edit::{Command, EditError, Shape, Span};
use decker_doc::{word_around, Block, BlockId, BlockKind, Document, Paragraph, Part, Position, Stop, Theorem};
use decker_text::{InlineKind, StyleChange, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::OpenDocument;
use crate::complete::{Offer, Offered};

/// What is selected in an open document.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Selection {
    /// Nothing: no caret is shown.
    #[default]
    Nothing,
    /// Text, from where the selection started (`anchor`) to where the caret is
    /// (`focus`). The two are equal for a caret alone. The focus may be before the
    /// anchor: the selection was then made backwards.
    Text {
        /// Where the selection started.
        anchor: Position,
        /// Where the caret is.
        focus: Position,
    },
    /// A block as a whole: an equation, a page break, a figure.
    Block(BlockId),
}

impl Selection {
    /// A caret alone.
    pub fn caret(at: Position) -> Selection {
        Selection::Text { anchor: at.clone(), focus: at }
    }

    /// Where the caret is, when text is selected.
    pub fn focus(&self) -> Option<&Position> {
        match self {
            Selection::Text { focus, .. } => Some(focus),
            _ => None,
        }
    }

    /// The selection as a stop of the walk through the document: its focus, or its
    /// block.
    fn stop(&self) -> Option<Stop> {
        match self {
            Selection::Nothing => None,
            Selection::Text { focus, .. } => Some(Stop::At(focus.clone())),
            Selection::Block(block) => Some(Stop::On(*block)),
        }
    }
}

/// A key that is not a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Key {
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// Home: the start of the line.
    LineStart,
    /// End: the end of the line.
    LineEnd,
    /// The start of the document.
    DocumentStart,
    /// The end of the document.
    DocumentEnd,
    /// Backspace: deletes before the caret.
    Backspace,
    /// Delete: deletes after the caret.
    Delete,
    /// Enter.
    Enter,
    /// Tab. With `extend` (Shift), the other way.
    Tab,
    /// Escape: out of a note, a caption, a cell.
    Escape,
}

/// What a person did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Input {
    /// The pages are shown for the first time: the caret goes to the start, unless it is somewhere.
    /// The first pages of a long document come seconds after it opened, and what was typed or
    /// chosen meanwhile, which the window may not know of yet, keeps its place.
    Begin,
    /// Pressed a key. `extend` is Shift (the selection grows instead of moving);
    /// `word` is the key that makes arrows and deletions go by words (Ctrl, or Option
    /// on a Mac).
    Key {
        /// The key.
        key: Key,
        /// Whether the selection is extended.
        extend: bool,
        /// Whether the move is by words.
        word: bool,
    },
    /// Typed characters, or pasted plain text without line ends.
    Type(String),
    /// Pressed the mouse at a point of a page, in points from its top left corner.
    /// `count` is 1 for a click, 2 for a double click (a word), 3 for a triple (the
    /// whole text). `extend` is Shift.
    Click {
        /// The page, from 0.
        page: usize,
        /// From the left of the page.
        x: f64,
        /// From the top of the page.
        y: f64,
        /// Whether the selection is extended up to the point.
        extend: bool,
        /// How many clicks in a row.
        count: u8,
    },
    /// Moved the mouse to a point with the button held: the selection follows.
    Drag {
        /// The page.
        page: usize,
        /// From the left of the page.
        x: f64,
        /// From the top of the page.
        y: f64,
    },
    /// Asked to select everything.
    SelectAll,
    /// Asked for a change of style (bold, italic…) of the selected text.
    Style(StyleChange),
    /// Asked for this selection: a panel jumps to a heading, to a diagnostic.
    Select(Selection),
    /// Put this text in the place of the selection: a formula, a citation, pasted
    /// text. [`Input::Type`] is this with plain characters.
    Put(Text),
    /// Put a note (a footnote) at the caret, and the caret in it.
    PutNote,
    /// Paste what the clipboard holds in the place of the selection.
    Paste {
        /// The text of the clipboard.
        text: String,
        /// Whether it is source copied from a decker document (its formulas, styles
        /// and blocks are read) or plain text from elsewhere (pasted as it is).
        source: bool,
    },
    /// Paste blocks that were read from the HTML of another program (Word, a browser):
    /// the same as a paste of source, with the blocks already made. A table pasted where
    /// the caret is in a table cell goes over the cells.
    PasteBlocks {
        /// What the HTML held, as blocks.
        blocks: Vec<BlockKind>,
    },
    /// Chose an offer of the completion: the characters typed since `@` (`back` of
    /// them, the `@` included) are replaced by what the offer names, a citation, a
    /// cross-reference or an acronym.
    Complete {
        /// How many characters before the caret the offer replaces.
        back: usize,
        /// The offer that was chosen.
        offer: Offer,
    },
    /// Give the selected atom (a formula, a citation, a reference) a new content,
    /// and keep it selected: what its panel does while the person edits it.
    /// Boxed (kept behind a pointer) because it is large and would make every input as large.
    SetAtom(Box<InlineKind>),
    /// Add a block (an equation, a table, a figure) after the one the selection is in,
    /// and select it. An empty paragraph becomes the block instead.
    PutBlock(Box<BlockKind>),
    /// Chose what kind of text the selected blocks are: a button or a list of
    /// paragraph styles.
    Shape(Shape),
    /// Chose the editions the selected blocks are in, by their tags; none for all.
    SetOnly(Vec<String>),
    /// Asked to undo.
    Undo,
    /// Asked to redo.
    Redo,
}

impl Input {
    /// Whether the input is about a place on the pages: which character is at a point, where a line ends. The pages
    /// must then show all that was typed before it. On pages one word late, a click after the last word would put the
    /// caret inside it.
    pub(crate) fn reads_pages(&self) -> bool {
        let is_by_line = |key: &Key| matches!(key, Key::Up | Key::Down | Key::LineStart | Key::LineEnd);
        matches!(self, Input::Click { .. } | Input::Drag { .. })
            || matches!(self, Input::Key { key, .. } if is_by_line(key))
    }
}

/// How close to a line of text a click must be, in points, to put the caret in it
/// rather than select the block under it.
const NEAR_A_LINE: f64 = 3.0;

impl OpenDocument {
    /// What is selected.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Does what a key or a click asks. Gives whether the document changed (the pages
    /// are then to be refreshed); the selection may have changed either way.
    ///
    /// # Errors
    ///
    /// [`EditError`] when a command does not apply; nothing is changed then.
    pub fn input(&mut self, input: Input) -> Result<bool, EditError> {
        self.mend_selection();
        self.title_part = None;
        if self.selection == Selection::Nothing && matches!(input, Input::Type(_) | Input::Key { key: Key::Enter, .. })
        {
            // Typed with no caret (nothing clicked yet, or its block just went away): it goes
            // to the start of the document. Dropping it would lose the words without a sign.
            self.start_somewhere()?;
        }
        // The column the up and down arrows follow is kept only between such moves.
        let keeps_column = matches!(input, Input::Key { key: Key::Up | Key::Down, .. });
        let ends_line = matches!(input, Input::Key { key: Key::LineEnd, .. });
        let changed = match input {
            Input::Begin if self.selection != Selection::Nothing => false,
            Input::Begin => self.key(Key::DocumentStart, false, false)?,
            Input::Key { key, extend, word } => self.key(key, extend, word)?,
            Input::Type(text) => self.type_text(&text)?,
            Input::Put(text) => self.put(text)?,
            Input::PutNote => self.put_note()?,
            Input::Paste { text, source } => self.paste(&text, source)?,
            Input::PasteBlocks { blocks } => self.paste_parsed(blocks)?,
            Input::Complete { back, offer } => self.complete(back, &offer)?,
            Input::SetAtom(kind) => self.set_atom(*kind)?,
            Input::PutBlock(kind) => self.put_block(*kind)?,
            Input::Click { page, x, y, extend, count } => self.click(page, x, y, extend, count),
            Input::Drag { page, x, y } => self.drag(page, x, y),
            Input::SelectAll => self.select_all(),
            Input::Style(change) => self.restyle(&change)?,
            Input::Shape(shape) => self.reshape(&shape)?,
            Input::SetOnly(only) => self.set_only_here(only)?,
            Input::Select(selection) => {
                self.selection = selection;
                false
            }
            Input::Undo => self.step_history(true)?,
            Input::Redo => self.step_history(false)?,
        };
        self.caret_style = self.caret_style.take().filter(|(caret, _)| *caret == self.selection);
        if !keeps_column {
            self.column = None;
        }
        if !ends_line {
            self.line_end = None;
        }
        Ok(changed)
    }

    /// Puts the caret at the start of the document, in a paragraph made for it when there is
    /// no block at all (an empty file).
    fn start_somewhere(&mut self) -> Result<(), EditError> {
        if self.document.blocks().is_empty() {
            self.put_block(BlockKind::Paragraph(Paragraph::default()))?;
        }
        self.key(Key::DocumentStart, false, false).map(drop)
    }

    /// Makes the selection one the document still has: a block may have gone with an
    /// undo, a text may be shorter after a reload.
    pub(super) fn mend_selection(&mut self) {
        let document = &self.document;
        let mended = |position: &Position| {
            let length = document.text(position.block, &position.part)?.len();
            Some(Position { offset: position.offset.min(length), ..position.clone() })
        };
        self.selection = match &self.selection {
            Selection::Text { anchor, focus } => match (mended(anchor), mended(focus)) {
                (Some(anchor), Some(focus)) => Selection::Text { anchor, focus },
                _ => Selection::Nothing,
            },
            Selection::Block(block) if document.block(*block).is_none() => Selection::Nothing,
            other => other.clone(),
        };
    }

    /// Two positions in the order of the document.
    pub(super) fn ordered(&self, a: &Position, b: &Position) -> (Position, Position) {
        let rank = |position: &Position| {
            let block = self.document.index_of(position.block).unwrap_or(usize::MAX);
            // Inside a block, its texts in reading order.
            let parts = self.document.block(position.block).map(|block| block.kind.parts()).unwrap_or_default();
            let part = parts.iter().position(|part| *part == position.part).unwrap_or(0);
            (block, part, position.offset)
        };
        if rank(a) <= rank(b) {
            (a.clone(), b.clone())
        } else {
            (b.clone(), a.clone())
        }
    }

    /// The stretch of each text between two positions in order: one when they are in
    /// the same text, else the end of the first text, the bodies between, the start of
    /// the last.
    fn stretches(&self, from: &Position, to: &Position) -> Vec<Span> {
        if from.block == to.block && from.part == to.part {
            return vec![Span { block: from.block, part: from.part.clone(), start: from.offset, end: to.offset }];
        }
        let length = |block: BlockId, part: &Part| self.document.text(block, part).map_or(0, Text::len);
        let mut spans = vec![Span {
            block: from.block,
            part: from.part.clone(),
            start: from.offset,
            end: length(from.block, &from.part),
        }];
        let (first, last) = (self.document.index_of(from.block), self.document.index_of(to.block));
        if let (Some(first), Some(last)) = (first, last) {
            for block in self.document.blocks().get(first + 1..last).unwrap_or_default() {
                spans.extend(block.kind.parts().into_iter().map(|part| {
                    let end = length(block.id, &part);
                    Span { block: block.id, part, start: 0, end }
                }));
            }
        }
        spans.push(Span { block: to.block, part: to.part.clone(), start: 0, end: to.offset });
        spans
    }

    /// The selected text as ordered ends, when text is selected and is not a caret
    /// alone.
    fn range(&self) -> Option<(Position, Position)> {
        match &self.selection {
            Selection::Text { anchor, focus } if anchor != focus => Some(self.ordered(anchor, focus)),
            _ => None,
        }
    }

    /// Runs a command with the caret where the selection is, and puts the caret where
    /// the command says.
    pub(super) fn command(&mut self, command: Command) -> Result<bool, EditError> {
        let before = self.selection.focus().cloned();
        let done = self.run(command, before)?;
        if let Some(caret) = done.caret {
            self.selection = Selection::caret(caret);
        }
        Ok(true)
    }

    /// Deletes the selected text, if any is. Gives whether something was deleted.
    fn delete_range(&mut self) -> Result<bool, EditError> {
        let Some((from, to)) = self.range() else { return Ok(false) };
        if from.block == to.block && from.part == to.part {
            let span = Span { block: from.block, part: from.part.clone(), start: from.offset, end: to.offset };
            self.command(Command::Delete { span })?;
        } else {
            self.command(Command::DeleteBetween { from: from.clone(), to })?;
        }
        // Whatever the command says of the caret, it is where the selection started.
        self.selection = Selection::caret(from);
        Ok(true)
    }

    /// Changes the style of the selected text. One command for each text it is in, and one step
    /// of undo for all. At a bare caret nothing changes in the text: the letters typed there take
    /// the style, until the caret goes elsewhere.
    fn restyle(&mut self, change: &StyleChange) -> Result<bool, EditError> {
        let change = &change.settled(&self.selection_style());
        let Some((from, to)) = self.range().or_else(|| self.link_range(change)) else {
            if let Selection::Text { .. } = self.selection {
                self.caret_style = Some((self.selection.clone(), self.typing_style().with(change)));
            }
            return Ok(false);
        };
        let (selection, depth) = (self.selection.clone(), self.history.depth());
        for span in self.stretches(&from, &to).into_iter().filter(|span| span.start < span.end) {
            self.command(Command::Restyle { span, change: change.clone() })?;
        }
        self.join_gesture(depth);
        // The selection stays, so that a second style can be given.
        self.selection = selection;
        Ok(true)
    }

    /// The ends of the link a bare caret stands in, when the change is one of links:
    /// a link is changed or removed from anywhere inside it, without selecting it all.
    /// `None` for any other change, or a caret outside a link.
    fn link_range(&self, change: &StyleChange) -> Option<(Position, Position)> {
        let StyleChange::Link(_) = change else { return None };
        let Selection::Text { focus, .. } = &self.selection else { return None };
        let around = self.document.text(focus.block, &focus.part)?.link_around(focus.offset)?;
        let at = |offset| Position { offset, ..focus.clone() };
        Some((at(around.start), at(around.end)))
    }

    /// Turns the blocks the selection touches into another kind of text. One command
    /// for each block, one step of undo for all; blocks that are no plain text (a table in the
    /// middle of the selection) are left as they are.
    fn reshape(&mut self, shape: &Shape) -> Result<bool, EditError> {
        if matches!(shape, Shape::Theorem(kind) if kind == Theorem::SOLUTION) {
            if let Some(changed) = self.solution_of_question()? {
                return Ok(changed);
            }
        }
        let blocks: Vec<BlockId> = match &self.selection {
            Selection::Nothing => return Ok(false),
            Selection::Block(block)
                if self.document.block(*block).is_some_and(|found| Shape::of(&found.kind).is_none()) =>
            {
                return self.shape_after(*block, shape);
            }
            Selection::Block(block) => vec![*block],
            Selection::Text { anchor, focus } => {
                let (from, to) = self.ordered(anchor, focus);
                let ranks = (self.document.index_of(from.block), self.document.index_of(to.block));
                let (Some(first), Some(last)) = ranks else { return Ok(false) };
                self.document.blocks().get(first..=last).unwrap_or_default().iter().map(|block| block.id).collect()
            }
        };
        let (selection, depth) = (self.selection.clone(), self.history.depth());
        let mut changed = false;
        for block in blocks {
            let now = self.document.block(block).and_then(|block| Shape::of(&block.kind));
            // `None` is a block without a shape; the same shape needs no command.
            if now.is_some_and(|now| now != *shape) {
                self.command(Command::Reshape { block, shape: shape.clone() })?;
                changed = true;
            }
        }
        self.join_gesture(depth);
        // The selection stays where it was: the texts are the same.
        self.selection = selection;
        Ok(changed)
    }

    /// Makes one step of undo of the commands run since the history had `depth` steps, under the
    /// name they have: one press of a button is taken back by one undo.
    fn join_gesture(&mut self, depth: usize) {
        if let Some(name) = self.history.undo_name().map(str::to_string) {
            self.history.join_since(depth, &name);
        }
    }

    /// Undoes (`undo`) or redoes, with the caret where the selection is.
    fn step_history(&mut self, undo: bool) -> Result<bool, EditError> {
        let caret = self.selection.focus().cloned();
        let done = if undo { self.undo(caret) } else { self.redo(caret) }?;
        Ok(done.is_some())
    }

    /// Selects everything: the whole document when the caret is in the body of a
    /// block, else the whole of the text it is in (a cell, a caption). A list decker writes, a figure or a
    /// formula before the first text or after the last one stays out: a selection starts and ends in a text.
    fn select_all(&mut self) -> bool {
        let in_body = self.selection.focus().is_none_or(|focus| focus.part == Part::Body);
        let ends = |document: &Document| {
            let mut bodies = document.blocks().iter().filter(|block| block.kind.text(&Part::Body).is_some());
            let first = bodies.next()?;
            let last = bodies.next_back().unwrap_or(first);
            let edge = |block: &Block, start| document.text_edge(&Position::body(block.id, 0), start);
            Some((edge(first, true), edge(last, false)))
        };
        if let Some((anchor, focus)) = ends(&self.document).filter(|_| in_body) {
            self.selection = Selection::Text { anchor, focus };
        } else if let Some(focus) = self.selection.focus() {
            let (anchor, focus) = (self.document.text_edge(focus, true), self.document.text_edge(focus, false));
            self.selection = Selection::Text { anchor, focus };
        }
        false
    }

    /// The selection a stop makes when the caret moves there.
    fn moved_to(&self, stop: Stop, extend: bool) -> Selection {
        match (stop, &self.selection, extend) {
            (Stop::At(focus), Selection::Text { anchor, .. }, true) => {
                // A selection runs inside one text, or from the body of a block to the
                // body of another; it does not leave a cell or a caption.
                let same = anchor.block == focus.block && anchor.part == focus.part;
                if same || (anchor.part == Part::Body && focus.part == Part::Body) {
                    Selection::Text { anchor: anchor.clone(), focus }
                } else {
                    self.selection.clone()
                }
            }
            (Stop::On(_), Selection::Text { .. }, true) => self.selection.clone(),
            (Stop::At(focus), ..) => Selection::caret(focus),
            (Stop::On(block), ..) => Selection::Block(block),
        }
    }
}

// The keys and the mouse are in files of their own; they are part of this module (they
// use what is private to it).
mod clipboard;
mod insert;
mod keys;
mod mouse;
mod paste;
mod shown;

pub use clipboard::{Copied, CopiedPart, NotCopied};
pub use mouse::TitlePart;
pub use shown::{CaptionPlace, Shown};

/// The command that puts a block after another, or first (`None`), inside `depth` blocks.
fn insertion(after: Option<BlockId>, kind: BlockKind, depth: u8) -> Command {
    let deeper = Some(depth.saturating_sub(1));
    Command::InsertBlock { after, kind: Box::new(kind), continues: depth > 0, deeper }
}

/// The word around a position, as a selection.
fn word_at(document: &Document, position: &Position) -> Selection {
    let Some(text) = document.text(position.block, &position.part) else { return Selection::caret(position.clone()) };
    let (start, end) = word_around(text, position.offset);
    Selection::Text {
        anchor: Position { offset: start, ..position.clone() },
        focus: Position { offset: end, ..position.clone() },
    }
}
