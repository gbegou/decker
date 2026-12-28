//! The format painter: the style of one element given to others ("Copy style", then
//! "Paste style"). The style is what can be shared between kinds: the fill, the outline,
//! where the text sits, and the alignment, size and font of the paragraphs; for a
//! formula its size and color, for a table the size of its text and its rules. What an
//! element is (its text, its file, its source) never changes.
//!
//! Also here, as they are also given to several elements at once: locking and hiding.

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{ElementId, ElementKind};
use crate::operation::Operation;
use crate::text::TextBody;

/// The style a source element gives, whatever its kind; `None` where it has none of it.
#[derive(Default)]
struct CopiedStyle {
    /// Its fill: `Some(None)` is "no fill".
    fill: Option<Option<decker_text::Paint>>,
    /// Its outline: `Some(None)` is "no outline".
    stroke: Option<Option<crate::style::Stroke>>,
    /// Its text: where it sits, and its first paragraph for the alignment, size and font.
    body: Option<TextBody>,
    /// The size of its text, for formulas, tables and outlines.
    size: Option<Option<f64>>,
    /// The color of a formula or an outline.
    color: Option<Option<decker_text::Paint>>,
}

/// What an element of any kind gives to the format painter.
fn copied_style(kind: &ElementKind) -> CopiedStyle {
    match kind {
        ElementKind::Text(text_box) => CopiedStyle {
            fill: Some(text_box.fill),
            stroke: Some(text_box.stroke),
            body: Some(text_box.body.clone()),
            ..CopiedStyle::default()
        },
        ElementKind::Shape(shape) => CopiedStyle {
            fill: Some(shape.fill),
            stroke: Some(shape.stroke),
            body: Some(shape.body.clone()),
            ..CopiedStyle::default()
        },
        ElementKind::Table(table) => {
            CopiedStyle { stroke: Some(table.stroke), size: Some(table.size), ..CopiedStyle::default() }
        }
        ElementKind::Formula(formula) => {
            CopiedStyle { size: Some(formula.size), color: Some(formula.color), ..CopiedStyle::default() }
        }
        ElementKind::Outline(outline) => {
            CopiedStyle { size: Some(outline.size), color: Some(outline.color), ..CopiedStyle::default() }
        }
        _ => CopiedStyle::default(),
    }
}

/// A body given the style of another: where the text sits, and the alignment, spacing, size and
/// font of its first paragraph on every paragraph.
fn painted_body(body: &mut TextBody, from: &TextBody) {
    body.align = from.align;
    if let Some(first) = from.paragraphs.first() {
        for paragraph in &mut body.paragraphs {
            paragraph.align = first.align;
            paragraph.size = first.size;
            paragraph.space_before = first.space_before;
            paragraph.space_after = first.space_after;
            paragraph.line_spacing = first.line_spacing;
            paragraph.font.clone_from(&first.font);
        }
    }
}

/// An element's content given a style; what the style does not have stays.
fn painted(kind: &ElementKind, copied: &CopiedStyle) -> ElementKind {
    let mut kind = kind.clone();
    match &mut kind {
        ElementKind::Text(text_box) => {
            text_box.fill = copied.fill.unwrap_or(text_box.fill);
            text_box.stroke = copied.stroke.unwrap_or(text_box.stroke);
            if let Some(body) = &copied.body {
                painted_body(&mut text_box.body, body);
            }
        }
        ElementKind::Shape(shape) => {
            shape.fill = copied.fill.unwrap_or(shape.fill);
            shape.stroke = copied.stroke.unwrap_or(shape.stroke);
            if let Some(body) = &copied.body {
                painted_body(&mut shape.body, body);
            }
        }
        ElementKind::Table(table) => {
            table.stroke = copied.stroke.unwrap_or(table.stroke);
            table.size = copied.size.unwrap_or(table.size);
        }
        ElementKind::Formula(formula) => {
            formula.size = copied.size.unwrap_or(formula.size);
            formula.color = copied.color.unwrap_or(formula.color);
        }
        ElementKind::Outline(outline) => {
            outline.size = copied.size.unwrap_or(outline.size);
            outline.color = copied.color.unwrap_or(outline.color);
        }
        _ => {}
    }
    kind
}

impl Editor<'_> {
    /// Gives the elements selected the style of another element (see the top of this
    /// module): one step, whatever their number.
    ///
    /// # Errors
    ///
    /// [`EditError::NoElement`] for an unknown element, [`EditError::Unfit`] when no
    /// element is selected.
    pub fn paste_style(&mut self, selection: &Selection, from: ElementId) -> Result<Change, EditError> {
        let copied = copied_style(&self.element(from)?.kind);
        let ids = selection.element_ids();
        if ids.is_empty() {
            return Err(EditError::Unfit("Select an element first."));
        }
        let mut operations = Vec::new();
        for id in ids {
            let element = self.element(id)?;
            let kind = painted(&element.kind, &copied);
            if kind != element.kind {
                operations.push(Operation::SetKind { element: id, kind });
            }
        }
        self.commit(transaction("Paste style", operations), selection.clone())
    }
}

impl Editor<'_> {
    /// Locks or unlocks the elements selected: a locked element stays where it is on the
    /// canvas (see [`crate::ElementAttrs::locked`]). One step.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn set_locked(&mut self, selection: &Selection, locked: bool) -> Result<Change, EditError> {
        self.set_flag(selection, if locked { "Lock" } else { "Unlock" }, |attrs| attrs.locked = locked)
    }

    /// Hides or shows the elements selected: a hidden element is left out of the pages
    /// (see [`crate::ElementAttrs::hidden`]). One step.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn set_hidden(&mut self, selection: &Selection, hidden: bool) -> Result<Change, EditError> {
        self.set_flag(selection, if hidden { "Hide" } else { "Show" }, |attrs| attrs.hidden = hidden)
    }

    /// Changes an attribute of each element selected, as one step named `name`.
    fn set_flag(
        &mut self,
        selection: &Selection,
        name: &str,
        change: impl Fn(&mut crate::element::ElementAttrs),
    ) -> Result<Change, EditError> {
        let ids = selection.element_ids();
        if ids.is_empty() {
            return Err(EditError::Unfit("Select an element first."));
        }
        let mut operations = Vec::new();
        for id in ids {
            let mut attrs = self.element(id)?.attrs.clone();
            change(&mut attrs);
            operations.push(Operation::SetElementAttrs { element: id, attrs });
        }
        self.commit(transaction(name, operations), selection.clone())
    }
}
