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
use decker_doc::{word_around, BlockId, BlockKind, Document, Paragraph, Part, Position, Stop};
use decker_text::{CharStyle, InlineKind, StyleChange, Text};
use decker_typeset::{Caret, Spot};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::OpenDocument;
use crate::complete::{Offer, Offered};
use crate::count::{count_section, count_text, Counts};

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
    SetAtom(InlineKind),
    /// Add a block (an equation, a table, a figure) after the one the selection is in,
    /// and select it. An empty paragraph becomes the block instead.
    PutBlock(Box<BlockKind>),
    /// Chose what kind of text the selected blocks are: a button or a list of
    /// paragraph styles.
    Shape(Shape),
    /// Asked to undo.
    Undo,
    /// Asked to redo.
    Redo,
}

/// What a window draws of the selection.
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct Shown {
    /// The selection.
    pub selection: Selection,
    /// Where the caret stands, when text is selected and its place is on the pages.
    pub caret: Option<Caret>,
    /// The boxes to paint: behind selected text, or around a selected block.
    pub boxes: Vec<Spot>,
    /// The character style at the selection: that of its first character, or the one
    /// typing would take at a bare caret. A toolbar shows it (bold is on) and knows
    /// from it what its buttons switch to.
    pub style: CharStyle,
    /// What kind of text the block of the caret is (a paragraph, a heading of a level,
    /// a list item…); `None` without a caret, or in a block that is not a plain text
    /// (a table, a figure). A window shows it as the paragraph style.
    pub shape: Option<Shape>,
    /// The atom that is selected, when the selection is exactly one (a formula, a
    /// citation, a reference, a note): a window shows its panel.
    pub atom: Option<InlineKind>,
    /// How long the selected text is; `None` for a caret, or when no text is selected.
    pub selected: Option<Counts>,
    /// How long the section of the caret is, its sub-sections included; `None` without
    /// a caret or a selected block.
    pub section: Option<Counts>,
    /// Whether the caret is in a caption that has no words yet. Nothing on the page tells
    /// where it is: a window writes there that a caption is typed.
    pub empty_caption: bool,
    /// The part of the title block that was just clicked: the window goes to its field. The
    /// selection stays where it was.
    pub title_part: Option<TitlePart>,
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
        let changed = match input {
            Input::Key { key, extend, word } => self.key(key, extend, word)?,
            Input::Type(text) => {
                let changed = self.put(Text::plain(&text))?;
                if text == "$" {
                    self.close_formula()?;
                }
                changed
            }
            Input::Put(text) => self.put(text)?,
            Input::PutNote => self.put_note()?,
            Input::Paste { text, source } => self.paste(&text, source)?,
            Input::PasteBlocks { blocks } => self.paste_parsed(blocks)?,
            Input::Complete { back, offer } => self.complete(back, &offer)?,
            Input::SetAtom(kind) => self.set_atom(kind)?,
            Input::PutBlock(kind) => self.put_block(*kind)?,
            Input::Click { page, x, y, extend, count } => self.click(page, x, y, extend, count),
            Input::Drag { page, x, y } => self.drag(page, x, y),
            Input::SelectAll => self.select_all(),
            Input::Style(change) => self.restyle(&change)?,
            Input::Shape(shape) => self.reshape(&shape)?,
            Input::Select(selection) => {
                self.selection = selection;
                false
            }
            Input::Undo => self.step_history(true)?,
            Input::Redo => self.step_history(false)?,
        };
        if !keeps_column {
            self.column = None;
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

    /// What a window draws of the selection, on the pages as last typeset.
    pub fn shown(&self) -> Shown {
        let Some(geometry) = self.view.geometry() else {
            return Shown {
                selection: self.selection.clone(),
                style: self.selection_style(),
                shape: self.selection_shape(),
                atom: self.selected_atom().map(|(_, kind)| kind),
                selected: self.selected_counts(),
                section: self.section_counts(),
                ..Shown::default()
            };
        };
        let (caret, boxes) = match &self.selection {
            Selection::Nothing => (None, Vec::new()),
            Selection::Block(block) => {
                (None, geometry.block(*block).map(|found| found.boxes.clone()).unwrap_or_default())
            }
            Selection::Text { anchor, focus } => {
                let (from, to) = self.ordered(anchor, focus);
                let spans = self.stretches(&from, &to);
                let boxes =
                    spans.iter().flat_map(|span| geometry.stretch(span.block, &span.part, span.start, span.end));
                (geometry.caret(focus), boxes.collect())
            }
        };
        let (style, shape) = (self.selection_style(), self.selection_shape());
        let atom = self.selected_atom().map(|(_, kind)| kind);
        let (selected, section) = (self.selected_counts(), self.section_counts());
        let empty_caption = self.selection.focus().is_some_and(|focus| {
            focus.part == Part::Caption && self.document.text(focus.block, &focus.part).is_none_or(Text::is_empty)
        });
        let (selection, title_part) = (self.selection.clone(), self.title_part);
        Shown { selection, caret, boxes, style, shape, atom, selected, section, empty_caption, title_part }
    }

    /// The counts of the selected text (see [`Shown::selected`]).
    fn selected_counts(&self) -> Option<Counts> {
        let (from, to) = self.range()?;
        let mut total = Counts::default();
        for span in self.stretches(&from, &to) {
            let text = self.document.text(span.block, &span.part)?;
            let piece = text.slice(span.start..span.end).ok()?;
            let counts = count_text(&piece);
            total.words += counts.words;
            total.characters += counts.characters;
        }
        Some(total)
    }

    /// The counts of the section the selection is in (see [`Shown::section`]).
    fn section_counts(&self) -> Option<Counts> {
        let block = match &self.selection {
            Selection::Text { focus, .. } => focus.block,
            Selection::Block(block) => *block,
            Selection::Nothing => return None,
        };
        Some(count_section(&self.document, block))
    }

    /// The shape of the block the caret is in (see [`Shown::shape`]).
    fn selection_shape(&self) -> Option<Shape> {
        let Selection::Text { focus, .. } = &self.selection else { return None };
        // Only the body of a block has a shape: a caption or a cell is not a paragraph
        // that could become a heading.
        if focus.part != Part::Body {
            return None;
        }
        Shape::of(&self.document.block(focus.block)?.kind)
    }

    /// The character style at the selection (see [`Shown::style`]).
    fn selection_style(&self) -> CharStyle {
        let Selection::Text { anchor, focus } = &self.selection else { return CharStyle::default() };
        let (from, to) = self.ordered(anchor, focus);
        let Some(text) = self.document.text(from.block, &from.part) else { return CharStyle::default() };
        // `style_at` gives the style of the character before an offset. With a stretch
        // selected, its first character is the one after its start.
        let offset = if from == to { from.offset } else { (from.offset + 1).min(text.len()) };
        text.style_at(offset)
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
    fn ordered(&self, a: &Position, b: &Position) -> (Position, Position) {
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
    fn command(&mut self, command: Command) -> Result<bool, EditError> {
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
    /// of undo for all.
    fn restyle(&mut self, change: &StyleChange) -> Result<bool, EditError> {
        let Some((from, to)) = self.range().or_else(|| self.link_range(change)) else { return Ok(false) };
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
        let blocks: Vec<BlockId> = match &self.selection {
            Selection::Nothing => return Ok(false),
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
    /// block, else the whole of the text it is in (a cell, a caption).
    fn select_all(&mut self) -> bool {
        let in_body = self.selection.focus().is_none_or(|focus| focus.part == Part::Body);
        let ends = |document: &Document| match (document.first_stop()?, document.last_stop()?) {
            (Stop::At(first), Stop::At(last)) if first.part == Part::Body && last.part == Part::Body => {
                Some((first, last))
            }
            _ => None,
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

pub use clipboard::Copied;
pub use mouse::TitlePart;

/// A paragraph to add after a block.
fn paragraph_after(block: BlockId) -> Command {
    let kind = Box::new(BlockKind::Paragraph(Paragraph::default()));
    Command::InsertBlock { after: Some(block), kind, continues: false }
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
