//! What each key does.

use decker_doc::edit::{Command, EditError, Span};
use decker_doc::{word_boundary, BlockKind, Part, Position, Stop};

use super::{paragraph_after, Key, Selection};
use crate::open::OpenDocument;

impl OpenDocument {
    /// Does what a key asks. Gives whether the document changed.
    pub(super) fn key(&mut self, key: Key, extend: bool, word: bool) -> Result<bool, EditError> {
        match key {
            Key::Left | Key::Right => self.sideways(key == Key::Right, extend, word),
            Key::Up | Key::Down => self.vertical(key == Key::Down, extend),
            Key::LineStart | Key::LineEnd => self.line_edge(key == Key::LineStart, extend),
            Key::DocumentStart | Key::DocumentEnd => {
                let stop =
                    if key == Key::DocumentStart { self.document.first_stop() } else { self.document.last_stop() };
                if let Some(stop) = stop {
                    self.selection = self.moved_to(stop, extend);
                }
            }
            Key::Backspace => return self.erase(false, word),
            Key::Delete => return self.erase(true, word),
            Key::Enter => return self.enter(),
            Key::Tab => return self.tab(!extend),
            Key::Escape => self.step_out(),
        }
        // The arrows move the selection and leave the document as it is.
        Ok(false)
    }

    /// The left and right arrows.
    fn sideways(&mut self, forward: bool, extend: bool, word: bool) {
        // Without Shift, an arrow on selected text puts the caret at its end on the
        // side of the arrow.
        if let (Some((from, to)), false) = (self.range(), extend) {
            self.selection = Selection::caret(if forward { to } else { from });
            return;
        }
        let Some(from) = self.selection.stop() else { return };
        let next = if word { self.document.step_word(&from, forward) } else { self.document.step(&from, forward) };
        if let Some(stop) = next {
            self.selection = self.moved_to(stop, extend);
        }
    }

    /// Where an arrow up or down goes for a caption with nothing in it, which has no line on
    /// the pages: into it, down from the last row of its table; out of it, to the text before
    /// or after. `found` is where the lines of the pages lead.
    fn by_empty_caption(&self, from: &Position, down: bool, found: Option<&Position>) -> Option<Stop> {
        if !self.document.text(from.block, &Part::Caption).is_some_and(|caption| caption.is_empty()) {
            return None;
        }
        if from.part == Part::Caption {
            return self.document.step(&Stop::At(from.clone()), down);
        }
        let Some(BlockKind::Table(table)) = self.document.block(from.block).map(|block| &block.kind) else {
            return None;
        };
        let last = matches!(from.part, Part::Cell { row, .. } if row + 1 == table.rows.len());
        let leaves = found.is_none_or(|to| to.block != from.block);
        (down && last && leaves).then_some(Stop::At(Position { block: from.block, part: Part::Caption, offset: 0 }))
    }

    /// The up and down arrows: one line on the pages.
    fn vertical(&mut self, down: bool, extend: bool) {
        let Some(geometry) = self.view.geometry() else { return };
        let target = match &self.selection {
            Selection::Nothing => None,
            // From a block as a whole: what is before or after it.
            Selection::Block(block) => self.document.step(&Stop::On(*block), down),
            Selection::Text { focus, .. } => {
                // The column is where the caret was when the arrows started: going
                // through a short line does not pull it to the left for good.
                let column = self.column.or_else(|| geometry.caret(focus).map(|caret| caret.x));
                self.column = column;
                let found = column.and_then(|x| geometry.vertical(focus, down, x));
                let caption = if extend { None } else { self.by_empty_caption(focus, down, found.as_ref()) };
                // Past the first or the last line: the start or the end of the text.
                caption.or_else(|| Some(Stop::At(found.unwrap_or_else(|| self.document.text_edge(focus, !down)))))
            }
        };
        if let Some(stop) = target {
            self.selection = self.moved_to(stop, extend);
        }
    }

    /// Home and End: the ends of the line the caret is on.
    fn line_edge(&mut self, start: bool, extend: bool) {
        let Some(focus) = self.selection.focus().cloned() else { return };
        let line = self.view.geometry().and_then(|geometry| geometry.line(&focus));
        // Without pages to read the line from, the ends of the text.
        let offset = match line {
            Some((first, last)) => {
                if start {
                    first
                } else {
                    last
                }
            }
            None => self.document.text_edge(&focus, start).offset,
        };
        self.selection = self.moved_to(Stop::At(Position { offset, ..focus }), extend);
    }

    /// Backspace (`forward` false) and Delete (`forward` true).
    fn erase(&mut self, forward: bool, word: bool) -> Result<bool, EditError> {
        if self.delete_range()? {
            return Ok(true);
        }
        match self.selection.clone() {
            Selection::Nothing => Ok(false),
            Selection::Block(block) => {
                // The caret goes to what was before the block, or after it.
                let on = Stop::On(block);
                let beside = self.document.step(&on, false).or_else(|| self.document.step(&on, true));
                self.command(Command::RemoveBlock { block })?;
                self.selection = beside.map_or(Selection::Nothing, |stop| self.moved_to(stop, false));
                Ok(true)
            }
            Selection::Text { focus, .. } => self.erase_at(&focus, forward, word),
        }
    }

    /// Erases beside a caret: a character, a word, or, at the end of a text, the line
    /// end between two blocks.
    fn erase_at(&mut self, at: &Position, forward: bool, word: bool) -> Result<bool, EditError> {
        let Some(text) = self.document.text(at.block, &at.part) else { return Ok(false) };
        let length = text.len();
        let other = if word {
            word_boundary(text, at.offset, forward)
        } else if forward {
            (at.offset + 1).min(length)
        } else {
            at.offset.saturating_sub(1)
        };
        if other != at.offset {
            let (start, end) = (other.min(at.offset), other.max(at.offset));
            return self.command(Command::Delete { span: Span { block: at.block, part: at.part.clone(), start, end } });
        }
        // At the edge of the text. Only the body of a block joins its neighbour: a
        // cell or a caption ends there.
        if at.part != Part::Body {
            return Ok(false);
        }
        let command =
            if forward { Command::JoinForward { block: at.block } } else { Command::JoinBackward { block: at.block } };
        match self.command(command) {
            Ok(changed) => Ok(changed),
            // Nothing to join with (the first block, a table before): the key does
            // nothing, which is not an error to tell the person about.
            Err(EditError::NothingToJoin(_) | EditError::NotBody(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Enter: a new paragraph.
    fn enter(&mut self) -> Result<bool, EditError> {
        self.delete_range()?;
        match self.selection.clone() {
            Selection::Nothing => Ok(false),
            Selection::Block(block) => self.command(paragraph_after(block)),
            Selection::Text { focus, .. } if focus.part != Part::Body => self.leave(&focus),
            Selection::Text { focus, .. } => self.command(Command::Split { at: focus }),
        }
    }

    /// Enter in a text that holds one paragraph: it is finished, and the caret goes where
    /// one writes next. From a cell, the cell below; from the last row or a caption, a new
    /// paragraph after the block; from a note, the text after its mark.
    fn leave(&mut self, from: &Position) -> Result<bool, EditError> {
        let block = from.block;
        match &from.part {
            Part::Note { of, at } => {
                self.selection = Selection::caret(Position { block, part: (**of).clone(), offset: at + 1 });
                Ok(false)
            }
            Part::Cell { row, column } => {
                let below = Part::Cell { row: row + 1, column: *column };
                let Some(text) = self.document.text(block, &below) else {
                    return self.command(paragraph_after(block));
                };
                let end = Position { block, part: below, offset: text.len() };
                self.selection = Selection::Text { anchor: self.document.text_edge(&end, true), focus: end };
                Ok(false)
            }
            _ => self.command(paragraph_after(block)),
        }
    }

    /// Escape: out of the text inside a block. From a note, to the text after its mark; from a
    /// caption or a cell, to the block as a whole, which can then be deleted or written after.
    fn step_out(&mut self) {
        let Some(from) = self.selection.focus().cloned() else { return };
        self.selection = match from.part {
            Part::Body => return,
            Part::Note { of, at } => Selection::caret(Position { block: from.block, part: *of, offset: at + 1 }),
            _ => Selection::Block(from.block),
        };
    }

    /// Tab: deeper in a list (`forward`) or back; the next or the previous cell in a
    /// table, whose last cell is followed by a new row. From the caption of a table, back to
    /// its cells.
    fn tab(&mut self, forward: bool) -> Result<bool, EditError> {
        let Some(focus) = self.selection.focus().cloned() else { return Ok(false) };
        let kind = self.document.block(focus.block).map(|block| &block.kind);
        match (kind, &focus.part) {
            (Some(BlockKind::ListItem(_)), Part::Body) => {
                let selection = self.selection.clone();
                self.command(Command::Indent { block: focus.block, deeper: forward })?;
                self.selection = selection;
                Ok(true)
            }
            (Some(BlockKind::Table(table)), Part::Cell { row, column })
                if forward && row + 1 == table.rows.len() && column + 1 == table.columns.len() =>
            {
                let at = row + 1;
                self.command(Command::InsertRow { block: focus.block, at })?;
                let first = Part::Cell { row: at, column: 0 };
                self.selection = Selection::caret(Position { block: focus.block, part: first, offset: 0 });
                Ok(true)
            }
            (Some(BlockKind::Table(_)), part) if matches!(part, Part::Cell { .. }) || !forward => {
                // From the end of this cell forwards, from its start backwards: the
                // step lands in the neighbouring text.
                let edge = Stop::At(self.document.text_edge(&focus, !forward));
                if let Some(Stop::At(next)) =
                    self.document.step(&edge, forward).filter(|stop| stop.block() == focus.block)
                {
                    // The whole cell is selected, ready to be typed over.
                    let (anchor, focus) = (self.document.text_edge(&next, true), self.document.text_edge(&next, false));
                    self.selection = Selection::Text { anchor, focus };
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }
}
