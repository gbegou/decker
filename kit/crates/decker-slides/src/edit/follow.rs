//! Boxes that follow their layout: when a layout, a theme or the layout of a slide changes, a
//! box still where the old one put it goes where the new one puts it. A box the person moved
//! stays, as in PowerPoint.
//!
//! Nothing is kept in the file to tell the two apart: a box was moved when it is not where its
//! layout says. The places are compared before and after a change, and what must move goes in
//! the same transaction as the change, hence one undo for both.

use super::EditError;
use crate::element::{Element, ElementAttrs, ElementKind};
use crate::geometry::Rect;
use crate::kinds::TextBox;
use crate::operation::{Operation, Transaction};
use crate::presentation::Presentation;
use crate::theme::{Layout, Placeholder};

/// How far a box can be from the place of its layout and still be said to be there, in points:
/// more than what rounding does in a file, less than a person sees.
const CLOSE: f64 = 0.1;

/// Whether two rectangles are the same place.
fn same_place(one: &Rect, other: &Rect) -> bool {
    let sides = [one.x - other.x, one.y - other.y, one.width - other.width, one.height - other.height];
    sides.iter().all(|apart| apart.abs() < CLOSE)
}

/// The placeholder of a layout for a box that fills the one of a name. A theme used as a layout
/// has a `body` where a layout has a `body1`: each stands for the other.
fn place_for<'a>(layout: &'a Layout, name: &str) -> Option<&'a Placeholder> {
    let other = name.strip_suffix('1').map_or_else(|| format!("{name}1"), String::from);
    layout.placeholder(name).or_else(|| layout.placeholder(&other))
}

/// The placeholder whose place an element has: the one a text box fills; for a picture, a table
/// or another content put in place of the text, the one that stands where it is.
fn filled<'a>(element: &Element, layout: &'a Layout) -> Option<&'a Placeholder> {
    match &element.kind {
        ElementKind::Text(text_box) => place_for(layout, text_box.placeholder.as_deref()?),
        _ => layout
            .placeholders
            .iter()
            .find(|place| place.rect.is_some_and(|rect| same_place(&rect, &element.attrs.rect))),
    }
}

/// What puts an element at the place of a placeholder.
fn put(element: &Element, place: &Placeholder) -> Option<Operation> {
    let rect = place.rect.filter(|rect| *rect != element.attrs.rect)?;
    let attrs = ElementAttrs { rect, ..element.attrs.clone() };
    Some(Operation::SetElementAttrs { element: element.id, attrs })
}

/// What puts the text of a box as high in it as a placeholder says.
fn raise(element: &Element, place: &Placeholder) -> Option<Operation> {
    let ElementKind::Text(text_box) = &element.kind else { return None };
    let align = place.style.vertical.unwrap_or_default();
    if text_box.body.align == align {
        return None;
    }
    let mut text_box: TextBox = text_box.clone();
    text_box.body.align = align;
    Some(Operation::SetKind { element: element.id, kind: ElementKind::Text(text_box) })
}

/// What an element of a slide does when the layout of the slide, `old` until now, becomes `new`:
/// it goes along if it is where `old` put it. The height of its text is apart: a box that was
/// moved still has the one of its layout.
pub(super) fn follow(element: &Element, old: &Layout, new: &Layout) -> Vec<Operation> {
    let Some(before) = filled(element, old) else { return Vec::new() };
    let Some(after) = place_for(new, &before.name) else { return Vec::new() };
    let mut operations = Vec::new();
    // A box whose builds bring it from place to place was laid out by hand.
    let travels = element.attrs.steps.iter().any(|step| step.changes.rect.is_some());
    if !travels && before.rect.is_some_and(|rect| same_place(&rect, &element.attrs.rect)) {
        operations.extend(put(element, after));
    }
    if let ElementKind::Text(text_box) = &element.kind {
        if text_box.body.align == before.style.vertical.unwrap_or_default() {
            operations.extend(raise(element, after));
        }
    }
    operations
}

/// What puts a box where a layout puts the placeholder it fills, moved or not.
pub(super) fn reset(element: &Element, layout: &Layout) -> Vec<Operation> {
    let ElementKind::Text(text_box) = &element.kind else { return Vec::new() };
    let place = text_box.placeholder.as_deref().and_then(|name| place_for(layout, name));
    place.map_or_else(Vec::new, |place| put(element, place).into_iter().chain(raise(element, place)).collect())
}

/// The operations of a change of layouts and themes, and after them those that make the boxes
/// of the slides follow.
///
/// # Errors
///
/// [`EditError::Operation`] when the change does not apply.
pub(super) fn with_followers(
    presentation: &Presentation,
    mut operations: Vec<Operation>,
) -> Result<Vec<Operation>, EditError> {
    let mut after = presentation.clone();
    after.apply_all(Transaction { name: String::new(), operations: operations.clone() })?;
    for slide in presentation.slides() {
        let new = after.slide(slide.id).and_then(|changed| after.layout_of(changed));
        if let (Some(old), Some(new)) = (presentation.layout_of(slide), new) {
            operations.extend(slide.elements.iter().flat_map(|element| follow(element, &old, &new)));
        }
    }
    Ok(operations)
}
