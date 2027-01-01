//! What each key does.

use decker_doc::edit::{Command, EditError, Span};
use decker_doc::{word_boundary, BlockId, BlockKind, Paragraph, Part, Position, Stop};
use decker_typeset::Geometry;

use super::{insertion, Input, Key, Selection};
use crate::open::OpenDocument;

impl OpenDocument {
    /// Does what a key asks. Gives whether the document changed.
    pub(super) fn key(&mut self, key: Key, extend: bool, word: bool) -> Result<bool, EditError> {
        match key {
            Key::Left | Key::Right => self.sideways(key == Key::Right, extend, word),
            Key::Up | Key::Down => return self.vertical(key == Key::Down, extend),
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

    /// Whether an input is about a place on the pages (which character is at a point, where a line ends) and they do not
    /// show the text as it is now.
    pub(crate) fn lacks_lines(&self, input: &Input) -> bool {
        match input {
            // On pages of the text as it is, though not those of the caret: a document that is still opening.
            Input::Click { .. } | Input::Drag { .. } => self.view.lines(self.revision).is_none(),
            _ => input.reads_pages() && matches!(self.selection, Selection::Text { .. }) && !self.knows_lines(),
        }
    }

    /// Whether the pages say where the lines of the text are as it is now, at the place of the caret.
    pub(crate) fn knows_lines(&self) -> bool {
        self.view.lines(self.revision).is_some() && !self.is_elsewhere()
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
    /// the pages. That of a table is above it, or under it in some layouts: up from the first row
    /// leads there, or down from the last. From that of a figure, to the text before or after.
    /// `found` is where the lines of the pages lead.
    fn by_empty_caption(&self, from: &Position, down: bool, found: Option<&Position>) -> Option<Stop> {
        if !self.document.text(from.block, &Part::Caption).is_some_and(|caption| caption.is_empty()) {
            return None;
        }
        let Some(BlockKind::Table(table)) = self.document.block(from.block).map(|block| &block.kind) else {
            return (from.part == Part::Caption).then(|| self.document.step(&Stop::At(from.clone()), down)).flatten();
        };
        let above = self.view.geometry().is_none_or(Geometry::table_captions_above);
        let row = if above { 0 } else { table.rows.len().saturating_sub(1) };
        if from.part == Part::Caption {
            // Into the row beside it, or to the text on its other side: that of an arrow from that row,
            // since there may be no room for a line where the caption will be.
            let cell = Position { block: from.block, part: Part::Cell { row, column: 0 }, offset: 0 };
            let away = |geometry: &Geometry| geometry.vertical(&cell, down, geometry.caret(&cell)?.x);
            let to = if down == above { found.cloned() } else { self.view.geometry().and_then(away) };
            return to.map(Stop::At);
        }
        let leaves = found.is_none_or(|to| to.block != from.block);
        let edge = matches!(from.part, Part::Cell { row: at, .. } if at == row);
        (down != above && edge && leaves).then_some(Stop::At(Position {
            block: from.block,
            part: Part::Caption,
            offset: 0,
        }))
    }

    /// The first answer space, or listing without a caption, between the text of the caret and the one the lines lead to,
    /// `found`: an arrow stops on it, though no line of it can be written in.
    fn without_lines_between(&self, from: &Position, found: Option<&Position>, down: bool) -> Option<Stop> {
        let rank = |at: &Position| self.document.index_of(at.block);
        let blocks = self.document.blocks();
        let (here, there) = (rank(from)?, found.and_then(rank));
        let is_space = |rank: &usize| match &blocks[*rank].kind {
            BlockKind::Code(code) => code.caption.is_empty(),
            kind => kind.answer().is_some(),
        };
        let space = if down {
            (here + 1..there.unwrap_or(blocks.len())).find(is_space)
        } else {
            (there.map_or(0, |there| there + 1)..here).rev().find(is_space)
        };
        space.map(|rank| Stop::On(blocks[rank].id))
    }

    /// Down past the end of a document that ends with a table, a figure or an equation, or up past
    /// the start of one that begins with it (an imported file that opens with a chart): a new
    /// paragraph there, since no other place is there to go to. Gives whether it was made.
    fn past_the_edge(&mut self, down: bool) -> Result<bool, EditError> {
        let from = match &self.selection {
            Selection::Text { focus, .. } if focus.part != Part::Body => focus.block,
            Selection::Block(block) => *block,
            _ => return Ok(false),
        };
        let blocks = self.document.blocks();
        if if down { blocks.last() } else { blocks.first() }.is_none_or(|edge| edge.id != from) {
            return Ok(false);
        }
        let kind = BlockKind::Paragraph(Paragraph::default());
        self.command(insertion(down.then_some(from), kind, 0))
    }

    /// The up and down arrows: one line on the pages.
    fn vertical(&mut self, down: bool, extend: bool) -> Result<bool, EditError> {
        let Some(geometry) = self.view.lines(self.revision) else {
            self.beside(down, extend);
            return Ok(false);
        };
        let target = match &self.selection {
            Selection::Nothing => None,
            // From a block as a whole: what is before or after it.
            Selection::Block(block) => self.document.step(&Stop::On(*block), down),
            Selection::Text { focus, .. } => {
                // The column is where the caret was when the arrows started: going
                // through a short line does not pull it to the left for good.
                let (from, at_end) = on_its_line(focus, self.line_end.as_ref());
                let caret = || if at_end { geometry.caret_after(focus) } else { geometry.caret(focus) };
                let column = self.column.or_else(|| caret().map(|caret| caret.x));
                self.column = column;
                let found = column.and_then(|x| geometry.vertical(&from, down, x));
                let caption = if extend { None } else { self.by_empty_caption(focus, down, found.as_ref()) };
                // The caption of a table is written after its cells and drawn above them: what
                // the lines lead to can be the table again, from its last row.
                let space = if extend { None } else { self.without_lines_between(focus, found.as_ref(), down) };
                caption.or(space).or_else(|| found.map(Stop::At))
            }
        };
        if !extend && target.is_none() && self.past_the_edge(down)? {
            return Ok(true);
        }
        // Past the first or the last line: the start or the end of the text.
        let edge = || self.selection.focus().map(|focus| Stop::At(self.document.text_edge(focus, !down)));
        if let Some(stop) = target.or_else(edge) {
            self.selection = self.moved_to(stop, extend);
        }
        Ok(false)
    }

    /// The up and down arrows without pages of this text to read the lines from: the text before or after.
    fn beside(&mut self, down: bool, extend: bool) {
        let from = match &self.selection {
            Selection::Nothing => return,
            Selection::Block(block) => Stop::On(*block),
            Selection::Text { focus, .. } => Stop::At(self.document.text_edge(focus, !down)),
        };
        let stop = self.document.step(&from, down).unwrap_or(from);
        self.selection = self.moved_to(stop, extend);
    }

    /// Home and End: the ends of the line the caret is on.
    fn line_edge(&mut self, start: bool, extend: bool) {
        let Some(focus) = self.selection.focus().cloned() else { return };
        let (on, _) = on_its_line(&focus, self.line_end.as_ref());
        let geometry = self.view.lines(self.revision);
        let line = geometry.and_then(|geometry| geometry.line(&on));
        // Without pages of this text to read the line from (Typst refused it), the ends of the text.
        let (first, last) = line.unwrap_or_else(|| {
            let edge = |start| self.document.text_edge(&focus, start).offset;
            (edge(true), edge(false))
        });
        let mut to = Position { offset: if start { first } else { last }, ..focus };
        self.line_end = None;
        if let Some(geometry) = geometry.filter(|geometry| !start && geometry.is_cut(&to)) {
            if geometry.is_after_space(&to) {
                // Before the space that ends the line: after it, the next line starts.
                to.offset -= 1;
            } else {
                self.line_end = Some(to.clone());
            }
        }
        self.selection = self.moved_to(Stop::At(to), extend);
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
        // At the edge of the text. Only the body of a block joins its neighbor: a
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

    /// Adds an empty paragraph after a block: inside the theorem or the solution that block is in, and in its editions.
    pub(super) fn paragraph_after(&mut self, block: BlockId) -> Result<bool, EditError> {
        let depth = self.document.block(block).map_or(0, decker_doc::depth_next_to);
        let before = self.document.block(block).filter(|before| before.attrs.depth() == depth);
        let tags = before.map(|before| before.attrs.tags_alone()).unwrap_or_default();
        let steps = self.history.depth();
        self.command(insertion(Some(block), BlockKind::Paragraph(Paragraph::default()), depth))?;
        let made = self.document.index_of(block).and_then(|rank| self.document.blocks().get(rank + 1));
        if let Some(made) = made.filter(|made| !made.attrs.has_tags_of(&tags)) {
            let (block, attrs) = (made.id, made.attrs.clone().with_tags_of(&tags));
            self.command(Command::ChangeAttrs { block, attrs })?;
            self.join_gesture(steps);
        }
        Ok(true)
    }

    /// Enter: a new paragraph.
    fn enter(&mut self) -> Result<bool, EditError> {
        self.delete_range()?;
        match self.selection.clone() {
            Selection::Nothing => Ok(false),
            Selection::Block(block) => self.paragraph_after(block),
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
                    return self.paragraph_after(block);
                };
                let end = Position { block, part: below, offset: text.len() };
                self.selection = Selection::Text { anchor: self.document.text_edge(&end, true), focus: end };
                Ok(false)
            }
            _ => self.paragraph_after(block),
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
                // step lands in the neighboring text.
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

/// The place that says which line the caret is on, and whether the caret is at the end of that line though the next one
/// starts at the same place (`end` is where the End key went).
fn on_its_line(focus: &Position, end: Option<&Position>) -> (Position, bool) {
    let at_end = end == Some(focus) && focus.offset > 0;
    (Position { offset: focus.offset - usize::from(at_end), ..focus.clone() }, at_end)
}
