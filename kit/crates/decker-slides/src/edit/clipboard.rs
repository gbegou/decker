//! Copy, cut and paste: of slides, of elements, of text.
//!
//! What is copied is a [`Clipboard`]: a value that holds copies of what was selected and
//! turns into JSON, so that a session can put it on the system's clipboard and read it
//! back in another window, or another presentation. Copying changes nothing, so it is
//! not a command: [`Clipboard::copy`] reads the presentation. Cutting is a copy and then
//! the command [`super::Command::Cut`], which removes what is selected as Delete does.
//! Pasting is the command [`super::Command::Paste`]: what is pasted gets new ids, and
//! is selected after.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::elements::COPY_OFFSET;
use super::slides::refresh;
use super::typing::{delete_across, paragraph_of, stretches};
use super::{outermost, transaction, Change, EditError, Editor, NewElement, Position, Selection};
use crate::element::{Element, ElementKind, Part};
use crate::geometry::Rect;
use crate::kinds::TextBox;
use crate::operation::{Operation, OperationError};
use crate::presentation::Presentation;
use crate::slide::{Slide, SlideId};
use crate::text::{Paragraph, TextBody};

/// How many times a pasted element is moved on when it would cover an element of the
/// same rectangle: pasting again and again makes a staircase, up to this many steps.
const MOST_STEPS: usize = 10;

/// What was copied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Clipboard {
    /// Slides, in their order, with their elements and notes. They name their layouts;
    /// pasted where no layout has the name, they are drawn without one.
    Slides(Vec<Slide>),
    /// Elements, in their order from back to front. Their rectangles are in points of the
    /// slide, even for elements copied out of a group.
    Elements(Vec<Element>),
    /// Paragraphs of text, with their alignment and bullet. Text copied from a cell or a
    /// caption is one paragraph, with nothing of its own.
    Text(Vec<Paragraph>),
}

impl Clipboard {
    /// A copy of what is selected.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when nothing, or a caret only, is selected.
    pub fn copy(presentation: &Presentation, selection: &Selection) -> Result<Clipboard, EditError> {
        match selection {
            Selection::Nothing => Err(EditError::Unfit("something to be selected")),
            Selection::Slides(ids) => {
                let chosen = presentation.slides().iter().filter(|slide| ids.contains(&slide.id));
                let slides: Vec<Slide> = chosen.cloned().collect();
                if slides.is_empty() {
                    return Err(EditError::Unfit("slides to be selected"));
                }
                Ok(Clipboard::Slides(slides))
            }
            Selection::Elements { elements, .. } => {
                let mut copies = Vec::new();
                for id in outermost(presentation, elements) {
                    let mut copy = presentation.element(id).ok_or(EditError::NoElement(id))?.clone();
                    copy.attrs.rect = presentation.rect_on_slide(id).unwrap_or(copy.attrs.rect);
                    copies.push(copy);
                }
                if copies.is_empty() {
                    return Err(EditError::Unfit("elements to be selected"));
                }
                Ok(Clipboard::Elements(copies))
            }
            Selection::Text { .. } => copy_text(presentation, selection),
        }
    }

    /// What was copied as plain text, for other programs: the text, or the text of the
    /// elements, or the titles of the slides, one per line.
    pub fn to_plain(&self) -> String {
        let lines: Vec<String> = match self {
            Clipboard::Slides(slides) => slides.iter().map(Slide::title).collect(),
            Clipboard::Elements(elements) => elements.iter().filter_map(element_text).collect(),
            Clipboard::Text(paragraphs) => paragraphs.iter().map(|paragraph| paragraph.text.to_plain()).collect(),
        };
        lines.join("\n")
    }
}

/// The text of an element that has paragraphs, for [`Clipboard::to_plain`].
fn element_text(element: &Element) -> Option<String> {
    super::typing::body(&element.kind).map(TextBody::to_plain)
}

/// A copy of the text selected, paragraph by paragraph.
fn copy_text(presentation: &Presentation, selection: &Selection) -> Result<Clipboard, EditError> {
    let (from, to) = selection.text_range()?;
    if from == to {
        return Err(EditError::Unfit("text to be selected"));
    }
    let element = presentation.element(from.element).ok_or(EditError::NoElement(from.element))?;
    let body = super::typing::body(&element.kind);
    let mut paragraphs = Vec::new();
    for (part, start, end) in stretches(presentation, &from, &to) {
        let missing = || OperationError::NoPart { element: element.id, part: part.clone() };
        let text = element.kind.text(&part).ok_or_else(missing)?;
        let text = text.slice(start..end).map_err(OperationError::from)?;
        // A paragraph keeps its alignment and bullet; a cell or a caption has none.
        let own = match (&part, body) {
            (Part::Paragraph(index), Some(body)) => body.paragraphs.get(*index).cloned().unwrap_or_default(),
            _ => Paragraph::default(),
        };
        paragraphs.push(Paragraph { text, ..own });
    }
    Ok(Clipboard::Text(paragraphs))
}

/// Paragraphs as one text, with a line break between two: for a text that has one
/// paragraph only (a cell, a caption).
fn joined(paragraphs: &[Paragraph]) -> Text {
    let mut text = Text::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        if index > 0 {
            text.append(Text::plain("\n"));
        }
        text.append(paragraph.text.clone());
    }
    text
}

impl Editor<'_> {
    /// Copies what is selected and takes it away: one step of undo, named "Cut". The
    /// clipboard and the change are given back together.
    ///
    /// # Errors
    ///
    /// As [`Clipboard::copy`].
    pub fn cut(&mut self, selection: &Selection) -> Result<(Clipboard, Change), EditError> {
        let clipboard = Clipboard::copy(self.presentation, selection)?;
        let change = self.remove(selection, "Cut")?;
        Ok((clipboard, change))
    }

    /// Takes what is selected away, under a name ("Delete", "Cut"): the slides, the
    /// elements, or the text selected.
    pub(super) fn remove(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        match selection {
            Selection::Slides(_) => self.remove_slides(selection, name),
            Selection::Elements { .. } => self.remove_elements(selection, name),
            Selection::Text { .. } => self.remove_text(selection, name),
            Selection::Nothing => Err(EditError::Unfit("something to be selected")),
        }
    }

    /// Pastes what was copied: slides after those selected, elements on the slide shown,
    /// text in place of the text selected (or as a new text box when no text is
    /// selected). What is pasted is selected after.
    ///
    /// # Errors
    ///
    /// [`EditError::EmptyClipboard`] when the clipboard holds nothing,
    /// [`EditError::Unfit`] when nothing is shown to paste into.
    pub fn paste(&mut self, selection: &Selection, clipboard: Clipboard) -> Result<Change, EditError> {
        match clipboard {
            Clipboard::Slides(slides) if !slides.is_empty() => self.paste_slides(selection, slides),
            Clipboard::Elements(elements) if !elements.is_empty() => self.paste_elements(selection, elements),
            Clipboard::Text(paragraphs) if !paragraphs.is_empty() => match selection {
                Selection::Text { .. } => self.paste_text(selection, paragraphs),
                _ => {
                    let body = TextBody { paragraphs, ..TextBody::default() };
                    let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
                    self.insert_element(selection, NewElement::Kind(Box::new(kind)), None)
                }
            },
            _ => Err(EditError::EmptyClipboard),
        }
    }

    /// Pastes slides after those selected, or at the end.
    fn paste_slides(&mut self, selection: &Selection, slides: Vec<Slide>) -> Result<Change, EditError> {
        let chosen = selection.slides(self.presentation);
        let ranks = chosen.iter().filter_map(|id| self.presentation.slide_index(*id));
        let index = ranks.max().map_or(self.presentation.slides().len(), |rank| rank + 1);
        let mut operations = Vec::new();
        let mut ids = Vec::new();
        for (offset, mut slide) in slides.into_iter().enumerate() {
            slide.id = SlideId(self.presentation.fresh_id());
            refresh(self.presentation, &mut slide.elements);
            ids.push(slide.id);
            operations.push(Operation::InsertSlide { index: index + offset, slide });
        }
        self.commit(transaction("Paste", operations), Selection::Slides(ids))
    }

    /// Pastes elements in front of the others of the slide shown. Pasted where they
    /// would cover elements of the same rectangles (pasted twice, or where they were
    /// copied), they move a little to the right and down.
    fn paste_elements(&mut self, selection: &Selection, mut elements: Vec<Element>) -> Result<Change, EditError> {
        let container = selection.container(self.presentation).ok_or(EditError::Unfit("a slide to be shown"))?;
        let there: Vec<Rect> =
            self.presentation.elements(&container).unwrap_or_default().iter().map(|own| own.attrs.rect).collect();
        let mut steps = 0;
        while steps < MOST_STEPS && elements.first().is_some_and(|first| there.contains(&first.attrs.rect)) {
            for element in &mut elements {
                element.attrs.rect.x += COPY_OFFSET;
                element.attrs.rect.y += COPY_OFFSET;
            }
            steps += 1;
        }
        refresh(self.presentation, &mut elements);
        let index = there.len();
        let ids = elements.iter().map(|element| element.id).collect();
        let operations = elements
            .into_iter()
            .enumerate()
            .map(|(offset, element)| Operation::InsertElement {
                container: container.clone(),
                index: index + offset,
                element,
            })
            .collect();
        self.commit(transaction("Paste", operations), Selection::elements(container, ids))
    }

    /// Pastes paragraphs in place of the text selected. In a paragraph of a text box,
    /// they stay paragraphs: the first is joined to the text before the selection, the
    /// last to the text after it. In a cell or a caption they become one text.
    fn paste_text(&mut self, selection: &Selection, paragraphs: Vec<Paragraph>) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        let in_paragraphs = matches!(from.part, Part::Paragraph(_)) && self.body_of(from.element).is_ok();
        if paragraphs.len() == 1 || !in_paragraphs {
            let mut change = self.insert(selection, joined(&paragraphs))?;
            change.done.name = "Paste".to_string();
            change.undo.name = "Paste".to_string();
            return Ok(change);
        }
        let (first, last) = (paragraph_of(&from)?, paragraph_of(&to)?);
        let mut body = self.body_of(from.element)?;
        if body.paragraphs.is_empty() {
            body.paragraphs.push(Paragraph::default());
        }
        delete_across(&mut body, (first, from.offset), (last, to.offset))?;
        // The paragraph is cut at the selection: the pasted ones go between its halves.
        let current = &mut body.paragraphs[first];
        let length = current.text.len();
        let tail = current.text.replace(from.offset..length, Text::new()).map_err(OperationError::from)?;
        let count = paragraphs.len();
        let mut pasted = paragraphs.into_iter();
        if let Some(head) = pasted.next() {
            current.text.append(head.text);
        }
        let mut rest: Vec<Paragraph> = pasted.collect();
        let mut caret = Position::paragraph(from.element, first + count - 1, 0);
        if let Some(end) = rest.last_mut() {
            caret.offset = end.text.len();
            end.text.append(tail);
        }
        // `splice` puts the pasted paragraphs in the empty range after the first.
        body.paragraphs.splice(first + 1..first + 1, rest);
        let operation = self.set_body(from.element, body)?;
        self.commit(transaction("Paste", vec![operation]), Selection::caret(caret))
    }
}
