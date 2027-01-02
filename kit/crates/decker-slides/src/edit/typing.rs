//! Typing, deleting and character styles: commands inside the text of an element.
//!
//! Inside one text (a paragraph, a cell, a caption), typing and deleting are one
//! [`Operation::ReplaceText`] each, small and quick to undo. What changes the paragraphs
//! of a text box (Enter, joining two paragraphs, deleting across them) gives the element
//! its whole new body with one [`Operation::SetKind`]: undoing puts the old body back.

use decker_doc::Align;
use decker_text::{Inline, InlineKind, StyleChange, Text};

use super::{restyle, transaction, Change, EditError, Editor, Position, Selection};
use crate::cell;
use crate::element::{ElementId, ElementKind, Part};
use crate::operation::{Operation, OperationError};
use crate::presentation::Presentation;
use crate::text::{Paragraph, TextBody};

/// The text of a text box or a shape; `None` for other kinds.
pub(super) fn body(kind: &ElementKind) -> Option<&TextBody> {
    match kind {
        ElementKind::Text(text_box) => Some(&text_box.body),
        ElementKind::Shape(shape) => Some(&shape.body),
        _ => None,
    }
}

/// The content of a text box or a shape with another text; `None` for other kinds.
pub(super) fn with_body(kind: &ElementKind, body: TextBody) -> Option<ElementKind> {
    match kind {
        ElementKind::Text(text_box) => Some(ElementKind::Text(crate::TextBox { body, ..text_box.clone() })),
        ElementKind::Shape(shape) => Some(ElementKind::Shape(crate::Shape { body, ..shape.clone() })),
        _ => None,
    }
}

/// Every text of a content: its paragraphs, the cells of a table, a caption (see
/// [`ElementKind::parts`]).
pub(super) fn parts_of(kind: &ElementKind) -> Vec<Part> {
    kind.parts()
}

/// The paragraph a place is in.
pub(super) fn paragraph_of(at: &Position) -> Result<usize, EditError> {
    match at.part {
        Part::Paragraph(index) => Ok(index),
        _ => Err(EditError::NotParagraph(at.part.clone())),
    }
}

/// Deletes from a place of one paragraph to a place of the same or a later one: the
/// first keeps its start and takes the end of the last, those between go.
pub(super) fn delete_across(body: &mut TextBody, from: (usize, usize), to: (usize, usize)) -> Result<(), EditError> {
    let ((first, start), (last, end)) = (from, to);
    let length = body.paragraphs.len();
    if first > last || last >= length {
        return Err(OperationError::NoRank { index: last, length }.into());
    }
    let tail = {
        let text = &body.paragraphs[last].text;
        text.slice(end..text.len()).map_err(OperationError::from)?
    };
    let head = &mut body.paragraphs[first].text;
    let head_length = head.len();
    head.replace(start..head_length, tail).map_err(OperationError::from)?;
    // `drain` takes a range of items out of a list.
    body.paragraphs.drain(first + 1..=last);
    Ok(())
}

/// The stretches of text between two places of an element, one per text: in one text,
/// or each paragraph from the first to the last.
pub fn stretches(presentation: &Presentation, from: &Position, to: &Position) -> Vec<(Part, usize, usize)> {
    if from.part == to.part {
        return vec![(from.part.clone(), from.offset, to.offset)];
    }
    let (Part::Paragraph(first), Part::Paragraph(last)) = (&from.part, &to.part) else { return Vec::new() };
    let Some(element) = presentation.element(from.element) else { return Vec::new() };
    let mut found = Vec::new();
    for index in *first..=*last {
        let part = Part::Paragraph(index);
        let length = element.kind.text(&part).map_or(0, Text::len);
        let start = if index == *first { from.offset } else { 0 };
        let end = if index == *last { to.offset } else { length };
        found.push((part, start, end.min(length)));
    }
    found
}

impl Editor<'_> {
    /// The body of a text box or a shape, to change.
    pub(super) fn body_of(&self, element: ElementId) -> Result<TextBody, EditError> {
        let kind = &self.element(element)?.kind;
        body(kind).cloned().ok_or(EditError::Unfit("Select a text box or a shape first."))
    }

    /// The body of an element to write in: one with no paragraph gets its first, in the middle of a shape.
    pub(super) fn body_with_text(&self, element: ElementId) -> Result<TextBody, EditError> {
        let mut body = self.body_of(element)?;
        if body.paragraphs.is_empty() {
            let align = self.is_shape(element).then_some(Align::Center);
            body.paragraphs.push(Paragraph { align, ..Paragraph::default() });
        }
        Ok(body)
    }

    /// Whether an element is a shape.
    fn is_shape(&self, element: ElementId) -> bool {
        self.element(element).is_ok_and(|found| matches!(found.kind, ElementKind::Shape(_)))
    }

    /// The operation that gives a text box or a shape a new body.
    pub(super) fn set_body(&self, element: ElementId, new: TextBody) -> Result<Operation, EditError> {
        let kind = &self.element(element)?.kind;
        let kind = with_body(kind, new).ok_or(EditError::Unfit("Select a text box or a shape first."))?;
        Ok(Operation::SetKind { element, kind })
    }

    /// Types or pastes a text over the selection; the caret goes after it.
    ///
    /// A text box with no paragraph gets one, with the text; a shape too, in its middle, where
    /// everyone puts the words of a box or a circle.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the selection is not in a text; [`EditError::Operation`]
    /// when it is not inside its text.
    pub fn insert(&mut self, selection: &Selection, text: Text) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        let length = text.len();
        let element = from.element;
        let caret = Position { offset: from.offset + length, ..from.clone() };
        let in_one = from.part == to.part && self.element(element)?.kind.text(&from.part).is_some();
        let operation = if in_one {
            let (start, end) = (from.offset, to.offset);
            Operation::ReplaceText { element, part: from.part.clone(), start, end, with: text }
        } else {
            let mut body = self.body_with_text(element)?;
            let (first, last) = (paragraph_of(&from)?, paragraph_of(&to)?);
            delete_across(&mut body, (first, from.offset), (last, to.offset))?;
            let head = &mut body.paragraphs[first].text;
            head.replace(from.offset..from.offset, text).map_err(OperationError::from)?;
            self.set_body(element, body)?
        };
        self.commit(transaction("Typing", vec![operation]), Selection::caret(caret))
    }

    /// Deletes the text selected, joining the paragraphs it spans; the caret goes where
    /// it started. A caret deletes nothing: Backspace and Delete are a stretch of one
    /// place before or after it, which the session works out.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert`].
    pub fn delete_text(&mut self, selection: &Selection) -> Result<Change, EditError> {
        self.remove_text(selection, "Delete")
    }

    /// Deletes the text selected, under a name: "Delete", or "Cut".
    pub(super) fn remove_text(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        let element = from.element;
        let mut operations = Vec::new();
        if from.part == to.part && from.offset != to.offset {
            let (part, start, end) = (from.part.clone(), from.offset, to.offset);
            operations.push(Operation::ReplaceText { element, part, start, end, with: Text::new() });
        } else if from.part != to.part {
            let mut body = self.body_of(element)?;
            delete_across(&mut body, (paragraph_of(&from)?, from.offset), (paragraph_of(&to)?, to.offset))?;
            operations.push(self.set_body(element, body)?);
        }
        self.commit(transaction(name, operations), Selection::caret(from))
    }

    /// Splits the paragraph at the caret in two: the Enter key. What was selected goes
    /// first. The new paragraph has the alignment, bullet, size and font of the first
    /// (in a numbered list, the next number), and gets the caret. Enter in an empty bulleted paragraph takes its bullet away
    /// instead, as a word processor leaves a list. In a cell it starts a line, in the list the line before it is in.
    ///
    /// # Errors
    ///
    /// [`EditError::NotParagraph`] in a caption, which has one paragraph.
    pub fn split(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        if from.part == to.part && matches!(from.part, Part::Cell { .. }) {
            return self.break_cell(&from, &to);
        }
        let (first, last) = (paragraph_of(&from)?, paragraph_of(&to)?);
        let mut body = self.body_of(from.element)?;
        if body.paragraphs.is_empty() && first == 0 {
            body.paragraphs.push(Paragraph::default());
        }
        delete_across(&mut body, (first, from.offset), (last, to.offset))?;
        let paragraph = &mut body.paragraphs[first];
        let caret = if paragraph.text.is_empty() && paragraph.bullet.is_some() {
            paragraph.set_bullet(None);
            from.clone()
        } else {
            let length = paragraph.text.len();
            let tail = paragraph.text.replace(from.offset..length, Text::new()).map_err(OperationError::from)?;
            let new = Paragraph { text: tail, start: None, click: None, ..paragraph.clone() };
            body.paragraphs.insert(first + 1, new);
            Position::paragraph(from.element, first + 1, 0)
        };
        let operation = self.set_body(from.element, body)?;
        self.commit(transaction("New paragraph", vec![operation]), Selection::caret(caret))
    }

    /// Starts a line in a cell, in the place of what is selected.
    fn break_cell(&mut self, from: &Position, to: &Position) -> Result<Change, EditError> {
        let refused = || EditError::NotParagraph(from.part.clone());
        let text = self.element(from.element)?.kind.text(&from.part).ok_or_else(refused)?;
        let lines = cell::lines(text);
        let rank = lines.iter().rposition(|line| line.range.start <= from.offset).unwrap_or(0);
        let last = lines.iter().rposition(|line| line.range.start <= to.offset).unwrap_or(0);
        let line = lines.get(rank).cloned().ok_or_else(refused)?;
        let after_sign = |point: &cell::Point| from.offset >= line.range.start + point.before;
        let replace = |range: std::ops::Range<usize>, with: Text| Operation::ReplaceText {
            element: from.element,
            part: from.part.clone(),
            start: range.start,
            end: range.end,
            with,
        };
        let at = |offset: usize| Selection::caret(Position { offset, ..from.clone() });
        let Some(point) = line.point.clone().filter(after_sign) else {
            let operation =
                replace(from.offset..to.offset, Text::from_inlines(vec![Inline::new(InlineKind::LineBreak)]));
            return self.commit(transaction("New paragraph", vec![operation]), at(from.offset + 1));
        };
        if from.offset == to.offset && line.range.len() == point.before {
            // Enter on an empty point leaves the list.
            let start = line.range.start;
            return self.commit(transaction("New paragraph", vec![replace(line.range, Text::new())]), at(start));
        }
        let next = point.following();
        let mut operations: Vec<Operation> = cell::recount(&lines, last, &next)
            .into_iter()
            .map(|(range, with)| replace(range, Text::plain(&with)))
            .collect();
        let mut with = Text::from_inlines(vec![Inline::new(InlineKind::LineBreak)]);
        with.append(Text::plain(&next.written()));
        operations.push(replace(from.offset..to.offset, with));
        self.commit(transaction("New paragraph", operations), at(from.offset + 1 + next.before))
    }

    /// Backspace at the start of a paragraph: a bulleted paragraph first comes out one
    /// level (and out of the list at the first); another is joined to the paragraph
    /// before it, the caret where they meet. With text selected, deletes it.
    ///
    /// # Errors
    ///
    /// [`EditError::NothingToJoin`] in the first paragraph, [`EditError::NotParagraph`]
    /// in a cell or a caption.
    pub fn join_backward(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        if from != to {
            return self.delete_text(selection);
        }
        let index = paragraph_of(&from)?;
        let mut body = self.body_of(from.element)?;
        let bullet = body.paragraphs.get(index).and_then(|paragraph| paragraph.bullet);
        let caret = match bullet {
            Some(level) => {
                body.paragraphs[index].set_bullet(level.checked_sub(1));
                from.clone()
            }
            None if index == 0 || index >= body.paragraphs.len() => return Err(EditError::NothingToJoin(from.element)),
            None => {
                let joining = body.paragraphs.remove(index);
                let before = &mut body.paragraphs[index - 1].text;
                let meeting = before.len();
                before.append(joining.text);
                Position::paragraph(from.element, index - 1, meeting)
            }
        };
        let operation = self.set_body(from.element, body)?;
        self.commit(transaction("Delete", vec![operation]), Selection::caret(caret))
    }

    /// Delete at the end of a paragraph: the next one is joined to it; the caret stays.
    /// With text selected, deletes it.
    ///
    /// # Errors
    ///
    /// [`EditError::NothingToJoin`] in the last paragraph, [`EditError::NotParagraph`] in
    /// a cell or a caption.
    pub fn join_forward(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        if from != to {
            return self.delete_text(selection);
        }
        let index = paragraph_of(&from)?;
        let mut body = self.body_of(from.element)?;
        if index + 1 >= body.paragraphs.len() {
            return Err(EditError::NothingToJoin(from.element));
        }
        let joining = body.paragraphs.remove(index + 1);
        body.paragraphs[index].text.append(joining.text);
        let operation = self.set_body(from.element, body)?;
        self.commit(transaction("Delete", vec![operation]), Selection::caret(from))
    }

    /// Changes the character style of the text selected: bold, a color, a link… With
    /// elements selected, of all their text. The selection stays.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when neither text nor elements are selected.
    pub fn restyle(&mut self, selection: &Selection, change: &StyleChange) -> Result<Change, EditError> {
        let mut targets: Vec<(ElementId, Part, usize, usize)> = Vec::new();
        if let Selection::Text { .. } = selection {
            let (from, to) = selection.text_range()?;
            for (part, start, end) in stretches(self.presentation, &from, &to) {
                targets.push((from.element, part, start, end));
            }
        } else {
            for id in selection.element_ids() {
                let kind = &self.element(id)?.kind;
                for part in parts_of(kind) {
                    let length = kind.text(&part).map_or(0, Text::len);
                    targets.push((id, part, 0, length));
                }
            }
        }
        if targets.is_empty() && !matches!(selection, Selection::Text { .. }) {
            return Err(EditError::Unfit("Select text or an element first."));
        }
        targets.retain(|(_, _, start, end)| start < end);
        // Of its first letter: words bold in part become all bold or all plain.
        let first = targets.first().and_then(|(element, part, start, _)| {
            Some(self.presentation.element(*element)?.kind.text(part)?.style_at(start + 1))
        });
        let change = change.settled(&first.unwrap_or_default());
        let mut operations = Vec::new();
        for (element, part, start, end) in targets {
            operations.extend(restyle(self.presentation, element, &part, start, end, &change)?.operations);
        }
        self.commit(transaction("Format", operations), selection.clone())
    }
}
