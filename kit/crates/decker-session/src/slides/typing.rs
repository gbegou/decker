//! Typing on the slide: a caret in a text of an element, moved by keys and the mouse.
//!
//! As in a document (`open/input.rs`), a window does not decide what a key means: it
//! sends what the person did as a [`SlideInput`], and the open presentation works out
//! the rest from the selection ([`Selection::Text`]) and from where the letters are on
//! the page as last typeset ([`decker_typeset::slides::ElementGeometry`]). Typing,
//! deleting and splitting are the editor's own commands ([`Command`]), run at the
//! caret.
//!
//! The caret stays inside one element. It goes from a paragraph to the next of a text
//! box or a shape, and from a cell to the next of a table; Escape (in the window)
//! leaves the text, which selects the element again.
//!
//! A click comes in points of the slide's page. A rotated element's letters are known as
//! if it were not rotated, so the click is first rotated back about the center of the
//! element's frame ([`decker_typeset::slides::Frame::unrotate`]).

mod atoms;
mod keys;

use decker_doc::word_around;
use decker_slides::edit::{stretches, Command, EditError, Editor, Position, Selection, SlideChange, Stamp};
use decker_slides::{Container, ElementId, ElementKind, Part, Point, SlideId, TextBox, VerticalAlign};
use decker_text::{CharStyle, Inline, InlineKind, StyleChange, Text};
use decker_typeset::slides::{frames, Frame};
use decker_typeset::Caret;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::shown::TextShown;
use super::OpenPresentation;

/// How tall the caret of a shape without words is, in points: about a line of a slide.
const BLANK_CARET: f64 = 28.0;
use crate::complete::Offer;
use crate::open::Key;

/// What a person did on the canvas while typing in an element.
///
/// The variants are adjacently tagged for JSON, as every enumeration that travels:
/// `{"type": "Type", "value": "a"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum SlideInput {
    /// Pressed a key that is not a character. `extend` is Shift (the selection grows);
    /// `word` is the key that moves by words (Ctrl, or Option on a Mac). The keys of a
    /// document's pages, with the same meaning: the document's start and end are those
    /// of the element.
    Key {
        /// The key.
        key: Key,
        /// Whether the selection is extended.
        extend: bool,
        /// Whether the move is by words.
        word: bool,
    },
    /// Typed characters.
    Type(String),
    /// Pressed the mouse at a point of the slide shown, in points from the top left
    /// corner of its page. `count` is 1 for a click, 2 for a double click (a word), 3
    /// for a triple (the whole text). `extend` is Shift.
    Click {
        /// From the left of the page.
        x: f64,
        /// From the top of the page.
        y: f64,
        /// Whether the selection is extended up to the point.
        extend: bool,
        /// How many clicks in a row.
        count: u8,
    },
    /// Moved the mouse with the button held: the selection follows.
    Drag {
        /// From the left of the page.
        x: f64,
        /// From the top of the page.
        y: f64,
    },
    /// Selects the whole text of the element: every paragraph of a box, or the cell.
    SelectAll,
    /// Put this text in the place of the selection: a formula, a citation.
    Put(Text),
    /// Chose an offer of the completion: the characters typed since `@` (`back` of them,
    /// the `@` included) are replaced by what the offer names, as in a document.
    Complete {
        /// How many characters before the caret the offer replaces.
        back: usize,
        /// The offer that was chosen.
        offer: Offer,
    },
    /// Give the selected atom (a formula, a citation) a new content, and keep it
    /// selected: what its panel does while the person edits it.
    /// Boxed (kept behind a pointer) because it is large and would make every input as large.
    SetAtom(Box<InlineKind>),
}

impl OpenPresentation {
    /// Does what a key or a click asks, in the text of an element. Gives whether the
    /// presentation changed (its pages are then to be typeset again); the selection may
    /// have changed either way.
    ///
    /// # Errors
    ///
    /// [`EditError`] when a command does not apply; nothing is changed then.
    pub fn input(&mut self, input: SlideInput) -> Result<bool, EditError> {
        let named = self.section_of_title();
        let changed = self.act(input)?;
        if let Some(slide) = named.filter(|_| changed) {
            self.rename_section(slide)?;
        }
        Ok(changed)
    }

    /// The slide shown, when it starts a section called as its title.
    fn section_of_title(&self) -> Option<SlideId> {
        let slide = self.presentation.slide(self.shown_slide()?)?;
        (slide.attrs.section.as_ref()? == &slide.title()).then_some(slide.id)
    }

    /// Gives the section a slide starts the words its title has now: they were the same
    /// before the key, so the person renames both. It is undone with the letters typed. A
    /// title just emptied leaves the section its name.
    fn rename_section(&mut self, slide: SlideId) -> Result<(), EditError> {
        let Some(found) = self.presentation.slide(slide) else { return Ok(()) };
        let title = found.title();
        if title.trim().is_empty() || found.attrs.section.as_ref() == Some(&title) {
            return Ok(());
        }
        let stamp = Stamp { author: self.author.clone(), date: crate::clock::now() };
        let on = Selection::Slides(vec![slide]);
        let change = Editor::new(&mut self.presentation, stamp)
            .run(Command::ChangeSlides(SlideChange::Section(Some(title))), &on)?;
        self.history.did(change.undo, self.selection.clone(), true);
        let typing = self.typing.take();
        self.changed();
        self.typing = typing;
        Ok(())
    }

    /// Does what [`OpenPresentation::input`] says, whatever it means for the section.
    fn act(&mut self, input: SlideInput) -> Result<bool, EditError> {
        self.selection = self.selection.kept(&self.presentation);
        // The column the up and down arrows follow is kept only between such moves.
        let keeps_column = matches!(input, SlideInput::Key { key: Key::Up | Key::Down, .. });
        let ends_line = matches!(input, SlideInput::Key { key: Key::LineEnd, .. });
        let changed = match input {
            SlideInput::Key { key, extend, word } => self.key(key, extend, word)?,
            SlideInput::Type(text) => {
                let set = self.style_set().cloned();
                let changed = self.type_text(&text)?;
                if text == "$" {
                    self.close_formula()?;
                }
                // The style set at the caret goes on with the letters.
                self.caret_style = set.map(|style| (self.selection.clone(), style));
                changed
            }
            SlideInput::Put(text) => self.put(text)?,
            SlideInput::Complete { back, offer } => self.complete(back, &offer)?,
            SlideInput::SetAtom(kind) => self.set_atom(*kind)?,
            SlideInput::Click { x, y, extend, count } => {
                self.click(Point { x, y }, extend, count);
                false
            }
            SlideInput::Drag { x, y } => {
                self.drag(Point { x, y });
                false
            }
            SlideInput::SelectAll => {
                self.select_all_text();
                false
            }
        };
        self.forget_caret_style();
        if !keeps_column {
            self.column = None;
        }
        if !ends_line {
            self.line_end = None;
        }
        Ok(changed)
    }

    /// What to draw of a selection in a text, on the pages as last typeset; `None`
    /// when the selection is not in a text of an element of `slide`.
    pub(super) fn text_shown(&mut self, slide: SlideId) -> Option<TextShown> {
        let Selection::Text { from, to } = self.selection.clone() else { return None };
        let style = self.shown_style(&from, &to);
        let ranges = match self.selection.text_range() {
            Ok((first, last)) if first != last => stretches(&self.presentation, &first, &last),
            _ => Vec::new(),
        };
        let blank = self.caret_of_blank(&to);
        let letters = self.view.letters(slide).and_then(|found| found.element(from.element));
        let at_end = if self.line_end.as_ref() == Some(&to) {
            letters.and_then(|letters| letters.caret_after(&to))
        } else {
            None
        };
        let caret = at_end.or_else(|| letters.and_then(|letters| letters.caret(&to))).or(blank);
        let boxes = letters.map_or_else(Vec::new, |letters| {
            ranges.iter().flat_map(|(part, start, end)| letters.stretch(part, *start, *end)).collect()
        });
        let atom = self.selected_atom();
        Some(TextShown { element: from.element, caret, boxes, style, atom })
    }

    /// Where the placeholder a box of the slide shown fills has its text.
    fn height_said(&self, text_box: &TextBox) -> Option<VerticalAlign> {
        let slide = self.presentation.slide(self.shown_slide()?)?;
        let layout = self.presentation.look_of(slide).layout;
        layout.placeholder(text_box.placeholder.as_deref()?)?.style.vertical
    }

    /// The caret in a shape with no words yet: no letter says where it is, so it is where the
    /// first one will be, in the middle (a box whose words start at its top left, there).
    fn caret_of_blank(&self, at: &Position) -> Option<Caret> {
        let kind = &self.presentation.element(at.element)?.kind;
        let (align, centered) = match kind {
            _ if !kind.is_blank() => return None,
            ElementKind::Shape(shape) => (shape.body.align.unwrap_or(VerticalAlign::Middle), true),
            ElementKind::Text(text_box) => {
                (text_box.body.align.or_else(|| self.height_said(text_box)).unwrap_or_default(), false)
            }
            _ => return None,
        };
        let rect = self.frame_of(at.element)?.rect;
        let height = BLANK_CARET.min(rect.height);
        let top = match align {
            VerticalAlign::Top => rect.y,
            VerticalAlign::Middle => rect.y + (rect.height - height) / 2.0,
            VerticalAlign::Bottom => rect.bottom() - height,
        };
        let x = if centered { rect.x + rect.width / 2.0 } else { rect.x };
        Some(Caret { page: 0, x, top, bottom: top + height })
    }

    /// The style set at this very caret, if one is (see [`OpenPresentation::restyle_caret`]).
    fn style_set(&self) -> Option<&CharStyle> {
        self.caret_style.as_ref().filter(|(caret, _)| *caret == self.selection).map(|(_, style)| style)
    }

    /// Forgets the style set at a caret when the selection is elsewhere now: coming back to that place does not set
    /// it again.
    pub(super) fn forget_caret_style(&mut self) {
        self.caret_style = self.caret_style.take().filter(|(caret, _)| *caret == self.selection);
    }

    /// The style a toolbar shows: the one set at this very caret, else that of the selection.
    fn shown_style(&self, from: &Position, to: &Position) -> CharStyle {
        self.style_set().cloned().unwrap_or_else(|| self.style_at(from, to))
    }

    /// The style letters typed at the selection take: that shown, but for a link or a foreign word that ends at the
    /// caret.
    fn typing_style(&self, from: &Position, to: &Position) -> CharStyle {
        match self.text_of(from).filter(|_| from == to && self.style_set().is_none()) {
            Some(text) => text.typing_style(from.offset),
            None => self.shown_style(from, to),
        }
    }

    /// Sets a style at a bare caret: nothing changes in the text, but the next letters
    /// typed there take it (Bold, then typing, types bold). A second change adds to the
    /// first (bold, then italic). Gives whether the selection was a bare caret.
    pub(super) fn restyle_caret(&mut self, change: &StyleChange) -> bool {
        let Selection::Text { from, to } = self.selection.clone() else { return false };
        if from != to {
            return false;
        }
        let style = self.typing_style(&from, &to).with(change);
        self.caret_style = Some((self.selection.clone(), style));
        true
    }

    /// The character style of a selection: that of its first letter, or the one typing
    /// takes at a bare caret.
    fn style_at(&self, from: &Position, to: &Position) -> CharStyle {
        let (first, last) = self.selection.text_range().unwrap_or((from.clone(), to.clone()));
        let Some(text) = self.text_of(&first) else { return CharStyle::default() };
        // `style_at` gives the style of the letter before an offset; with a stretch
        // selected, its first letter is the one after its start.
        let offset = if first == last { first.offset } else { (first.offset + 1).min(text.len()) };
        text.style_at(offset)
    }

    /// The text a place is in.
    pub(super) fn text_of(&self, at: &Position) -> Option<&Text> {
        self.presentation.element(at.element)?.kind.text(&at.part)
    }

    /// The texts of an element, in reading order.
    pub(super) fn parts_of(&self, element: ElementId) -> Vec<Part> {
        self.presentation.element(element).map(|found| found.kind.parts()).unwrap_or_default()
    }

    /// Types characters over the selection, in the style of the letter before.
    pub(super) fn type_text(&mut self, typed: &str) -> Result<bool, EditError> {
        let Selection::Text { from, to } = &self.selection else { return Ok(false) };
        if typed.is_empty() {
            return Ok(false);
        }
        let style = self.typing_style(from, to);
        let text = Text::from_inlines(vec![Inline::run(typed, style)]);
        self.run(Command::Insert(text))?;
        Ok(true)
    }

    /// The frame of an element on the slide shown, and that slide.
    fn frame_of(&self, element: ElementId) -> Option<Frame> {
        let slide = self.shown_slide()?;
        frames(&self.presentation, slide, None).into_iter().find(|frame| frame.element == element)
    }

    /// The slide the selection is on, if any.
    pub(super) fn shown_slide(&self) -> Option<SlideId> {
        match self.selection.container(&self.presentation) {
            Some(Container::Slide(slide)) => Some(slide),
            _ => None,
        }
    }

    /// The place in the text of an element nearest to a point of the page; `None` when
    /// the element has no text there. An element with no paragraph yet (an empty text
    /// box) has its caret at the start of its first; a picture, at the end of its
    /// caption (an empty caption is not on the page: it has no letters to hit).
    fn place_in(&mut self, element: ElementId, point: Point) -> Option<Position> {
        let frame = self.frame_of(element)?;
        let slide = self.shown_slide()?;
        let own = frame.unrotate(point);
        let found = self.view.letters(slide).and_then(|found| found.element(element)).and_then(|at| at.hit(own));
        let kind = &self.presentation.element(element)?.kind;
        let fallback = match kind {
            ElementKind::Picture(picture) => {
                Some(Position { element, part: Part::Caption, offset: picture.picture.caption.len() })
            }
            _ => (kind.is_blank() || kind.text(&Part::Paragraph(0)).is_some())
                .then(|| Position::paragraph(element, 0, 0)),
        };
        found.or(fallback)
    }

    /// The element a click at a point types in: the one whose text is selected, when the
    /// point is in its frame; else the frontmost element with text under the point
    /// (inside a group, the element itself, not the group).
    fn element_at(&mut self, point: Point) -> Option<ElementId> {
        let slide = self.shown_slide()?;
        let all = frames(&self.presentation, slide, None);
        if let Selection::Text { from, .. } = &self.selection {
            if all.iter().any(|frame| frame.element == from.element && frame.contains(point)) {
                return Some(from.element);
            }
        }
        let has_text = |id: ElementId| {
            self.presentation.element(id).is_some_and(|found| !found.kind.parts().is_empty() || found.kind.is_blank())
        };
        // The last drawn is in front; an element of a group comes after its group.
        all.iter().rev().find(|frame| frame.contains(point) && has_text(frame.element)).map(|frame| frame.element)
    }

    /// A press of the mouse: places the caret, selects a word or the whole text.
    fn click(&mut self, point: Point, extend: bool, count: u8) {
        let Some(element) = self.element_at(point) else { return };
        let Some(at) = self.place_in(element, point) else { return };
        let Some(text) = self.text_of(&at).cloned() else {
            self.selection = Selection::caret(at);
            return;
        };
        self.selection = match count {
            2 => {
                let (start, end) = word_around(&text, at.offset);
                Selection::Text { from: Position { offset: start, ..at.clone() }, to: Position { offset: end, ..at } }
            }
            3.. => Selection::Text {
                from: Position { offset: 0, ..at.clone() },
                to: Position { offset: text.len(), ..at },
            },
            _ => self.moved_to(at, extend),
        };
        // A click elsewhere ends a run of typing.
        self.typing = None;
    }

    /// The mouse moved with its button held: the selection grows to the point.
    fn drag(&mut self, point: Point) {
        let Selection::Text { from, .. } = &self.selection else { return };
        let element = from.element;
        if let Some(at) = self.place_in(element, point) {
            self.selection = self.moved_to(at, true);
        }
    }

    /// Selects the whole text the caret is in: every paragraph of a text box or a
    /// shape, or the cell or caption.
    fn select_all_text(&mut self) {
        let Selection::Text { to, .. } = &self.selection else { return };
        let to = to.clone();
        let parts = self.parts_of(to.element);
        let (first, last) = match to.part {
            Part::Paragraph(_) => (parts.first().cloned(), parts.last().cloned()),
            _ => (Some(to.part.clone()), Some(to.part.clone())),
        };
        let (Some(first), Some(last)) = (first, last) else { return };
        let end = self.presentation.element(to.element).and_then(|found| found.kind.text(&last)).map_or(0, Text::len);
        self.selection = Selection::Text {
            from: Position { element: to.element, part: first, offset: 0 },
            to: Position { element: to.element, part: last, offset: end },
        };
    }

    /// The selection the caret makes when it moves to a place: a caret there, or, with
    /// `extend`, the selection from where it started to there. A selection runs inside
    /// one text, or across the paragraphs of a box; it does not leave a cell.
    pub(super) fn moved_to(&self, at: Position, extend: bool) -> Selection {
        match (&self.selection, extend) {
            (Selection::Text { from, .. }, true) if from.element == at.element => {
                let paragraphs = matches!((&from.part, &at.part), (Part::Paragraph(_), Part::Paragraph(_)));
                if from.part == at.part || paragraphs {
                    Selection::Text { from: from.clone(), to: at }
                } else {
                    self.selection.clone()
                }
            }
            _ => Selection::caret(at),
        }
    }
}

/// Whether a command on `now` continues the run of typing that left `last` selected:
/// the same selection, or a stretch that ends at the caret it left (Backspace after
/// typing deletes the letter before the caret: one step of undo with the typing).
pub(super) fn follows(last: &Selection, now: &Selection) -> bool {
    if last == now {
        return true;
    }
    let (Selection::Text { from: caret, to: same }, Selection::Text { from, to }) = (last, now) else { return false };
    caret == same && (caret == from || caret == to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_beside_the_caret_typing_left_continues_the_typing() {
        let element = ElementId(1);
        let caret = Selection::caret(Position::paragraph(element, 0, 5));
        let before =
            Selection::Text { from: Position::paragraph(element, 0, 4), to: Position::paragraph(element, 0, 5) };
        assert!(follows(&caret, &caret));
        assert!(follows(&caret, &before));
        let elsewhere = Selection::caret(Position::paragraph(element, 0, 2));
        assert!(!follows(&caret, &elsewhere));
    }
}
