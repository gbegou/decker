//! Shapes: rectangles, ellipses, lines, arrows and paths, which may hold text.

use decker_text::Paint;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::geometry::{Axis, Point, Rect};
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
    /// A line from the top left corner of its rectangle to the bottom right one, or from the
    /// bottom left one with [`Shape::flip`].
    Line,
    /// A line ending in an arrowhead.
    Arrow,
    /// A path through [`Shape::path`]; filled when closed.
    Path,
}

/// Where a line has arrowheads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Arrowheads {
    /// Nowhere.
    #[default]
    None,
    /// At its end.
    End,
    /// At its start.
    Start,
    /// At both ends.
    Both,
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
    /// The color inside it; `None` for none.
    pub fill: Option<Paint>,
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
    /// For a path that is not closed: where it has arrowheads. For an arrow, `both` gives it one at each end.
    pub heads: Arrowheads,
    /// The part of its rectangle its text is in, in fractions of it: a triangle has more room at its foot. `None`
    /// for all of it.
    pub area: Option<Rect>,
}

/// The part of an ellipse its text is in: the largest rectangle inside it, as in PowerPoint.
pub fn ellipse_area() -> Rect {
    let side = std::f64::consts::FRAC_1_SQRT_2;
    Rect::new((1.0 - side) / 2.0, (1.0 - side) / 2.0, side, side)
}

impl Shape {
    /// The shape flipped in its own rectangle: lines and arrows change direction, a path
    /// is flipped. Its text stays readable.
    pub fn flipped(&self, axis: Axis) -> Shape {
        let mut shape = self.clone();
        shape.area = shape.area.map(|area| match axis {
            Axis::Horizontal => Rect { x: 1.0 - area.x - area.width, ..area },
            Axis::Vertical => Rect { y: 1.0 - area.y - area.height, ..area },
        });
        match shape.kind {
            ShapeKind::Line | ShapeKind::Arrow => {
                // Flipped either way, the line joins the other two corners; flipped left
                // to right, its start and its end change sides as well.
                shape.flip = !shape.flip;
                if axis == Axis::Horizontal {
                    shape.reverse = !shape.reverse;
                }
            }
            ShapeKind::Path => {
                for node in &mut shape.path {
                    node.point = flip_point(node.point, axis, true);
                    node.before = node.before.map(|handle| flip_point(handle, axis, false));
                    node.after = node.after.map(|handle| flip_point(handle, axis, false));
                }
            }
            ShapeKind::Rectangle | ShapeKind::Ellipse => {}
        }
        shape
    }
}

/// The ready-made outlines the Insert menu offers besides rectangles and ellipses. Each
/// becomes a closed [`ShapeKind::Path`] (see [`Polygon::path`]): once on the slide it is
/// an ordinary path, filled, outlined, holding text, flipped and animated as any shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Polygon {
    /// A triangle pointing up.
    Triangle,
    /// A square standing on a corner.
    Diamond,
    /// Five equal sides.
    Pentagon,
    /// Six equal sides.
    Hexagon,
    /// A star of five points.
    Star,
    /// A speech bubble: a box with a tail at its bottom left, to comment on something.
    Callout,
    /// A broad arrow pointing right, as a shape that can hold text.
    BlockArrow,
}

impl Polygon {
    /// The corners of the outline, in fractions of the shape's rectangle, in order.
    pub fn corners(self) -> Vec<(f64, f64)> {
        match self {
            Polygon::Triangle => vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)],
            Polygon::Diamond => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
            Polygon::Pentagon => regular(5, 1.0),
            Polygon::Hexagon => vec![(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)],
            Polygon::Star => regular(10, 0.4),
            Polygon::Callout => {
                vec![(0.0, 0.0), (1.0, 0.0), (1.0, 0.75), (0.4, 0.75), (0.15, 1.0), (0.2, 0.75), (0.0, 0.75)]
            }
            Polygon::BlockArrow => {
                vec![(0.0, 0.25), (0.65, 0.25), (0.65, 0.0), (1.0, 0.5), (0.65, 1.0), (0.65, 0.75), (0.0, 0.75)]
            }
        }
    }

    /// The part of its rectangle its text is in, inside the outline.
    pub fn area(self) -> Rect {
        match self {
            Polygon::Triangle => Rect::new(0.25, 0.5, 0.5, 0.5),
            Polygon::Diamond => Rect::new(0.25, 0.25, 0.5, 0.5),
            Polygon::Pentagon => Rect::new(0.21, 0.22, 0.58, 0.68),
            Polygon::Hexagon => Rect::new(0.125, 0.25, 0.75, 0.5),
            Polygon::Star => Rect::new(0.31, 0.35, 0.38, 0.35),
            Polygon::Callout => Rect::new(0.0, 0.0, 1.0, 0.75),
            Polygon::BlockArrow => Rect::new(0.0, 0.25, 0.825, 0.5),
        }
    }

    /// The outline as the nodes of a path: corners, without curves.
    pub fn path(self) -> Vec<PathNode> {
        let corner = |(x, y): (f64, f64)| PathNode { point: Point { x, y }, ..PathNode::default() };
        self.corners().into_iter().map(corner).collect()
    }
}

/// The corners of a regular polygon of `count` corners, the first at the top, in the unit
/// square. With `inner` below 1, every other corner is that much nearer the center: a star.
fn regular(count: usize, inner: f64) -> Vec<(f64, f64)> {
    (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            let radius = if index % 2 == 1 { inner * 0.5 } else { 0.5 };
            (0.5 + radius * angle.sin(), 0.5 - radius * angle.cos())
        })
        .collect()
}

/// A point of a path flipped: a position across the unit square, or an offset.
fn flip_point(point: Point, axis: Axis, position: bool) -> Point {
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
    fn ready_made_outlines_stay_inside_their_rectangle() {
        for polygon in [Polygon::Pentagon, Polygon::Star, Polygon::Callout, Polygon::BlockArrow] {
            let corners = polygon.corners();
            assert!(corners.len() >= 5);
            assert!(corners.iter().all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)));
        }
        assert_eq!(Polygon::Triangle.path()[0].point, Point { x: 0.5, y: 0.0 });
    }

    /// Whether a point is inside an outline: a line from it to the left crosses its sides an odd number of times.
    fn is_inside(corners: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let crossed =
            sides.filter(|((ax, ay), (bx, by))| (*ay > y) != (*by > y) && ax + (y - ay) / (by - ay) * (bx - ax) < x);
        crossed.count() % 2 == 1
    }

    #[test]
    fn the_text_of_a_ready_made_outline_is_inside_it() {
        use Polygon::{BlockArrow, Callout, Diamond, Hexagon, Pentagon, Star, Triangle};
        for polygon in [Triangle, Diamond, Pentagon, Hexagon, Star, Callout, BlockArrow] {
            let area = polygon.area();
            for (x, y) in [(0.001, 0.001), (0.999, 0.001), (0.001, 0.999), (0.999, 0.999)] {
                let corner = (area.x + x * area.width, area.y + y * area.height);
                assert!(is_inside(&polygon.corners(), corner), "{polygon:?} {corner:?}");
            }
        }
    }

    #[test]
    fn a_path_flipped_twice_is_the_same() {
        let node = PathNode {
            point: Point { x: 0.25, y: 0.5 },
            before: Some(Point { x: -0.1, y: 0.0 }),
            after: Some(Point { x: 0.1, y: 0.2 }),
        };
        let shape = Shape { kind: ShapeKind::Path, path: vec![node], ..Shape::default() };
        let once = shape.flipped(Axis::Horizontal);
        assert_eq!(once.path[0].point, Point { x: 0.75, y: 0.5 });
        assert_eq!(once.path[0].after, Some(Point { x: -0.1, y: 0.2 }));
        assert_eq!(once.flipped(Axis::Horizontal), shape);
        let area = Some(Rect::new(0.0, 0.25, 0.75, 0.5));
        let turned = Shape { area, ..Shape::default() }.flipped(Axis::Horizontal);
        assert_eq!(turned.area, Some(Rect::new(0.25, 0.25, 0.75, 0.5)));
    }

    #[test]
    fn an_arrow_flipped_left_to_right_points_the_other_way() {
        let arrow = Shape { kind: ShapeKind::Arrow, ..Shape::default() };
        let flipped = arrow.flipped(Axis::Horizontal);
        assert!(flipped.flip && flipped.reverse);
        let upside_down = arrow.flipped(Axis::Vertical);
        assert!(upside_down.flip && !upside_down.reverse);
    }
}
