//! Lines and arrows as PowerPoint's connectors (`p:cxnSp`), attached to the shapes they touch.
//!
//! A line of decker is where it is, and is attached to nothing. In PowerPoint, a person who moves a box expects its
//! arrows to follow: an end that is on a point where PowerPoint attaches connectors (the middles of the sides of a
//! box, eight points around an ellipse) is attached there.

use decker_slides::{Element, ElementId, ElementKind, PathNode, Point, Rect, Shape, ShapeKind};

use super::markup::{geometry, Orientation};

/// How far from the point of a shape an end still is on it, in points.
const NEAR: f64 = 1.5;

/// The geometry of a shape that PowerPoint has as a connector, and how it is flipped: a straight line, or one that goes
/// across, up or down, and across. `None` for any other, and for a line with words.
pub(super) fn geometry_of(shape: &Shape) -> Option<(String, Orientation)> {
    if !shape.body.to_plain().is_empty() {
        return None;
    }
    if matches!(shape.kind, ShapeKind::Line | ShapeKind::Arrow) {
        let orientation = Orientation { flip_vertical: shape.flip, ..Orientation::default() };
        return Some((geometry("line"), orientation));
    }
    let (start, bend, end) = bent(shape)?;
    let share = if end.x > start.x { bend } else { 1.0 - bend };
    let orientation =
        Orientation { flip_horizontal: end.x < start.x, flip_vertical: end.y < start.y, ..Orientation::default() };
    let adjusted = (share * 100_000.0).round();
    let geometry = format!(
        "<a:prstGeom prst=\"bentConnector3\"><a:avLst><a:gd name=\"adj1\" fmla=\"val {adjusted}\"/></a:avLst></a:prstGeom>"
    );
    Some((geometry, orientation))
}

/// The start, the place across of the bend and the end of a path that goes across, up or down, and across, from one
/// corner of its frame to the other.
fn bent(shape: &Shape) -> Option<(Point, f64, Point)> {
    let [a, b, c, d] = shape.path[..] else { return None };
    let same = |a: f64, b: f64| (a - b).abs() < 1e-3;
    let plain = |node: &PathNode| node.before.is_none() && node.after.is_none();
    let corner = |point: Point| [point.x, point.y].iter().all(|at| same(*at, 0.0) || same(*at, 1.0));
    let is_bent = shape.kind == ShapeKind::Path
        && !shape.closed
        && shape.path.iter().all(plain)
        && same(a.point.y, b.point.y)
        && same(b.point.x, c.point.x)
        && same(c.point.y, d.point.y)
        && !same(a.point.x, d.point.x)
        && corner(a.point)
        && corner(d.point);
    is_bent.then_some((a.point, b.point.x, d.point))
}

/// What stands for the ends of a connector until every shape has its id ([`attach`]).
pub(super) fn ends_of(id: u32) -> String {
    format!("<p:cNvCxnSpPr of=\"{id}\"/>")
}

/// Writes what the ends of the connectors of a list of elements are attached to, once each has its id.
pub(super) fn attach(out: &mut String, elements: &[Element], ids: &[u32], space: Rect) {
    for (element, id) in elements.iter().zip(ids) {
        let standing = ends_of(*id);
        if !out.contains(&standing) {
            continue;
        }
        let mut attached = String::new();
        for (tag, end) in ["stCxn", "endCxn"].into_iter().zip(ends(element, space)) {
            if let Some((rank, site)) = end.and_then(|end| touched(end, elements, space)) {
                attached.push_str(&format!("<a:{tag} id=\"{}\" idx=\"{site}\"/>", ids[rank]));
            }
        }
        *out = out.replacen(&standing, &format!("<p:cNvCxnSpPr>{attached}</p:cNvCxnSpPr>"), 1);
    }
}

/// The elements of a list that a line of it touches.
pub(super) fn held(elements: &[Element], space: Rect) -> Vec<ElementId> {
    let lines = elements.iter().filter(|element| match &element.kind {
        ElementKind::Shape(shape) => geometry_of(shape).is_some(),
        _ => false,
    });
    let ends = lines.flat_map(|line| ends(line, space)).flatten();
    ends.filter_map(|end| Some(elements[touched(end, elements, space)?.0].id)).collect()
}

/// Where a line starts and ends.
fn ends(element: &Element, space: Rect) -> [Option<Point>; 2] {
    let ElementKind::Shape(shape) = &element.kind else { return [None, None] };
    let of_line = |down: f64, up: f64| [Point { x: 0.0, y: down }, Point { x: 1.0, y: up }];
    let own = match (shape.kind, shape.flip) {
        (ShapeKind::Path, _) => match (shape.path.first(), shape.path.last()) {
            (Some(first), Some(last)) => [first.point, last.point],
            _ => return [None, None],
        },
        (_, false) => of_line(0.0, 1.0),
        (_, true) => of_line(1.0, 0.0),
    };
    let rect = element.attrs.rect.outside(&space);
    let (sine, cosine) = element.attrs.rotation.to_radians().sin_cos();
    own.map(|point| {
        let (x, y) = ((point.x - 0.5) * rect.width, (point.y - 0.5) * rect.height);
        let center = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        Some(Point { x: center.0 + x * cosine - y * sine, y: center.1 + x * sine + y * cosine })
    })
}

/// The element an end is on, and the point of it where a connector is attached, by their ranks.
fn touched(end: Point, elements: &[Element], space: Rect) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for (of, element) in elements.iter().enumerate().filter(|(_, element)| element.attrs.rotation == 0.0) {
        let rect = element.attrs.rect.outside(&space);
        for (rank, (across, down)) in sites(&element.kind).iter().enumerate() {
            let far = (rect.x + across * rect.width - end.x).hypot(rect.y + down * rect.height - end.y);
            if far < best.map_or(NEAR, |(far, ..)| far) {
                best = Some((far, of, rank));
            }
        }
    }
    best.map(|(_, of, rank)| (of, rank))
}

/// The points of an element where PowerPoint attaches connectors, in the order it counts them.
fn sites(kind: &ElementKind) -> &'static [(f64, f64)] {
    /// Where a circle crosses its diagonal.
    const NEAR_CORNER: f64 = (1.0 - std::f64::consts::FRAC_1_SQRT_2) / 2.0;
    const FAR_CORNER: f64 = 1.0 - NEAR_CORNER;
    match kind {
        ElementKind::Shape(shape) if shape.kind == ShapeKind::Ellipse => &[
            (0.5, 0.0),
            (NEAR_CORNER, NEAR_CORNER),
            (0.0, 0.5),
            (NEAR_CORNER, FAR_CORNER),
            (0.5, 1.0),
            (FAR_CORNER, FAR_CORNER),
            (1.0, 0.5),
            (FAR_CORNER, NEAR_CORNER),
        ],
        ElementKind::Text(_) | ElementKind::Picture(_) => &[(0.5, 0.0), (0.0, 0.5), (0.5, 1.0), (1.0, 0.5)],
        ElementKind::Shape(shape) if shape.kind == ShapeKind::Rectangle => {
            &[(0.5, 0.0), (0.0, 0.5), (0.5, 1.0), (1.0, 0.5)]
        }
        _ => &[],
    }
}
