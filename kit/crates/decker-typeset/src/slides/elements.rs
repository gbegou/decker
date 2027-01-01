//! One element: where it is on the page, how it looks at a click, and groups.
//!
//! Every element is written the same way, whatever its kind:
//! `slides.element(x:, y:, width:, height:, rotation:, [what it is])`, in a region of the
//! source that remembers which element it is (so that an error Typst finds there sets
//! that element aside). What it is depends on its kind (`text.rs`, `kinds.rs`). What an
//! element with text holds is put in a box labeled with the element (`slides.own`), so
//! that the places of its letters can be read back (`geometry.rs`).

use decker_doc::Table;
use decker_slides::{Appearance, Element, ElementId, ElementKind, Rect, RevealBy, Size};
use decker_text::language::has_decimal_comma;

use super::page::Scene;
use super::Writer;
use crate::geometry::ELEMENT_LABEL;
use crate::said::in_a_box;
use crate::source::{Call, Content, Value};
use crate::write::{language_call, printed};

/// Whether an element holds text a person can type in on the canvas: the place of its
/// letters is then wanted (see `geometry.rs`).
fn has_text(kind: &ElementKind) -> bool {
    matches!(kind, ElementKind::Text(_) | ElementKind::Shape(_) | ElementKind::Table(_) | ElementKind::Picture(_))
}

/// What an element holds, in a box labeled with the element: the box is found again on
/// the page, and what is inside it is read as if the element were not rotated.
fn labelled(body: Content, element: ElementId) -> Content {
    let mut out = Content::new();
    out.value(Call::new("slides.own").arg(body));
    out.label(&format!("{ELEMENT_LABEL}{}", element.0));
    out
}

/// How an element is shown on a page: its appearance, and how many of its parts have come.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shown {
    /// Its place, rotation and colors.
    pub(super) appearance: Appearance,
    /// How many of its parts show, when it comes part by part and not all are there by
    /// themselves; `None` for all of it.
    pub(super) revealed: Option<u32>,
    /// What its parts are, when it comes part by part.
    pub(super) revealed_by: Option<RevealBy>,
}

impl Shown {
    /// How an element is shown at a click, or with no build played (`None`).
    pub(super) fn of(element: &Element, click: Option<u32>) -> Shown {
        Shown {
            appearance: appearance_of(element, click),
            revealed: click.and_then(|click| element.revealed_at(click)),
            revealed_by: element.attrs.reveal.map(|reveal| reveal.by),
        }
    }

    /// Whether the part of a rank (from 0) is there.
    pub(super) fn has(&self, part: usize) -> bool {
        // A part beyond what the numbers of clicks can hold is as good as not come.
        self.revealed.is_none_or(|shown| u32::try_from(part).is_ok_and(|part| part < shown))
    }

    /// Whether a cell of a table is there: its column, or its row under the header.
    pub(super) fn has_cell(&self, table: &Table, row: usize, column: usize) -> bool {
        match self.revealed_by {
            Some(RevealBy::Columns) => self.has(column),
            _ => row < table.header_rows || self.has(row - table.header_rows),
        }
    }
}

/// How an element looks on a page that shows a click; with no click (one page a slide),
/// its own rectangle and rotation, fully seen.
pub(super) fn appearance_of(element: &Element, click: Option<u32>) -> Appearance {
    match click {
        Some(click) => element.appearance_at(click),
        None => Appearance {
            rect: element.attrs.rect,
            rotation: element.attrs.rotation,
            opacity: 1.0,
            fill: None,
            color: None,
        },
    }
}

impl Writer<'_> {
    /// Writes an element at its place. `group` is the size of the group it is in, whose
    /// fractions its rectangle is given in; `None` for an element of a slide or a layout,
    /// whose rectangle is in points of the page.
    ///
    /// An element not seen at the click (its opacity is 0) is not written. One seen in
    /// part is drawn fully: Typst cannot make any content see-through.
    pub(super) fn element(&mut self, scene: &Scene, element: &Element, group: Option<Size>, out: &mut Content) {
        let mut shown = Shown::of(element, scene.click);
        if shown.appearance.opacity <= 0.0 || element.attrs.hidden {
            return;
        }
        if let Some(size) = group {
            shown.appearance.rect = shown.appearance.rect.outside(&Rect::of_size(size));
        }
        self.placed(scene, element, &shown, out);
    }

    /// Writes an element shown a given way, its rectangle in points of what holds it: the
    /// second half of [`Writer::element`], which a layer calls with a place of its own.
    pub(super) fn placed(&mut self, scene: &Scene, element: &Element, shown: &Shown, out: &mut Content) {
        let rect = shown.appearance.rect;
        self.begin_notes(element, scene.prints_notes);
        let tag = self.tag(scene.slide, element.id);
        let body = match self.options.failed.get(&element.id) {
            Some(message) => {
                let mut broken = Content::new();
                broken.value(Call::new("slides.broken").arg(in_a_box(message)));
                broken
            }
            None => {
                let size = Size { width: rect.width.max(0.0), height: rect.height.max(0.0) };
                let mut body = self.kind(scene, element, shown, size);
                // The language of the box: hyphenation and quotes follow it, as for a block
                // of a document.
                if let Some(call) = element.attrs.language.as_deref().and_then(language_call) {
                    let mut wrapped = Content::new();
                    wrapped.value(call.arg(body));
                    body = wrapped;
                }
                if has_text(&element.kind) {
                    labelled(body, element.id)
                } else {
                    body
                }
            }
        };
        let call = Call::new("slides.element")
            .named("x", Value::Pt(rect.x))
            .named("y", Value::Pt(rect.y))
            .named("width", Value::Pt(rect.width.max(0.0)))
            .named("height", Value::Pt(rect.height.max(0.0)))
            .named("rotation", Value::Float(shown.appearance.rotation));
        let mut placed = Content::new();
        placed.value(call.arg(body));
        out.region(placed, tag);
    }

    /// Writes what an element is, in a box of `size`.
    fn kind(&mut self, scene: &Scene, element: &Element, shown: &Shown, size: Size) -> Content {
        let id = element.id;
        match &element.kind {
            ElementKind::Text(text_box) => self.text_box(scene, id, text_box, shown),
            ElementKind::Shape(shape) => self.shape(scene, id, shape, shown, size),
            ElementKind::Picture(picture) => self.picture(scene, id, picture, size),
            ElementKind::Video(video) => super::kinds::video(video),
            ElementKind::Table(table) => self.table(scene, id, table, shown),
            ElementKind::Formula(formula) => {
                let comma = has_decimal_comma(&self.presentation.meta.language);
                let printed = printed(&formula.source, comma, &self.options.texts.values);
                super::kinds::formula(scene, formula, &printed, &shown.appearance)
            }
            ElementKind::Typst(typst) => self.typst(scene, typst, shown, size),
            ElementKind::Outline(outline) => self.outline(scene, outline),
            ElementKind::References(references) => self.references(scene, references),
            ElementKind::Credits(credits) => self.credits_list(scene, credits),
            ElementKind::Symbols(symbols) => self.symbols_list(scene, symbols),
            ElementKind::Group(group) => {
                // The elements of a group are placed in the group's box, which is rotated
                // with them.
                let mut inside = Content::new();
                for child in &group.elements {
                    self.element(scene, child, Some(size), &mut inside);
                }
                inside
            }
        }
    }
}
