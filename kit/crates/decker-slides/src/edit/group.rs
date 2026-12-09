//! Grouping elements, and taking a group apart.
//!
//! Inside a group, rectangles are fractions of the group's rectangle (see
//! [`crate::Rect::inside`]): grouping puts each element's rectangle into those fractions,
//! ungrouping takes it back out. Nothing moves on the slide either way.

use super::{transaction, EditError, Selection};
use crate::element::{ElementAttrs, ElementId, ElementKind};
use crate::geometry::Rect;
use crate::kinds::Group;
use crate::operation::{Operation, Transaction};
use crate::presentation::{Container, Presentation};

/// Groups elements of one slide (or one group): a new group takes the place of the
/// backmost of them, and holds them in the order they had. Gives the transaction and the
/// id of the group, so that it can be selected.
///
/// The presentation is lent for changing only to give the group its id.
///
/// # Errors
///
/// [`EditError::NoElement`] for an unknown id, [`EditError::Apart`] when the elements are
/// in different places, [`EditError::TooFew`] for fewer than two.
pub fn group(presentation: &mut Presentation, ids: &[ElementId]) -> Result<(Transaction, ElementId), EditError> {
    let selection = Selection::of(presentation, ids, 2)?;
    let container = selection.container.clone();
    let first = selection.elements.first().map_or(0, |(index, _)| *index);
    let rects: Vec<Rect> = selection.elements.iter().map(|(_, element)| element.attrs.rect).collect();
    let around = Rect::bounding(&rects).unwrap_or_default();
    // The elements, as they will be inside the group: moved, then placed in its fractions.
    let mut inside = Vec::new();
    for (_, element) in &selection.elements {
        let mut attrs = element.attrs.clone();
        attrs.rect = attrs.rect.inside(&around);
        inside.push((element.id, attrs));
    }
    // The selection borrowed the presentation; it is not used past this point, so the
    // presentation can now be changed to give a new id.
    let attrs = ElementAttrs { rect: around, ..ElementAttrs::default() };
    let group = presentation.new_element(attrs, ElementKind::Group(Group::default()));
    let id = group.id;
    let mut operations = vec![Operation::InsertElement { container, index: first, element: group }];
    for (index, (element, attrs)) in inside.into_iter().enumerate() {
        operations.push(Operation::MoveElement { element, container: Container::Group(id), index });
        operations.push(Operation::SetElementAttrs { element, attrs });
    }
    Ok((transaction("Group", operations), id))
}

/// Takes a group apart: its elements take its place, in their order, where they were on
/// the slide. What belongs to the group itself (its builds, its rotation, its name) goes
/// with it.
///
/// # Errors
///
/// [`EditError::NoElement`] for an unknown id, [`EditError::NotAGroup`] for an element
/// that is not a group.
pub fn ungroup(presentation: &Presentation, id: ElementId) -> Result<Transaction, EditError> {
    let (container, index) = presentation.locate(id).ok_or(EditError::NoElement(id))?;
    let element = presentation.element(id).ok_or(EditError::NoElement(id))?;
    let ElementKind::Group(group) = &element.kind else { return Err(EditError::NotAGroup(id)) };
    let mut operations = Vec::new();
    for (rank, child) in group.elements.iter().enumerate() {
        let mut attrs = child.attrs.clone();
        attrs.rect = attrs.rect.outside(&element.attrs.rect);
        operations.push(Operation::SetElementAttrs { element: child.id, attrs });
        // Each goes after the group and the elements already taken out of it.
        let to = index + 1 + rank;
        operations.push(Operation::MoveElement { element: child.id, container: container.clone(), index: to });
    }
    operations.push(Operation::RemoveElement { element: id });
    Ok(transaction("Ungroup", operations))
}
