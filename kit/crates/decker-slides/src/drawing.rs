//! Drawings: the pictures of a document made with the canvas of decker Stage.
//!
//! A drawing is not a model of its own: it is a [`Presentation`] of one slide, whose
//! slides have the size of the drawing rather than of a screen. It is saved in the
//! presentation's own file, `presentation.toml`, inside a folder of the document whose
//! name ends in `.drawing` (see `decker_doc::Picture::is_drawing`). Everything a slide
//! can hold, a drawing can hold; it is edited, typeset and saved as a presentation is.

use crate::geometry::Size;
use crate::presentation::{Presentation, Settings};
use crate::slide::SlideAttrs;

/// The size a new drawing starts with, in points: a little less than the width of the
/// text of an A4 or a letter page, five to three.
pub const DRAWING_SIZE: Size = Size { width: 360.0, height: 216.0 };

/// The smallest side a drawing may have, in points: smaller, it could not be grabbed.
pub const DRAWING_MIN_SIDE: f64 = 24.0;

/// A new, empty drawing of a size: a presentation of one slide, with no theme and no
/// layout, so that nothing is drawn but what is put on it.
///
/// ```
/// use decker_slides::{new_drawing, DRAWING_SIZE};
///
/// let drawing = new_drawing(DRAWING_SIZE);
/// assert_eq!(drawing.slides().len(), 1);
/// assert_eq!(drawing.settings.size, DRAWING_SIZE);
/// assert!(drawing.themes().is_empty());
/// ```
pub fn new_drawing(size: Size) -> Presentation {
    let mut drawing = Presentation::new();
    let size = Size { width: size.width.max(DRAWING_MIN_SIDE), height: size.height.max(DRAWING_MIN_SIDE) };
    drawing.settings = Settings { size, ..Settings::default() };
    drawing.push_slide(SlideAttrs::default());
    drawing
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::{Container, ElementAttrs, ElementKind, Rect, Shape, ShapeKind};

    #[test]
    fn a_drawing_is_saved_as_a_presentation_of_one_slide_and_comes_back() {
        let mut drawing = new_drawing(Size { width: 300.0, height: 120.0 });
        let slide = drawing.slides()[0].id;
        let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 100.0, 50.0), ..ElementAttrs::default() };
        let shape = Shape { kind: ShapeKind::Rectangle, ..Shape::default() };
        drawing.push_element(&Container::Slide(slide), attrs, ElementKind::Shape(shape));
        let written = crate::format::write(&drawing).expect("written");
        assert!(written.starts_with("width = 300.0\nheight = 120.0\n"), "{written}");
        let back = crate::format::read(&written, &BTreeSet::new()).expect("read");
        assert_eq!(back.renumbered(), drawing.renumbered());
    }

    #[test]
    fn a_drawing_too_small_to_grab_is_made_bigger() {
        let drawing = new_drawing(Size { width: 2.0, height: 500.0 });
        assert_eq!(drawing.settings.size, Size { width: DRAWING_MIN_SIDE, height: 500.0 });
    }
}
