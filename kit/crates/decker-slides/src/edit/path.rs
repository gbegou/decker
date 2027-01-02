//! Paths: one drawn on the slide, and the nodes of one moved, added or taken away.
//!
//! A path keeps its nodes in fractions of its rectangle, so that it follows it. Drawing
//! does not think that way: a node goes where the mouse is, often outside the rectangle.
//! These commands take the nodes in points of the slide and make the rectangle the smallest
//! one around the curve. For a rotated path they are the points before it is rotated, those
//! its rectangle is in too.

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{ElementAttrs, ElementKind};
use crate::geometry::{Point, Rect};
use crate::operation::Operation;
use crate::presentation::Container;
use crate::shape::{PathNode, Shape, ShapeKind};
use crate::style::Stroke;

/// The width of the line of a new path, in points.
const LINE: f64 = 3.0;

/// The places between 0 and 1 where a Bézier curve turns back along one axis, from its four
/// control values: there its derivative, a polynomial of degree two, is zero.
fn turns([p0, p1, p2, p3]: [f64; 4]) -> Vec<f64> {
    let (a, b, c) = (p3 - 3.0 * p2 + 3.0 * p1 - p0, 2.0 * (p2 - 2.0 * p1 + p0), p1 - p0);
    let roots = if a.abs() < 1e-9 {
        vec![-c / b]
    } else {
        let root = (b * b - 4.0 * a * c).sqrt();
        vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
    };
    // No root gives "not a number", or an infinity, which are not between 0 and 1.
    roots.into_iter().filter(|at| *at > 0.0 && *at < 1.0).collect()
}

/// A Bézier curve along one axis, at a place from 0 to 1.
fn value([p0, p1, p2, p3]: [f64; 4], at: f64) -> f64 {
    let left = 1.0 - at;
    left.powi(3) * p0 + 3.0 * left * left * at * p1 + 3.0 * left * at * at * p2 + at.powi(3) * p3
}

/// The least and the most a piece of curve reaches along one axis.
fn reach(controls: [f64; 4]) -> (f64, f64) {
    let ends = [controls[0], controls[3]];
    let all = turns(controls).into_iter().map(|at| value(controls, at)).chain(ends);
    all.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), one| (least.min(one), most.max(one)))
}

/// A point moved by an offset, or itself.
fn offset(point: Point, by: Option<Point>) -> Point {
    let by = by.unwrap_or_default();
    Point { x: point.x + by.x, y: point.y + by.y }
}

/// The smallest rectangle around a path.
fn bounds(nodes: &[PathNode], closed: bool) -> Option<Rect> {
    let last = nodes.last().zip(nodes.first()).filter(|_| closed);
    let pieces = nodes.windows(2).map(|pair| (&pair[0], &pair[1])).chain(last);
    let boxes: Vec<Rect> = pieces
        .map(|(from, to)| {
            let (first, second) = (offset(from.point, from.after), offset(to.point, to.before));
            let (left, right) = reach([from.point.x, first.x, second.x, to.point.x]);
            let (top, bottom) = reach([from.point.y, first.y, second.y, to.point.y]);
            Rect::new(left, top, right - left, bottom - top)
        })
        .collect();
    Rect::bounding(&boxes)
}

/// Nodes in points as fractions of a rectangle. A side of no length has everything at 0.
fn in_fractions(nodes: &[PathNode], rect: Rect) -> Vec<PathNode> {
    let part = |length: f64, whole: f64| if whole > 0.0 { length / whole } else { 0.0 };
    let by = |offset: Point| Point { x: part(offset.x, rect.width), y: part(offset.y, rect.height) };
    let node = |node: &PathNode| PathNode {
        point: by(Point { x: node.point.x - rect.x, y: node.point.y - rect.y }),
        before: node.before.map(by),
        after: node.after.map(by),
    };
    nodes.iter().map(node).collect()
}

/// The rectangle of a path and its nodes in fractions of it.
fn fitted(nodes: &[PathNode], closed: bool) -> Result<(Rect, Vec<PathNode>), EditError> {
    let numbers = nodes.iter().flat_map(|node| [Some(node.point), node.before, node.after]).flatten();
    if !numbers.into_iter().all(|point| point.x.is_finite() && point.y.is_finite()) {
        return Err(EditError::Unfit("The points of a path must be numbers."));
    }
    let rect = bounds(nodes, closed).filter(|rect| rect.width + rect.height > 0.0);
    let rect = rect.ok_or(EditError::Unfit("A path needs at least two points."))?;
    Ok((rect, in_fractions(nodes, rect)))
}

impl Editor<'_> {
    /// Adds a path drawn on the slide shown (or the layout, or the theme): `nodes` in points
    /// of the slide. A closed one is filled with the accent of the theme (or a tone of it that is seen
    /// there), an open one is a line of that color. It is selected after.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is shown or the path has fewer than two points.
    pub fn draw_path(&mut self, selection: &Selection, nodes: &[PathNode], closed: bool) -> Result<Change, EditError> {
        let container = selection.container(self.presentation).ok_or(EditError::Unfit("Open a slide first."))?;
        let (rect, path) = fitted(nodes, closed)?;
        let paint = self.presentation.accent_on(&container);
        let (fill, stroke) = if closed { (Some(paint), None) } else { (None, Some(Stroke::new(paint, LINE))) };
        let shape = Shape { kind: ShapeKind::Path, path, closed, fill, stroke, ..Shape::default() };
        let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        let element = self.presentation.new_element(attrs, ElementKind::Shape(shape));
        let after = Selection::elements(container.clone(), vec![element.id]);
        let index = self.presentation.elements(&container).map_or(0, <[_]>::len);
        self.commit(transaction("Draw path", vec![Operation::InsertElement { container, index, element }]), after)
    }

    /// Gives the path selected other nodes, in points of the slide (before the path is
    /// rotated). What of it did not move stays where it is.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the selection is not one path, when it is in a group (whose
    /// elements have no points of their own), or when fewer than two points are left.
    pub fn set_path(&mut self, selection: &Selection, nodes: &[PathNode], closed: bool) -> Result<Change, EditError> {
        let [id] = selection.element_ids()[..] else { return Err(EditError::Unfit("Select a path first.")) };
        let element = self.element(id)?;
        let ElementKind::Shape(shape) = &element.kind else { return Err(EditError::Unfit("Select a path first.")) };
        let in_group = matches!(self.presentation.locate(id), Some((Container::Group(_), _)));
        if shape.kind != ShapeKind::Path || in_group {
            return Err(EditError::Unfit("Could not edit points inside a group. Ungroup it first."));
        }
        let (rect, path) = fitted(nodes, closed)?;
        let mut attrs = element.attrs.clone();
        attrs.rect = attrs.rect.replaced(rect, attrs.rotation);
        let shape = Shape { path, closed, ..shape.clone() };
        let operations = vec![
            Operation::SetElementAttrs { element: id, attrs },
            Operation::SetKind { element: id, kind: ElementKind::Shape(shape) },
        ];
        self.commit(transaction("Edit path", operations), selection.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_reaches_past_its_points_and_not_as_far_as_its_handles() {
        let node = |x: f64, before: Option<f64>, after: Option<f64>| PathNode {
            point: Point { x, y: 0.0 },
            before: before.map(|y| Point { x: 0.0, y }),
            after: after.map(|y| Point { x: 0.0, y }),
        };
        let arch = [node(0.0, None, Some(-40.0)), node(100.0, Some(-40.0), None)];
        let found = bounds(&arch, false).unwrap();
        assert_eq!((found.x, found.width), (0.0, 100.0));
        assert!((found.y + 30.0).abs() < 1e-9 && (found.height - 30.0).abs() < 1e-9, "{found:?}");
        assert_eq!(bounds(&arch[..1], false), None);
        assert_eq!(turns([0.0, 1.0, 2.0, 3.0]), Vec::<f64>::new(), "a straight piece does not turn back");
    }
}
