//! What belongs to paragraphs of a text box or a shape: alignment, bullet, size, font.
//!
//! These change the paragraphs the selection touches (all of them when elements are
//! selected), with one [`Operation::SetKind`] per element.

use decker_doc::Align;
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::typing::{body, with_body};
use super::{transaction, Change, EditError, Editor, Position, Selection};
use crate::cell::{self, Point, Sign};
use crate::element::{ElementId, Part};
use crate::operation::Operation;
use crate::text::Paragraph;

/// The deepest a bullet can be nested, from 0.
const DEEPEST_BULLET: u8 = 8;

/// One change to paragraphs: what a button of the paragraph toolbar does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ParagraphChange {
    /// How the lines are aligned; `None` as the placeholder says.
    Align(Option<Align>),
    /// The bullet: `None` for none, `Some(0)` for a first level.
    Bullet(Option<u8>),
    /// How it is numbered (`1.`, `a)`): `None` for a bullet. A paragraph outside a list comes into one.
    Numbers(Option<String>),
    /// The number the count starts again at; `None` to count on.
    Start(Option<u32>),
    /// The sign before it, `None` for that of its level. A paragraph outside a list comes into one.
    Mark(Option<String>),
    /// Whether it is written from the right to the left; `None` as its first letter says.
    Direction(Option<bool>),
    /// The space above it, in points; `None` as the placeholder says.
    SpaceBefore(Option<f64>),
    /// The space under it, in points; `None` as the placeholder says.
    SpaceAfter(Option<f64>),
    /// How far the lines are from one another, 1 for the usual distance; `None` as the placeholder says.
    LineSpacing(Option<f64>),
    /// The size of the characters, in points; `None` for the theme's.
    Size(Option<f64>),
    /// The font; `None` for the theme's.
    Font(Option<String>),
}

impl ParagraphChange {
    /// Makes the change to a paragraph.
    fn make(&self, paragraph: &mut Paragraph) {
        match self {
            ParagraphChange::Align(align) => paragraph.align = *align,
            ParagraphChange::Bullet(bullet) => paragraph.set_bullet(*bullet),
            ParagraphChange::Numbers(numbers) => {
                paragraph.numbers.clone_from(numbers);
                if numbers.is_some() {
                    paragraph.bullet = paragraph.bullet.or(Some(0));
                }
            }
            ParagraphChange::Mark(mark) => {
                paragraph.mark.clone_from(mark);
                if mark.is_some() {
                    paragraph.bullet = paragraph.bullet.or(Some(0));
                }
            }
            ParagraphChange::Direction(rtl) => paragraph.rtl = *rtl,
            ParagraphChange::Start(start) => paragraph.start = *start,
            ParagraphChange::SpaceBefore(space) => paragraph.space_before = *space,
            ParagraphChange::SpaceAfter(space) => paragraph.space_after = *space,
            ParagraphChange::LineSpacing(spacing) => paragraph.line_spacing = *spacing,
            ParagraphChange::Size(size) => paragraph.size = *size,
            ParagraphChange::Font(font) => paragraph.font.clone_from(font),
        }
    }
}

impl Editor<'_> {
    /// The paragraphs a selection touches, by element: from the first to the last of a
    /// selection in a text, all those of the elements selected (that have paragraphs).
    fn paragraphs_touched(&self, selection: &Selection) -> Result<Vec<(ElementId, Vec<usize>)>, EditError> {
        if let Selection::Text { .. } = selection {
            let (from, to) = selection.text_range()?;
            let (Part::Paragraph(first), Part::Paragraph(last)) = (&from.part, &to.part) else {
                return Err(EditError::NotParagraph(from.part));
            };
            return Ok(vec![(from.element, (*first..=*last).collect())]);
        }
        let mut touched = Vec::new();
        for id in selection.element_ids() {
            if let Some(body) = body(&self.element(id)?.kind) {
                touched.push((id, (0..body.paragraphs.len()).collect()));
            }
        }
        if touched.is_empty() {
            return Err(EditError::Unfit("Select text, a text box or a shape first."));
        }
        Ok(touched)
    }

    /// Changes the paragraphs touched with `change`, each element in one operation,
    /// under a name.
    ///
    /// `impl Fn(&mut Paragraph)` is "any function or closure that changes a paragraph";
    /// unlike `FnOnce` (see `tables.rs`), it can be called many times, once a paragraph.
    fn change_paragraphs(
        &mut self,
        selection: &Selection,
        name: &str,
        change: impl Fn(&mut Paragraph),
    ) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for (id, indices) in self.paragraphs_touched(selection)? {
            let kind = &self.element(id)?.kind;
            let Some(mut new) = body(kind).cloned() else { continue };
            for index in indices {
                // A caret in a box that has no paragraph yet touches none.
                if let Some(paragraph) = new.paragraphs.get_mut(index) {
                    change(paragraph);
                }
            }
            if Some(&new) != body(kind) {
                let kind = with_body(kind, new).ok_or(EditError::Unfit("Select a text box or a shape first."))?;
                operations.push(Operation::SetKind { element: id, kind });
            }
        }
        self.commit(transaction(name, operations), selection.clone())
    }

    /// Changes the alignment, bullet, size or font of the paragraphs selected (of all
    /// the paragraphs of the elements selected). The selection stays.
    ///
    /// # Errors
    ///
    /// [`EditError::NotParagraph`] in a cell or a caption; [`EditError::Unfit`] when
    /// nothing with paragraphs is selected.
    pub fn format_paragraphs(&mut self, selection: &Selection, change: &ParagraphChange) -> Result<Change, EditError> {
        if let Selection::Text { from, .. } = selection {
            if matches!(from.part, Part::Cell { .. }) {
                return self.list_in_cell(selection, change);
            }
        }
        self.change_paragraphs(selection, "Format paragraph", |paragraph| change.make(paragraph))
    }

    /// Makes the lines of a cell that are selected points of a list, or no points: the sign or the number is in
    /// their text (see [`crate::cell`]).
    fn list_in_cell(&mut self, selection: &Selection, change: &ParagraphChange) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        let refused = || EditError::NotParagraph(from.part.clone());
        let text = self.element(from.element)?.kind.text(&from.part).ok_or_else(refused)?;
        let lines = cell::lines(text);
        let rank_of = |at: usize| lines.iter().rposition(|line| line.range.start <= at).unwrap_or(0);
        let ranks = rank_of(from.offset)..rank_of(to.offset) + 1;
        let level = |own: Option<&Point>| own.map_or(0, |own| own.level);
        let edits = cell::listed(&lines, ranks, |own, rank| match change {
            ParagraphChange::Bullet(level) => level.map(Point::usual),
            ParagraphChange::Numbers(Some(way)) => Some(Point::new(level(own), Sign::Number(way.clone(), rank + 1))),
            ParagraphChange::Numbers(None) => own.map(|own| Point::usual(own.level)),
            ParagraphChange::Mark(Some(mark)) => {
                mark.chars().next().map(|mark| Point::new(level(own), Sign::Mark(mark)))
            }
            _ => own.cloned(),
        });
        let listable =
            matches!(change, ParagraphChange::Bullet(_) | ParagraphChange::Numbers(_) | ParagraphChange::Mark(Some(_)));
        if !listable {
            return Err(refused());
        }
        self.edit_cell("Format paragraph", selection, edits)
    }

    /// Makes the edits of the text of a cell, from the last to the first. The selection goes along with its text.
    pub(super) fn edit_cell(
        &mut self,
        name: &str,
        selection: &Selection,
        edits: Vec<cell::Edit>,
    ) -> Result<Change, EditError> {
        let (from, to) = selection.text_range()?;
        // What is before a point pushes its words; a place inside it goes after it.
        let along = |offset: usize| {
            edits.iter().rev().take_while(|(range, _)| range.start <= offset).fold(offset, |now, (range, with)| {
                let with = with.chars().count();
                if offset < range.end {
                    now - offset + range.start + with
                } else {
                    now + with - range.len()
                }
            })
        };
        let after = Selection::Text {
            from: Position { offset: along(from.offset), ..from.clone() },
            to: Position { offset: along(to.offset), ..to },
        };
        let operation = |(range, with): (std::ops::Range<usize>, String)| Operation::ReplaceText {
            element: from.element,
            part: from.part.clone(),
            start: range.start,
            end: range.end,
            with: Text::plain(&with),
        };
        let operations = edits.into_iter().map(operation).collect();
        self.commit(transaction(name, operations), after)
    }

    /// Tab and Shift+Tab on bulleted paragraphs: one level deeper, or one back. A
    /// paragraph without a bullet, or at the first level going back, stays as it is.
    ///
    /// # Errors
    ///
    /// As [`Editor::format_paragraphs`].
    pub fn indent(&mut self, selection: &Selection, deeper: bool) -> Result<Change, EditError> {
        let name = if deeper { "Indent" } else { "Outdent" };
        self.change_paragraphs(selection, name, |paragraph| {
            paragraph.bullet =
                paragraph.bullet.map(
                    |level| {
                        if deeper {
                            (level + 1).min(DEEPEST_BULLET)
                        } else {
                            level.saturating_sub(1)
                        }
                    },
                );
        })
    }
}
