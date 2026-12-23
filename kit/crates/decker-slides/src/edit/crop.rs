//! Cropping a picture: cutting off its edges without moving or deforming what is left.
//!
//! A cropped picture is stretched to its box, as in PowerPoint. Changing what is cut and
//! nothing else would thus deform the picture, so the box changes with it: it becomes the
//! part of the picture that is kept, where that part was on the slide.

use decker_doc::Crop;

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::ElementKind;
use crate::geometry::{Rect, Size};
use crate::operation::Operation;

/// The least that is kept of a picture, in points of its natural size: Typst needs something
/// to draw.
const LEAST: f64 = 1.0;

/// The box of a picture once `after` is cut off instead of `before`, at the same scale.
fn kept_rect(rect: Rect, rotation: f64, before: Crop, after: Crop, natural: Size) -> Rect {
    let across = rect.width / (natural.width - before.left - before.right).max(LEAST);
    let down = rect.height / (natural.height - before.top - before.bottom).max(LEAST);
    let kept = Rect {
        x: rect.x + (after.left - before.left) * across,
        y: rect.y + (after.top - before.top) * down,
        width: (natural.width - after.left - after.right) * across,
        height: (natural.height - after.top - after.bottom) * down,
    };
    rect.replaced(kept, rotation)
}

impl Editor<'_> {
    /// Cuts the edges of the picture selected: `crop` is all that is cut off, in points of
    /// its natural size, `natural`. What is left stays where it is on the slide.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the selection is not one picture, or nothing would be left.
    pub fn crop_picture(&mut self, selection: &Selection, crop: Crop, natural: Size) -> Result<Change, EditError> {
        let [id] = selection.element_ids()[..] else { return Err(EditError::Unfit("Select a picture first.")) };
        let element = self.element(id)?;
        let ElementKind::Picture(picture) = &element.kind else {
            return Err(EditError::Unfit("Select a picture first."));
        };
        let sides = [crop.left, crop.bottom, crop.right, crop.top];
        let kept = (natural.width - crop.left - crop.right).min(natural.height - crop.top - crop.bottom);
        // Written so that a number that is none (NaN) is refused too.
        if !(kept >= LEAST && sides.iter().all(|cut| *cut >= 0.0)) {
            return Err(EditError::Unfit("The crop must keep part of the picture."));
        }
        let (mut picture, mut attrs) = (picture.clone(), element.attrs.clone());
        attrs.rect = kept_rect(attrs.rect, attrs.rotation, seen(&picture), mirrored(crop, &picture), natural);
        picture.picture.crop = (crop != Crop::default()).then_some(crop);
        let operations = vec![
            Operation::SetElementAttrs { element: id, attrs },
            Operation::SetKind { element: id, kind: ElementKind::Picture(picture) },
        ];
        self.commit(transaction("Crop picture", operations), selection.clone())
    }
}

/// What a picture has cut off now, as it is seen on the slide.
fn seen(picture: &crate::kinds::PictureBox) -> Crop {
    mirrored(picture.picture.crop.unwrap_or_default(), picture)
}

/// What is cut off the edges of a picture, as seen on the slide: a mirrored picture shows
/// its left edge on the right.
fn mirrored(crop: Crop, picture: &crate::kinds::PictureBox) -> Crop {
    let (left, right) = if picture.flip_horizontal { (crop.right, crop.left) } else { (crop.left, crop.right) };
    let (top, bottom) = if picture.flip_vertical { (crop.bottom, crop.top) } else { (crop.top, crop.bottom) };
    Crop { left, bottom, right, top }
}
