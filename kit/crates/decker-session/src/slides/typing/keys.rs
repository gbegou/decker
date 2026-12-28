//! What each key does in the text of an element.

use decker_doc::word_boundary;
use decker_slides::edit::{Command, EditError, Position, Selection};
use decker_slides::{ElementId, ElementKind, Paragraph, Part};
use decker_text::Text;

use crate::open::Key;
use crate::slides::{OpenPresentation, SlideInput};

/// What Tab types in a paragraph without a bullet: an em space, as wide as the letters are
/// high. (Typst makes one ordinary space of a tab character.)
const WIDE_SPACE: &str = "\u{2003}";

impl OpenPresentation {
    /// Does what a key asks. Gives whether the presentation changed.
    pub(super) fn key(&mut self, key: Key, extend: bool, word: bool) -> Result<bool, EditError> {
        let Selection::Text { to: focus, .. } = self.selection.clone() else { return Ok(false) };
        let target = match key {
            Key::Left | Key::Right => self.sideways(&focus, key == Key::Right, extend, word),
            Key::Up | Key::Down => self.vertical(&focus, key == Key::Down),
            Key::LineStart | Key::LineEnd => self.line_edge(&focus, key == Key::LineStart),
            Key::DocumentStart => self.edge(focus.element, true),
            Key::DocumentEnd => self.edge(focus.element, false),
            Key::Backspace => return self.erase(&focus, false, word),
            Key::Delete => return self.erase(&focus, true, word),
            Key::Enter => return self.quietly(Command::Split),
            Key::Tab => return self.tab(&focus, !extend),
            // The window leaves the text on Escape, and selects its box.
            Key::Escape => None,
        };
        if let Some(at) = target {
            self.selection = self.moved_to(at, extend);
        }
        // The arrows move the selection and leave the presentation as it is.
        Ok(false)
    }

    /// Whether an input is about a place on the slide shown (which character is at a point, where a line ends) and its
    /// page does not show its texts as they are now.
    pub(crate) fn lacks_lines(&self, input: &SlideInput) -> bool {
        let is_by_line = |key: &Key| matches!(key, Key::Up | Key::Down | Key::LineStart | Key::LineEnd);
        let reads = match input {
            SlideInput::Click { .. } | SlideInput::Drag { .. } => true,
            SlideInput::Key { key, .. } => is_by_line(key) && matches!(self.selection, Selection::Text { .. }),
            _ => false,
        };
        reads && self.shown_slide().is_some() && !self.knows_lines()
    }

    /// Whether the page of the slide shown says where the lines of its texts are as they are now.
    pub(crate) fn knows_lines(&self) -> bool {
        self.shown_slide().is_some_and(|slide| self.view.is_placed(slide, self.revision))
    }

    /// Whether the text at a place is written from the right to the left.
    fn is_rtl(&self, at: &Position) -> bool {
        let body = self.presentation.element(at.element).and_then(|element| match &element.kind {
            ElementKind::Text(text_box) => Some(&text_box.body),
            ElementKind::Shape(shape) => Some(&shape.body),
            _ => None,
        });
        match (&at.part, body) {
            (Part::Paragraph(rank), Some(body)) => body.paragraphs.get(*rank).is_some_and(Paragraph::is_rtl),
            _ => self.text_of(at).is_some_and(Text::is_rtl),
        }
    }

    /// Where the left and right arrows go: a place, a word, or into the next text of
    /// the element. Without Shift, an arrow on selected text goes to its end on the
    /// side of the arrow.
    fn sideways(&mut self, focus: &Position, forward: bool, extend: bool, word: bool) -> Option<Position> {
        let text = self.text_of(focus)?;
        // In Arabic or Hebrew the text goes on to the left.
        let forward = forward != self.is_rtl(focus);
        if let (Ok((first, last)), false) = (self.selection.text_range(), extend) {
            if first != last {
                return Some(if forward { last } else { first });
            }
        }
        let length = text.len();
        let next = if word {
            word_boundary(text, focus.offset, forward)
        } else if forward {
            (focus.offset + 1).min(length)
        } else {
            focus.offset.saturating_sub(1)
        };
        if next != focus.offset {
            return Some(Position { offset: next, ..focus.clone() });
        }
        // At the edge of the text: into the text before or after it.
        self.beside(focus, forward)
    }

    /// The start of the text after a place, or the end of the text before it, in the same element.
    fn beside(&self, focus: &Position, forward: bool) -> Option<Position> {
        let parts = self.parts_of(focus.element);
        let rank = parts.iter().position(|part| *part == focus.part)?;
        let beside = if forward { parts.get(rank + 1) } else { rank.checked_sub(1).and_then(|rank| parts.get(rank)) };
        let part = beside?.clone();
        let offset = if forward { 0 } else { self.length(focus.element, &part) };
        Some(Position { element: focus.element, part, offset })
    }

    /// Where the up and down arrows go: the line above or below on the page, or the
    /// start (the end) of the element's texts from the first (last) line.
    fn vertical(&mut self, focus: &Position, down: bool) -> Option<Position> {
        let slide = self.shown_slide()?;
        if !self.knows_lines() {
            // No page of this text (Typst refused it): the text before or after.
            return self.beside(focus, down).or_else(|| self.edge(focus.element, !down));
        }
        // The column is where the caret was when the arrows started: going through a
        // short line does not pull it to the left for good.
        let letters = self.view.letters(slide).and_then(|found| found.element(focus.element));
        let (from, at_end) = on_its_line(focus, self.line_end.as_ref());
        let caret = letters.and_then(|letters| if at_end { letters.caret_after(focus) } else { letters.caret(focus) });
        let column = self.column.or_else(|| caret.map(|caret| caret.x));
        let found = column.and_then(|x| letters.and_then(|letters| letters.vertical(&from, down, x)));
        self.column = column;
        found.or_else(|| self.edge(focus.element, !down))
    }

    /// Where Home and End go: the ends of the line, or of the text when its lines are
    /// not known.
    fn line_edge(&mut self, focus: &Position, start: bool) -> Option<Position> {
        let slide = self.shown_slide()?;
        let known = self.knows_lines();
        let letters = self.view.letters(slide).filter(|_| known).and_then(|found| found.element(focus.element));
        let (on, _) = on_its_line(focus, self.line_end.as_ref());
        let line = letters.and_then(|letters| letters.line(&on));
        let known = line.map(|(first, last)| if start { first } else { last });
        let mut to = Position { offset: known.unwrap_or_default(), ..focus.clone() };
        let cut = known.is_some() && !start && letters.is_some_and(|letters| letters.is_cut(&to));
        if cut && letters.is_some_and(|letters| letters.is_after_space(&to)) {
            // Before the space that ends the line: after it, the next line starts.
            to.offset -= 1;
            self.line_end = None;
        } else {
            self.line_end = cut.then(|| to.clone());
        }
        if known.is_none() && !start {
            to.offset = self.length(focus.element, &focus.part);
        }
        Some(to)
    }

    /// The first (`start`) or the last place of the texts of an element.
    fn edge(&self, element: ElementId, start: bool) -> Option<Position> {
        let parts = self.parts_of(element);
        let part = if start { parts.first() } else { parts.last() }?.clone();
        let offset = if start { 0 } else { self.length(element, &part) };
        Some(Position { element, part, offset })
    }

    /// The length of a text of an element; 0 for one it does not have.
    fn length(&self, element: ElementId, part: &Part) -> usize {
        let text = self.presentation.element(element).and_then(|found| found.kind.text(part));
        text.map_or(0, Text::len)
    }

    /// Backspace (`forward` false) and Delete (`forward` true): the selected text, else
    /// a letter or a word beside the caret, else the line end between two paragraphs.
    fn erase(&mut self, focus: &Position, forward: bool, word: bool) -> Result<bool, EditError> {
        if let Ok((first, last)) = self.selection.text_range() {
            if first != last {
                self.run(Command::Delete)?;
                return Ok(true);
            }
        }
        let Some(text) = self.text_of(focus) else { return Ok(false) };
        let other = if word {
            word_boundary(text, focus.offset, forward)
        } else if forward {
            (focus.offset + 1).min(text.len())
        } else {
            focus.offset.saturating_sub(1)
        };
        if other != focus.offset {
            let (start, end) = (other.min(focus.offset), other.max(focus.offset));
            self.selection = Selection::Text {
                from: Position { offset: start, ..focus.clone() },
                to: Position { offset: end, ..focus.clone() },
            };
            self.run(Command::Delete)?;
            return Ok(true);
        }
        self.quietly(if forward { Command::JoinForward } else { Command::JoinBackward })
    }

    /// Runs a command that may not apply where the caret is (Enter in a caption, Backspace
    /// at the start of the first paragraph): then the key does nothing, which is not an
    /// error to tell the person about.
    fn quietly(&mut self, command: Command) -> Result<bool, EditError> {
        match self.run(command) {
            Ok(()) => Ok(true),
            Err(EditError::NothingToJoin(_) | EditError::NotParagraph(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Goes from the title of a slide to its next place (its subtitle, its text) or back: the
    /// whole of the text there is selected, ready to be typed over. Gives whether there was a
    /// place to go to.
    fn next_place(&mut self, from: ElementId, forward: bool) -> bool {
        let slides = self.presentation.slides().iter();
        let Some(slide) = slides.into_iter().find(|slide| slide.elements.iter().any(|one| one.id == from)) else {
            return false;
        };
        let in_place =
            |one: &&decker_slides::Element| matches!(&one.kind, ElementKind::Text(text) if text.placeholder.is_some());
        let places: Vec<ElementId> = slide.elements.iter().filter(in_place).map(|one| one.id).collect();
        let Some(rank) = places.iter().position(|place| *place == from) else { return false };
        let next = if forward { places.get(rank + 1) } else { rank.checked_sub(1).and_then(|at| places.get(at)) };
        let Some(next) = next.copied() else { return false };
        let (Some(from), Some(to)) = (self.edge(next, true), self.edge(next, false)) else { return false };
        self.selection = Selection::Text { from, to };
        true
    }

    /// Tab: the next cell of a table (`forward`) or the one before, its text selected;
    /// a level deeper (or back) in a bulleted paragraph; from a place of the slide without
    /// bullets, such as its title, the next place; elsewhere a wide space.
    fn tab(&mut self, focus: &Position, forward: bool) -> Result<bool, EditError> {
        match &focus.part {
            Part::Cell { .. } => {
                let parts = self.parts_of(focus.element);
                let cells: Vec<&Part> = parts.iter().filter(|part| matches!(part, Part::Cell { .. })).collect();
                let rank = cells.iter().position(|part| **part == focus.part).unwrap_or(0);
                let next = if forward { cells.get(rank + 1) } else { rank.checked_sub(1).and_then(|at| cells.get(at)) };
                if let Some(part) = next {
                    let part = (*part).clone();
                    let end = self.length(focus.element, &part);
                    let from = Position { element: focus.element, part: part.clone(), offset: 0 };
                    self.selection =
                        Selection::Text { from, to: Position { element: focus.element, part, offset: end } };
                }
                Ok(false)
            }
            Part::Paragraph(index) => {
                let body = match self.presentation.element(focus.element).map(|found| &found.kind) {
                    Some(ElementKind::Text(text_box)) => Some(&text_box.body),
                    Some(ElementKind::Shape(shape)) => Some(&shape.body),
                    _ => None,
                };
                let bullet = body.and_then(|body| body.paragraphs.get(*index)).and_then(|paragraph| paragraph.bullet);
                if bullet.is_none() && self.next_place(focus.element, forward) {
                    return Ok(false);
                }
                if bullet.is_none() {
                    // Without a bullet there is no level to go to: a wide space is typed,
                    // over nothing (selected words are not lost to a Tab).
                    let bare = matches!(&self.selection, Selection::Text { from, to } if from == to);
                    return if forward && bare { self.type_text(WIDE_SPACE) } else { Ok(false) };
                }
                let selection = self.selection.clone();
                self.run(Command::Indent { deeper: forward })?;
                self.selection = selection;
                Ok(true)
            }
            Part::Caption => Ok(false),
        }
    }
}

/// The place that says which line the caret is on, and whether the caret is at the end of that line though the next one
/// starts at the same place (`end` is where the End key went).
fn on_its_line(focus: &Position, end: Option<&Position>) -> (Position, bool) {
    let at_end = end == Some(focus) && focus.offset > 0;
    (Position { offset: focus.offset - usize::from(at_end), ..focus.clone() }, at_end)
}
