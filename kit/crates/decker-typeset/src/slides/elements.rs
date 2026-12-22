//! One element: where it is on the page, how it looks at a click, and groups.
//!
//! Every element is written the same way, whatever its kind:
//! `slides.element(x:, y:, width:, height:, rotation:, [what it is])`, in a region of the
//! source that remembers which element it is (so that an error Typst finds there sets
//! that element aside). What it is depends on its kind (`text.rs`, `kinds.rs`). What an
//! element with text holds is put in a box labelled with the element (`slides.own`), so
//! that the places of its letters can be read back (`geometry.rs`).

use decker_slides::{Element, ElementId, ElementKind, Look, Rect, Size};

use super::page::Scene;
use super::Writer;
use crate::geometry::ELEMENT_LABEL;
use crate::source::{Call, Content, Value};
use crate::write::language_call;

/// Whether an element holds text a person can type in on the canvas: the place of its
/// letters is then wanted (see `geometry.rs`).
fn has_text(kind: &ElementKind) -> bool {
    matches!(kind, ElementKind::Text(_) | ElementKind::Shape(_) | ElementKind::Table(_) | ElementKind::Picture(_))
}

/// What an element holds, in a box labelled with the element: the box is found again on
/// the page, and what is inside it is read as if the element were not turned.
fn labelled(body: Content, element: ElementId) -> Content {
    let mut out = Content::new();
    out.value(Call::new("slides.own").arg(body));
    out.label(&format!("{ELEMENT_LABEL}{}", element.0));
    out
}

/// How an element looks on a page that shows a click; with no click (one page a slide),
/// its own rectangle and rotation, fully seen.
pub(super) fn look_of(element: &Element, click: Option<u32>) -> Look {
    match click {
        Some(click) => element.look_at(click),
        None => {
            Look { rect: element.attrs.rect, rotation: element.attrs.rotation, opacity: 1.0, fill: None, color: None }
        }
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
        let look = look_of(element, scene.click);
        if look.opacity <= 0.0 || element.attrs.hidden {
            return;
        }
        let rect = match group {
            Some(size) => look.rect.outside(&Rect::of_size(size)),
            None => look.rect,
        };
        let tag = self.tag(scene.slide, element.id);
        let body = match self.options.failed.get(&element.id) {
            Some(message) => {
                let mut broken = Content::new();
                broken.value(Call::new("slides.broken").arg(message.as_str()));
                broken
            }
            None => {
                let size = Size { width: rect.width.max(0.0), height: rect.height.max(0.0) };
                let mut body = self.kind(scene, element, &look, size);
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
            .named("rotation", Value::Float(look.rotation));
        let mut placed = Content::new();
        placed.value(call.arg(body));
        out.region(placed, tag);
    }

    /// Writes what an element is, in a box of `size`.
    fn kind(&mut self, scene: &Scene, element: &Element, look: &Look, size: Size) -> Content {
        let id = element.id;
        match &element.kind {
            ElementKind::Text(text_box) => self.text_box(scene, id, text_box, look),
            ElementKind::Shape(shape) => self.shape(scene, id, shape, look, size),
            ElementKind::Picture(picture) => self.picture(id, picture, size),
            ElementKind::Video(video) => super::kinds::video(video),
            ElementKind::Table(table) => self.table(scene, id, table),
            ElementKind::Formula(formula) => super::kinds::formula(scene, formula, look),
            ElementKind::Typst(typst) => super::kinds::typst(typst),
            ElementKind::Outline(outline) => self.plan(scene, outline),
            ElementKind::References(references) => self.references(references),
            ElementKind::Group(group) => {
                // The elements of a group are placed in the group's box, which is turned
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
