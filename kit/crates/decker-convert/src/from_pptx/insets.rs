//! The room between the sides of a box and its text (`lIns`, `tIns`, `rIns`, `bIns` of `a:bodyPr`).
//!
//! decker has one room for all boxes, PowerPoint's usual one. A box that says another gets a frame that is larger
//! or smaller by the difference, so that its text stands where it did and ends its lines where it did. The frame of
//! a box with a fill or a line is seen, and stays.

use decker_slides::Rect;
use roxmltree::Node;

use super::shapes::Space;
use super::xml::{child, number, on_grid, A};

/// The rooms at the left, the top, the right and the bottom, in the units of the file; `None` for what is not said.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Insets([Option<f64>; 4]);

/// The usual rooms: 7.2 and 3.6 points.
const USUAL: [f64; 4] = [91_440.0, 45_720.0, 91_440.0, 45_720.0];

impl Insets {
    /// What a text body says.
    pub fn of(body: Node<'_, '_>) -> Insets {
        let properties = child(body, A, "bodyPr");
        Insets(["lIns", "tIns", "rIns", "bIns"].map(|side| number(properties?, side)))
    }

    /// These, and those of `base` where these say nothing.
    pub fn over(self, base: Insets) -> Insets {
        let [mut all, others] = [self.0, base.0];
        for (own, other) in all.iter_mut().zip(others) {
            *own = own.or(other);
        }
        Insets(all)
    }

    /// The frame that puts a text with the usual rooms where these put it in the frame `rect`.
    pub fn outside(self, rect: Rect, space: &Space) -> Rect {
        let mut more = [0.0; 4];
        for ((more, own), usual) in more.iter_mut().zip(self.0).zip(USUAL) {
            *more = usual - own.unwrap_or(usual);
        }
        let [left, top, right, bottom] = more;
        if more == [0.0; 4] {
            return rect;
        }
        let (across, down) = space.unit;
        Rect::new(
            on_grid(rect.x - left / across),
            on_grid(rect.y - top / down),
            on_grid(rect.width + (left + right) / across),
            on_grid(rect.height + (top + bottom) / down),
        )
    }
}
