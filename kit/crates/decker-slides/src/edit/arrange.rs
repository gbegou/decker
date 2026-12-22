//! Arranging elements: moving and resizing several at once, aligning them, spreading
//! them out, mirroring them, and their order from back to front.
//!
//! Rectangles are compared in the units of the elements' container: points on a slide,
//! fractions inside a group. One element alone is aligned to its container (the slide, or
//! the group it is in); several are aligned to the rectangle around them all.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{transaction, Chosen, EditError};
use crate::element::{Element, ElementId, ElementKind};
use crate::geometry::{Axis, Rect};
use crate::operation::{Operation, Transaction};
use crate::presentation::Presentation;

/// Which sides are lined up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Alignment {
    /// The left sides.
    Left,
    /// The centres, across.
    Center,
    /// The right sides.
    Right,
    /// The tops.
    Top,
    /// The centres, down.
    Middle,
    /// The bottoms.
    Bottom,
}

/// Where elements go in the order from back to front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Order {
    /// In front of all the others.
    Front,
    /// Behind all the others.
    Back,
    /// One step to the front.
    Forward,
    /// One step to the back.
    Backward,
}

/// The rectangle the elements of a selection are arranged in: their container's for one
/// element, the one around them all for several.
fn bounds(presentation: &Presentation, selection: &Chosen) -> Rect {
    let rects: Vec<Rect> = selection.elements.iter().map(|(_, element)| element.attrs.rect).collect();
    match Rect::bounding(&rects) {
        Some(around) if rects.len() > 1 => around,
        _ => presentation.frame_of(&selection.container),
    }
}

/// The operation that gives an element a new rectangle, or nothing when it has it
/// already or is locked (a locked element is moved by its panel only).
fn to_rect(element: &Element, rect: Rect) -> Option<Operation> {
    if element.attrs.rect == rect || element.attrs.locked {
        return None;
    }
    let mut attrs = element.attrs.clone();
    attrs.rect = rect;
    Some(Operation::SetElementAttrs { element: element.id, attrs })
}

/// Moves or resizes elements to the rectangles given: a drag of the selection, a resize
/// by a handle, values typed in a panel. "Move" in the Edit menu.
///
/// # Errors
///
/// [`EditError::NoElement`] for an id the presentation does not have.
pub fn place(presentation: &Presentation, rects: &[(ElementId, Rect)]) -> Result<Transaction, EditError> {
    let mut operations = Vec::new();
    for (id, rect) in rects {
        let element = presentation.element(*id).ok_or(EditError::NoElement(*id))?;
        operations.extend(to_rect(element, *rect));
    }
    Ok(transaction("Move", operations))
}

/// Lines up the sides or the centres of elements.
///
/// # Errors
///
/// [`EditError::NoElement`] for an unknown id, [`EditError::Apart`] when the elements are
/// in different places, [`EditError::TooFew`] for none.
pub fn align(presentation: &Presentation, ids: &[ElementId], alignment: Alignment) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 1)?;
    let bounds = bounds(presentation, &selection);
    Ok(align_in(&selection, alignment, bounds))
}

/// Lines up the sides or the centres of elements with those of their slide (or of the
/// group they are in), however many they are: "Align to slide".
///
/// # Errors
///
/// As [`align`].
pub fn align_to_slide(
    presentation: &Presentation,
    ids: &[ElementId],
    alignment: Alignment,
) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 1)?;
    let bounds = presentation.frame_of(&selection.container);
    Ok(align_in(&selection, alignment, bounds))
}

/// Lines up elements with a rectangle.
fn align_in(selection: &Chosen, alignment: Alignment, bounds: Rect) -> Transaction {
    let mut operations = Vec::new();
    for (_, element) in &selection.elements {
        let mut rect = element.attrs.rect;
        match alignment {
            Alignment::Left => rect.x = bounds.x,
            Alignment::Center => rect.x = bounds.x + (bounds.width - rect.width) / 2.0,
            Alignment::Right => rect.x = bounds.right() - rect.width,
            Alignment::Top => rect.y = bounds.y,
            Alignment::Middle => rect.y = bounds.y + (bounds.height - rect.height) / 2.0,
            Alignment::Bottom => rect.y = bounds.bottom() - rect.height,
        }
        operations.extend(to_rect(element, rect));
    }
    transaction("Align", operations)
}

/// Spreads elements out with equal gaps between them, the first and the last staying
/// where they are.
///
/// # Errors
///
/// As [`align`], and [`EditError::TooFew`] for fewer than three elements.
pub fn distribute(presentation: &Presentation, ids: &[ElementId], axis: Axis) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 3)?;
    let bounds = bounds(presentation, &selection);
    Ok(spread(&selection, axis, bounds, false))
}

/// Spreads elements out across their slide (or the group they are in), with equal gaps
/// between them and at both edges: one element alone is centred.
///
/// # Errors
///
/// As [`align`].
pub fn distribute_on_slide(
    presentation: &Presentation,
    ids: &[ElementId],
    axis: Axis,
) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 1)?;
    let bounds = presentation.frame_of(&selection.container);
    Ok(spread(&selection, axis, bounds, true))
}

/// Spreads elements out in a rectangle along an axis: from its start to its end, or with
/// gaps at both edges too (`edges`).
fn spread(selection: &Chosen, axis: Axis, bounds: Rect, edges: bool) -> Transaction {
    // Along the axis: where each element starts, and its length.
    let along = |rect: &Rect| match axis {
        Axis::Horizontal => (rect.x, rect.width),
        Axis::Vertical => (rect.y, rect.height),
    };
    let mut elements: Vec<&Element> = selection.elements.iter().map(|(_, element)| *element).collect();
    // `total_cmp` orders numbers, `NaN` included, so that sorting never fails.
    elements.sort_by(|a, b| along(&a.attrs.rect).0.total_cmp(&along(&b.attrs.rect).0));
    let lengths: f64 = elements.iter().map(|element| along(&element.attrs.rect).1).sum();
    let (start, span) = along(&bounds);
    let gaps = if edges { elements.len() + 1 } else { elements.len().saturating_sub(1).max(1) };
    let gap = (span - lengths) / gaps as f64;
    let mut at = if edges { start + gap } else { start };
    let mut operations = Vec::new();
    for element in elements {
        let mut rect = element.attrs.rect;
        match axis {
            Axis::Horizontal => rect.x = at,
            Axis::Vertical => rect.y = at,
        }
        at += along(&rect).1 + gap;
        operations.extend(to_rect(element, rect));
    }
    transaction("Distribute", operations)
}

/// A rectangle mirrored inside another: it keeps its size and goes to the other side.
fn mirror_rect(rect: Rect, around: &Rect, axis: Axis) -> Rect {
    match axis {
        Axis::Horizontal => Rect { x: around.x + around.right() - rect.right(), ..rect },
        Axis::Vertical => Rect { y: around.y + around.bottom() - rect.bottom(), ..rect },
    }
}

/// The content of an element mirrored in its own rectangle: a picture is drawn the other
/// way, a line or a path turned over, the elements of a group mirrored inside it. Text
/// stays readable. `None` when nothing changes.
fn mirror_kind(kind: &ElementKind, axis: Axis) -> Option<ElementKind> {
    match kind {
        ElementKind::Shape(shape) => Some(ElementKind::Shape(shape.mirrored(axis))),
        ElementKind::Picture(picture) => {
            let mut picture = picture.clone();
            match axis {
                Axis::Horizontal => picture.flip_horizontal = !picture.flip_horizontal,
                Axis::Vertical => picture.flip_vertical = !picture.flip_vertical,
            }
            Some(ElementKind::Picture(picture))
        }
        ElementKind::Group(group) => {
            let mut group = group.clone();
            for child in &mut group.elements {
                child.attrs.rect = mirror_rect(child.attrs.rect, &Rect::UNIT, axis);
                if let Some(kind) = mirror_kind(&child.kind, axis) {
                    child.kind = kind;
                }
            }
            Some(ElementKind::Group(group))
        }
        _ => None,
    }
}

/// Mirrors elements: each is turned over in place, and several change places inside the
/// rectangle around them, as a picture of them seen in a mirror.
///
/// # Errors
///
/// As [`align`].
pub fn mirror(presentation: &Presentation, ids: &[ElementId], axis: Axis) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 1)?;
    let rects: Vec<Rect> = selection.elements.iter().map(|(_, element)| element.attrs.rect).collect();
    let around = Rect::bounding(&rects).unwrap_or_default();
    let mut operations = Vec::new();
    for (_, element) in &selection.elements {
        operations.extend(to_rect(element, mirror_rect(element.attrs.rect, &around, axis)));
        if let Some(kind) = mirror_kind(&element.kind, axis) {
            operations.push(Operation::SetKind { element: element.id, kind });
        }
    }
    let name = match axis {
        Axis::Horizontal => "Flip horizontally",
        Axis::Vertical => "Flip vertically",
    };
    Ok(transaction(name, operations))
}

/// The ids of a container in a new order, the chosen ones moved as asked.
fn reordered(all: &[ElementId], chosen: &[ElementId], order: Order) -> Vec<ElementId> {
    let is_chosen = |id: &ElementId| chosen.contains(id);
    let mut ids = all.to_vec();
    match order {
        // A stable sort keeps the order of the elements within each of the two sets.
        Order::Front => ids.sort_by_key(is_chosen),
        Order::Back => ids.sort_by_key(|id| !is_chosen(id)),
        Order::Forward => {
            // From the front, each chosen element steps over the one in front of it.
            for at in (0..ids.len().saturating_sub(1)).rev() {
                if is_chosen(&ids[at]) && !is_chosen(&ids[at + 1]) {
                    ids.swap(at, at + 1);
                }
            }
        }
        Order::Backward => {
            for at in 1..ids.len() {
                if is_chosen(&ids[at]) && !is_chosen(&ids[at - 1]) {
                    ids.swap(at, at - 1);
                }
            }
        }
    }
    ids
}

/// Brings elements to the front or sends them to the back, all the way or by one step.
///
/// # Errors
///
/// As [`align`].
pub fn reorder(presentation: &Presentation, ids: &[ElementId], order: Order) -> Result<Transaction, EditError> {
    let selection = Chosen::of(presentation, ids, 1)?;
    let all: Vec<ElementId> =
        presentation.elements(&selection.container).unwrap_or_default().iter().map(|element| element.id).collect();
    let chosen: Vec<ElementId> = selection.elements.iter().map(|(_, element)| element.id).collect();
    let wanted = reordered(&all, &chosen, order);
    // The moves are worked out on a copy of the order: each puts the element wanted at a
    // rank there, rank by rank from the back.
    let mut current = all;
    let mut operations = Vec::new();
    for (index, id) in wanted.iter().enumerate() {
        if current[index] != *id {
            current.retain(|own| own != id);
            current.insert(index, *id);
            operations.push(Operation::MoveElement { element: *id, container: selection.container.clone(), index });
        }
    }
    let name = match order {
        Order::Front => "Bring to front",
        Order::Back => "Send to back",
        Order::Forward => "Bring forward",
        Order::Backward => "Send backward",
    };
    Ok(transaction(name, operations))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_elements_step_over_their_neighbours() {
        let ids: Vec<ElementId> = (1..=5).map(ElementId).collect();
        let chosen = [ElementId(2), ElementId(3)];
        let order = |order| reordered(&ids, &chosen, order).iter().map(|id| id.0).collect::<Vec<_>>();
        assert_eq!(order(Order::Front), [1, 4, 5, 2, 3]);
        assert_eq!(order(Order::Back), [2, 3, 1, 4, 5]);
        assert_eq!(order(Order::Forward), [1, 4, 2, 3, 5]);
        assert_eq!(order(Order::Backward), [2, 3, 1, 4, 5]);
    }
}
