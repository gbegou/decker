//! What belongs to paragraphs of a text box or a shape: alignment, bullet, size, font.
//!
//! These change the paragraphs the selection touches (all of them when elements are
//! selected), with one [`Operation::SetKind`] per element.

use decker_doc::Align;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::typing::{body, with_body};
use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{ElementId, Part};
use crate::operation::Operation;
use crate::text::Paragraph;

/// The deepest a bullet can be nested, from 0.
const DEEPEST_BULLET: u8 = 8;

/// One change to paragraphs: what a button of the paragraph toolbar does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ParagraphChange {
    /// How the lines are aligned.
    Align(Align),
    /// The bullet: `None` for none, `Some(0)` for a first level.
    Bullet(Option<u8>),
    /// How it is numbered (`1.`, `a)`): `None` for a bullet. A paragraph outside a list comes into one.
    Numbers(Option<String>),
    /// The number the count starts again at; `None` to count on.
    Start(Option<u32>),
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
            ParagraphChange::Start(start) => paragraph.start = *start,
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
        self.change_paragraphs(selection, "Format paragraph", |paragraph| change.make(paragraph))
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
