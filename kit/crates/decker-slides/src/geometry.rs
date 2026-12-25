//! Where things are on a slide: rectangles and sizes, in points.
//!
//! A point is 1/72 of an inch, Typst's and PowerPoint's unit too. The origin is the
//! top-left corner and `y` grows downwards, as on a screen.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The size of the slides of a presentation, in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Size {
    /// The width, in points.
    pub width: f64,
    /// The height, in points.
    pub height: f64,
}

impl Default for Size {
    /// A 16:9 slide, 960 by 540 points: what PowerPoint and Beamer's 16:9 use, more or less.
    fn default() -> Size {
        Size { width: 960.0, height: 540.0 }
    }
}

/// A point, or an offset from one.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Point {
    /// Across, to the right.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// A direction along which things are aligned, spread out or flipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Axis {
    /// Left to right: flipped this way, left and right change places.
    Horizontal,
    /// Top to bottom.
    Vertical,
}

/// A rectangle with its sides along the axes: where an element stands and how big it is.
///
/// The rectangle of an element on a slide is in points of the slide. That of an element
/// inside a group is in fractions of the group's rectangle (0 to 1 across it), so that a
/// group moved or resized carries its elements along with nothing else to change (see
/// [`Rect::inside`] and [`Rect::outside`]).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Rect {
    /// The left side, from the left of the slide or of the group.
    pub x: f64,
    /// The top side, from the top of the slide or of the group.
    pub y: f64,
    /// The width, in points or as a fraction of the group's.
    pub width: f64,
    /// The height, in points or as a fraction of the group's.
    pub height: f64,
}

impl Rect {
    /// A rectangle from its left, top, width and height.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect { x, y, width, height }
    }

    /// The rectangle of a whole slide of a size.
    pub fn of_size(size: Size) -> Rect {
        Rect::new(0.0, 0.0, size.width, size.height)
    }

    /// The square from 0 to 1 on each side: a whole group, in the fractions its elements
    /// are placed in.
    pub const UNIT: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

    /// The rectangle to give a rotated element whose content now takes `to` rather than this
    /// one, for what it shows to stay where it is: an element rotates about its center, which
    /// moves with its rectangle. `rotation` is in degrees, clockwise.
    pub fn replaced(&self, to: Rect, rotation: f64) -> Rect {
        let along = to.x + to.width / 2.0 - self.x - self.width / 2.0;
        let aside = to.y + to.height / 2.0 - self.y - self.height / 2.0;
        // Without a rotation, exactly what was asked: no rounding on the way.
        if rotation == 0.0 {
            return to;
        }
        let (sine, cosine) = rotation.to_radians().sin_cos();
        let moved = (along * cosine - aside * sine, along * sine + aside * cosine);
        Rect { x: to.x + moved.0 - along, y: to.y + moved.1 - aside, ..to }
    }

    /// The right side.
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// The bottom side.
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// The smallest rectangle holding all the given ones; `None` for none.
    ///
    /// ```
    /// use decker_slides::Rect;
    ///
    /// let both = Rect::bounding(&[Rect::new(0.0, 0.0, 10.0, 10.0), Rect::new(20.0, 5.0, 10.0, 10.0)]);
    /// assert_eq!(both, Some(Rect::new(0.0, 0.0, 30.0, 15.0)));
    /// ```
    pub fn bounding(rects: &[Rect]) -> Option<Rect> {
        // `split_first` gives the first item and the rest, or `None` for an empty list.
        let (first, rest) = rects.split_first()?;
        let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.right(), first.bottom());
        for rect in rest {
            left = left.min(rect.x);
            top = top.min(rect.y);
            right = right.max(rect.right());
            bottom = bottom.max(rect.bottom());
        }
        Some(Rect::new(left, top, right - left, bottom - top))
    }

    /// This rectangle, given in the same units as `parent`, in fractions of `parent`: how
    /// an element is placed when it goes into a group whose rectangle is `parent`.
    ///
    /// A parent with no width (or no height) cannot be divided by: the fractions along
    /// that side are then 0 for the position and 1 for the size.
    pub fn inside(&self, parent: &Rect) -> Rect {
        let (x, width) = fractions(self.x - parent.x, self.width, parent.width);
        let (y, height) = fractions(self.y - parent.y, self.height, parent.height);
        Rect::new(x, y, width, height)
    }

    /// This rectangle, given in fractions of `parent`, in the units of `parent`: the
    /// reverse of [`Rect::inside`], how an element of a group is placed on the slide.
    pub fn outside(&self, parent: &Rect) -> Rect {
        Rect::new(
            parent.x + self.x * parent.width,
            parent.y + self.y * parent.height,
            self.width * parent.width,
            self.height * parent.height,
        )
    }
}

/// A position and a length along one side, as fractions of the parent's length.
fn fractions(offset: f64, length: f64, parent: f64) -> (f64, f64) {
    if parent == 0.0 {
        (0.0, 1.0)
    } else {
        (offset / parent, length / parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_put_inside_a_parent_and_taken_out_is_the_same() {
        let parent = Rect::new(100.0, 50.0, 200.0, 100.0);
        let child = Rect::new(150.0, 75.0, 50.0, 25.0);
        let inside = child.inside(&parent);
        assert_eq!(inside, Rect::new(0.25, 0.25, 0.25, 0.25));
        assert_eq!(inside.outside(&parent), child);
    }

    #[test]
    fn a_flat_parent_gives_fractions_that_still_place_the_child() {
        let line = Rect::new(0.0, 10.0, 100.0, 0.0);
        let inside = Rect::new(20.0, 10.0, 30.0, 0.0).inside(&line);
        assert_eq!(inside, Rect::new(0.2, 0.0, 0.3, 1.0));
        assert_eq!(inside.outside(&line), Rect::new(20.0, 10.0, 30.0, 0.0));
    }

    #[test]
    fn nothing_has_no_bounding_rectangle() {
        assert_eq!(Rect::bounding(&[]), None);
    }
}
