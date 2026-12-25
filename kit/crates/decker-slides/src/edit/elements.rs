//! Commands on the elements selected: moving, resizing, rotating and nudging them,
//! aligning, distributing, flipping and ordering them, grouping them, deleting and
//! duplicating them, and what an inspector changes in one.
//!
//! The arranging is worked out by the functions of `arrange.rs` and `group.rs`; the
//! methods here take their elements from the selection and apply what they give.

use super::{
    align, align_to_slide, distribute, distribute_on_slide, flip, outermost, place, reorder, slides::refresh,
    transaction, ungroup, Alignment, Change, EditError, Editor, Order, Selection,
};
use crate::element::{ElementAttrs, ElementId, ElementKind};
use crate::geometry::{Axis, Point, Rect};
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};

/// How far a copy is put from what it copies, right and down, in points: enough to see
/// that there are two.
pub(super) const COPY_OFFSET: f64 = 20.0;

/// The elements a selection is about, at least one.
fn chosen(selection: &Selection) -> Result<Vec<ElementId>, EditError> {
    let ids = selection.element_ids();
    if ids.is_empty() {
        return Err(EditError::Unfit("Select an element first."));
    }
    Ok(ids)
}

/// The one element a selection is about.
pub(super) fn only(selection: &Selection) -> Result<ElementId, EditError> {
    match selection.element_ids()[..] {
        [one] => Ok(one),
        _ => Err(EditError::Unfit("Select a single element first.")),
    }
}

/// An offset in points on the slide, in the units of an element's rectangle: the same
/// on a slide, fractions of the group inside a group.
pub(super) fn in_units(presentation: &Presentation, id: ElementId, by: Point) -> Point {
    let Some((Container::Group(group), _)) = presentation.locate(id) else { return by };
    let frame = presentation.rect_on_slide(group).unwrap_or(Rect::UNIT);
    // A group with no width (a line) cannot be divided by: nothing moves along it.
    let fraction = |value: f64, length: f64| if length == 0.0 { 0.0 } else { value / length };
    Point { x: fraction(by.x, frame.width), y: fraction(by.y, frame.height) }
}

impl Editor<'_> {
    /// Moves or resizes elements to the rectangles given: a drag of the selection, a
    /// resize by a handle, values typed in a panel. The selection stays.
    ///
    /// # Errors
    ///
    /// [`EditError::NoElement`] for an id the presentation does not have.
    pub fn place(&mut self, selection: &Selection, rects: &[(ElementId, Rect)]) -> Result<Change, EditError> {
        let moving = place(self.presentation, rects)?;
        self.commit(moving, selection.clone())
    }

    /// Rotates the elements selected to an angle, in degrees clockwise; a locked one stays.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn rotate(&mut self, selection: &Selection, degrees: f64) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        for id in chosen(selection)? {
            let element = self.element(id)?;
            if element.attrs.rotation != degrees && !element.attrs.locked {
                let attrs = ElementAttrs { rotation: degrees, ..element.attrs.clone() };
                operations.push(Operation::SetElementAttrs { element: id, attrs });
            }
        }
        self.commit(transaction("Rotate", operations), selection.clone())
    }

    /// Moves the elements selected by an offset in points: the arrow keys.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn nudge(&mut self, selection: &Selection, by: Point) -> Result<Change, EditError> {
        let mut rects = Vec::new();
        for id in outermost(self.presentation, &chosen(selection)?) {
            let rect = self.element(id)?.attrs.rect;
            let step = in_units(self.presentation, id, by);
            rects.push((id, Rect { x: rect.x + step.x, y: rect.y + step.y, ..rect }));
        }
        let mut moving = place(self.presentation, &rects)?;
        moving.name = "Nudge".to_string();
        self.commit(moving, selection.clone())
    }

    /// Lines up the elements selected (see [`align`]).
    ///
    /// # Errors
    ///
    /// As [`align`].
    pub fn align(&mut self, selection: &Selection, alignment: Alignment) -> Result<Change, EditError> {
        let aligning = align(self.presentation, &chosen(selection)?, alignment)?;
        self.commit(aligning, selection.clone())
    }

    /// Distributes the elements selected (see [`distribute`]).
    ///
    /// # Errors
    ///
    /// As [`distribute`].
    pub fn distribute(&mut self, selection: &Selection, axis: Axis) -> Result<Change, EditError> {
        let distributing = distribute(self.presentation, &chosen(selection)?, axis)?;
        self.commit(distributing, selection.clone())
    }

    /// Lines up the elements selected with their slide (see [`align_to_slide`]).
    ///
    /// # Errors
    ///
    /// As [`align_to_slide`].
    pub fn align_to_slide(&mut self, selection: &Selection, alignment: Alignment) -> Result<Change, EditError> {
        let aligning = align_to_slide(self.presentation, &chosen(selection)?, alignment)?;
        self.commit(aligning, selection.clone())
    }

    /// Distributes the elements selected across their slide (see [`distribute_on_slide`]).
    ///
    /// # Errors
    ///
    /// As [`distribute_on_slide`].
    pub fn distribute_on_slide(&mut self, selection: &Selection, axis: Axis) -> Result<Change, EditError> {
        let distributing = distribute_on_slide(self.presentation, &chosen(selection)?, axis)?;
        self.commit(distributing, selection.clone())
    }

    /// Flips the elements selected (see [`flip`]).
    ///
    /// # Errors
    ///
    /// As [`flip`].
    pub fn flip(&mut self, selection: &Selection, axis: Axis) -> Result<Change, EditError> {
        let flipping = flip(self.presentation, &chosen(selection)?, axis)?;
        self.commit(flipping, selection.clone())
    }

    /// Brings the elements selected to the front or sends them back (see [`reorder`]).
    ///
    /// # Errors
    ///
    /// As [`reorder`].
    pub fn reorder(&mut self, selection: &Selection, order: Order) -> Result<Change, EditError> {
        let ordering = reorder(self.presentation, &chosen(selection)?, order)?;
        self.commit(ordering, selection.clone())
    }

    /// Groups the elements selected; the group is selected after.
    ///
    /// # Errors
    ///
    /// As [`super::group()`].
    pub fn group(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let ids = chosen(selection)?;
        let (grouping, group) = super::group(self.presentation, &ids)?;
        let (container, _) = self.presentation.locate(ids[0]).ok_or(EditError::NoElement(ids[0]))?;
        self.commit(grouping, Selection::elements(container, vec![group]))
    }

    /// Takes the groups selected apart; what they held is selected after.
    ///
    /// # Errors
    ///
    /// [`EditError::NotAGroup`] when an element selected is not a group.
    pub fn ungroup(&mut self, selection: &Selection) -> Result<Change, EditError> {
        // The groups from the frontmost: taking one apart moves only what is in front of
        // it, so the ranks of those behind, worked out now, stay right.
        let mut groups = Vec::new();
        for id in outermost(self.presentation, &chosen(selection)?) {
            let (container, index) = self.presentation.locate(id).ok_or(EditError::NoElement(id))?;
            groups.push((container, index, id));
        }
        groups.sort_by_key(|(_, index, _)| std::cmp::Reverse(*index));
        let mut operations = Vec::new();
        let mut freed = Vec::new();
        for (_, _, id) in &groups {
            operations.extend(ungroup(self.presentation, *id)?.operations);
            freed.extend(self.element(*id)?.kind.children().iter().map(|child| child.id));
        }
        let after = match groups.first() {
            Some((container, _, _)) => Selection::elements(container.clone(), freed),
            None => Selection::Nothing,
        };
        self.commit(transaction("Ungroup", operations), after)
    }

    /// Deletes the elements selected. Their slide stays shown, with nothing chosen.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn delete_elements(&mut self, selection: &Selection) -> Result<Change, EditError> {
        self.remove_elements(selection, "Delete")
    }

    /// Takes the elements selected away, under a name: "Delete", or "Cut".
    pub(super) fn remove_elements(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        let ids = outermost(self.presentation, &chosen(selection)?);
        let container = selection.container(self.presentation);
        let mut operations = Vec::new();
        for id in ids {
            self.element(id)?;
            operations.push(Operation::RemoveElement { element: id });
        }
        let after = container.map_or(Selection::Nothing, Selection::on);
        self.commit(transaction(name, operations), after)
    }

    /// Copies the elements selected, a little to the right and down, in front of the
    /// others of their place; the copies are selected after.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no element is selected.
    pub fn duplicate_elements(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let ids = outermost(self.presentation, &chosen(selection)?);
        let mut operations = Vec::new();
        let mut copies = Vec::new();
        // The container of each copy made so far.
        let mut into: Vec<Container> = Vec::new();
        for id in ids {
            let (container, _) = self.presentation.locate(id).ok_or(EditError::NoElement(id))?;
            let mut copy = self.element(id)?.clone();
            let step = in_units(self.presentation, id, Point { x: COPY_OFFSET, y: COPY_OFFSET });
            copy.attrs.rect.x += step.x;
            copy.attrs.rect.y += step.y;
            refresh(self.presentation, std::slice::from_mut(&mut copy));
            // In front of the others: at the end of the list, after the copies before it.
            let length = self.presentation.elements(&container).map_or(0, <[_]>::len);
            let index = length + into.iter().filter(|own| **own == container).count();
            copies.push(copy.id);
            operations.push(Operation::InsertElement { container: container.clone(), index, element: copy });
            into.push(container);
        }
        let after =
            into.into_iter().next().map_or(Selection::Nothing, |container| Selection::elements(container, copies));
        self.commit(transaction("Duplicate", operations), after)
    }

    /// Gives the element selected a new content: what an inspector changes (the fill of
    /// a shape, the source of a formula, the crop of a picture).
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] unless one element is selected; [`EditError::Operation`] when
    /// the element is a group and the new content holds other elements.
    pub fn change_element(&mut self, selection: &Selection, kind: ElementKind) -> Result<Change, EditError> {
        let element = only(selection)?;
        let operations = vec![Operation::SetKind { element, kind }];
        self.commit(transaction("Change element", operations), selection.clone())
    }

    /// Gives the element selected new attributes: its name, rectangle, rotation, builds,
    /// as an inspector changes them.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] unless one element is selected.
    pub fn change_attrs(&mut self, selection: &Selection, attrs: ElementAttrs) -> Result<Change, EditError> {
        let element = only(selection)?;
        let operations = vec![Operation::SetElementAttrs { element, attrs }];
        self.commit(transaction("Change element", operations), selection.clone())
    }
}
