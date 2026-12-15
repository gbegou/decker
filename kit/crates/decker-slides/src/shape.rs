//! Shapes: rectangles, ellipses, lines, arrows and paths, which may hold text.

use decker_text::Color;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::geometry::{Axis, Point};
use crate::style::Stroke;
use crate::text::TextBody;

/// What a shape is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ShapeKind {
    /// Its rectangle.
    #[default]
    Rectangle,
    /// The ellipse inside its rectangle.
    Ellipse,
    /// A straight line from the top-left corner of its rectangle to the bottom-right one
    /// (bottom-left to top-right when [`Shape::flip`] is set).
    Line,
    /// A line ending in an arrowhead.
    Arrow,
    /// A path of straight and curved pieces through [`Shape::path`]; filled when closed.
    Path,
}

/// A node of a path: a point and the handles of the curve around it.
///
/// Everything is in fractions of the shape's rectangle (0 to 1 across it), so that the
/// path follows the rectangle when it is moved or resized. A node without handles is a
/// corner.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PathNode {
    /// The point.
    pub point: Point,
    /// The handle the curve arrives along, as an offset from the point (a Bézier control
    /// point); `None` for a straight arrival.
    pub before: Option<Point>,
    /// The handle the curve leaves along, as an offset from the point.
    pub after: Option<Point>,
}

/// A shape.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
// In TypeScript it is `SlideShape`: a window also knows the document's `Shape`, and the two
// would be written to one file.
#[ts(rename = "SlideShape")]
#[schemars(rename = "SlideShape")]
pub struct Shape {
    /// What it is.
    pub kind: ShapeKind,
    /// The colour inside it; `None` for none.
    pub fill: Option<Color>,
    /// Its outline; `None` for none.
    pub stroke: Option<Stroke>,
    /// The text inside it; empty for none.
    pub body: TextBody,
    /// For a line or an arrow: it runs from the bottom-left corner to the top-right one.
    pub flip: bool,
    /// For an arrow: the head is at its start rather than at its end.
    pub reverse: bool,
    /// For a path: its nodes, in order.
    pub path: Vec<PathNode>,
    /// For a path: the last node joins the first, and the inside is filled.
    pub closed: bool,
}

impl Shape {
    /// The shape mirrored in its own rectangle: lines and arrows change direction, a path
    /// is turned over. Its text stays readable.
    pub fn mirrored(&self, axis: Axis) -> Shape {
        let mut shape = self.clone();
        match shape.kind {
            ShapeKind::Line | ShapeKind::Arrow => {
                // Mirrored either way, the line joins the other two corners; mirrored left
                // to right, its start and its end change sides as well.
                shape.flip = !shape.flip;
                if axis == Axis::Horizontal {
                    shape.reverse = !shape.reverse;
                }
            }
            ShapeKind::Path => {
                for node in &mut shape.path {
                    node.point = mirror_point(node.point, axis, true);
                    node.before = node.before.map(|handle| mirror_point(handle, axis, false));
                    node.after = node.after.map(|handle| mirror_point(handle, axis, false));
                }
            }
            ShapeKind::Rectangle | ShapeKind::Ellipse => {}
        }
        shape
    }
}

/// A point of a path mirrored: a position across the unit square, or an offset.
fn mirror_point(point: Point, axis: Axis, position: bool) -> Point {
    // A position `x` goes to `1 - x`; an offset only changes sign.
    let turn = |value: f64| if position { 1.0 - value } else { -value };
    match axis {
        Axis::Horizontal => Point { x: turn(point.x), y: point.y },
        Axis::Vertical => Point { x: point.x, y: turn(point.y) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_mirrored_twice_is_the_same() {
        let node = PathNode {
            point: Point { x: 0.25, y: 0.5 },
            before: Some(Point { x: -0.1, y: 0.0 }),
            after: Some(Point { x: 0.1, y: 0.2 }),
        };
        let shape = Shape { kind: ShapeKind::Path, path: vec![node], ..Shape::default() };
        let once = shape.mirrored(Axis::Horizontal);
        assert_eq!(once.path[0].point, Point { x: 0.75, y: 0.5 });
        assert_eq!(once.path[0].after, Some(Point { x: -0.1, y: 0.2 }));
        assert_eq!(once.mirrored(Axis::Horizontal), shape);
    }

    #[test]
    fn an_arrow_mirrored_left_to_right_points_the_other_way() {
        let arrow = Shape { kind: ShapeKind::Arrow, ..Shape::default() };
        let mirrored = arrow.mirrored(Axis::Horizontal);
        assert!(mirrored.flip && mirrored.reverse);
        let upside_down = arrow.mirrored(Axis::Vertical);
        assert!(upside_down.flip && !upside_down.reverse);
    }
}
