//! The outlines of PowerPoint's ready-made shapes, as paths.
//!
//! PowerPoint names a ready-made shape (`a:prstGeom prst="chevron"`) and keeps with it the
//! numbers its yellow handles change (`a:avLst`), as shares of 100 000. decker draws
//! rectangles, ellipses and lines; the other shapes people use most, and those SmartArt is
//! made of, become paths here, by the formulas of the standard (ECMA-376, `presetShapeDefinitions`).

use decker_slides::{PathNode, Point};
use roxmltree::Node;

use super::pen::Piece;
use super::xml::{descendant, number, A};

/// How far the handles of a quarter of a circle are from its ends, as a share of its radius.
const QUARTER: f64 = 0.552_284_75;

/// The numbers of a ready-made shape, and its size.
pub(super) struct Sizes<'a, 'input> {
    /// Its `a:prstGeom`.
    preset: Node<'a, 'input>,
    /// Its width, in any unit.
    pub width: f64,
    /// Its height, in the same unit.
    pub height: f64,
}

impl Sizes<'_, '_> {
    /// The number `name` of the shape as it is written, or `usual` when it says none.
    pub fn raw(&self, name: &str, usual: f64) -> f64 {
        let guide = self.preset.descendants().find(|node| node.attribute("name") == Some(name));
        let formula = guide.and_then(|guide| guide.attribute("fmla"));
        formula.and_then(|formula| formula.strip_prefix("val ")?.trim().parse().ok()).unwrap_or(usual)
    }

    /// The number `name` as a share, as it is.
    pub fn of(&self, name: &str, usual: f64) -> f64 {
        self.raw(name, usual) / 100_000.0
    }

    /// The number `name` as a length: a share, no more than `most`, of the shorter side.
    pub fn length(&self, name: &str, usual: f64, most: f64) -> f64 {
        self.share(name, usual, most) * self.width.min(self.height)
    }

    /// The number `name` as a share, no more than `most`.
    fn share(&self, name: &str, usual: f64, most: f64) -> f64 {
        (self.raw(name, usual) / 100_000.0).clamp(0.0, most.max(0.0))
    }

    /// The shorter side, as shares of the width and of the height.
    fn short(&self) -> (f64, f64) {
        let short = self.width.min(self.height);
        (short / self.width, short / self.height)
    }
}

/// The outline of the ready-made shape a node of properties names, its frame being `width`
/// by `height`: its paths, in shares of the frame. `None` for a shape that is not drawn.
pub(super) fn outline(properties: Node<'_, '_>, width: f64, height: f64) -> Option<Vec<Piece>> {
    let preset = descendant(properties, A, "prstGeom")?;
    let sizes = Sizes { preset, width: width.max(1.0), height: height.max(1.0) };
    let name = preset.attribute("prst")?;
    corners(name, &sizes)
        .map(|points| points.into_iter().map(corner).collect())
        .or_else(|| rounded(name, &sizes))
        .or_else(|| ring(name, &sizes))
        .map(|nodes| vec![Piece { nodes, closed: true, filled: true, stroked: true }])
        .or_else(|| super::drawings::pieces(name, &sizes))
}

/// A corner of a path.
fn corner((x, y): (f64, f64)) -> PathNode {
    PathNode { point: Point { x, y }, before: None, after: None }
}

/// The shapes with straight sides, by their corners.
fn corners(name: &str, sizes: &Sizes<'_, '_>) -> Option<Vec<(f64, f64)>> {
    let (sx, sy) = sizes.short();
    let points = match name {
        "triangle" | "flowChartExtract" => {
            let top = sizes.share("adj", 50_000.0, 1.0);
            vec![(top, 0.0), (1.0, 1.0), (0.0, 1.0)]
        }
        "flowChartMerge" => vec![(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)],
        "rtTriangle" => vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "diamond" | "flowChartDecision" => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
        "parallelogram" => {
            let slant = sizes.share("adj", 25_000.0, 1.0 / sx) * sx;
            vec![(slant, 0.0), (1.0, 0.0), (1.0 - slant, 1.0), (0.0, 1.0)]
        }
        "flowChartInputOutput" => vec![(0.2, 0.0), (1.0, 0.0), (0.8, 1.0), (0.0, 1.0)],
        "trapezoid" => {
            let slant = sizes.share("adj", 25_000.0, 0.5 / sx) * sx;
            vec![(slant, 0.0), (1.0 - slant, 0.0), (1.0, 1.0), (0.0, 1.0)]
        }
        "hexagon" => {
            let side = sizes.share("adj", 25_000.0, 0.5 / sx) * sx;
            vec![(side, 0.0), (1.0 - side, 0.0), (1.0, 0.5), (1.0 - side, 1.0), (side, 1.0), (0.0, 0.5)]
        }
        "pentagon" => vec![(0.5, 0.0), (1.0, 0.382), (0.809, 1.0), (0.191, 1.0), (0.0, 0.382)],
        "chevron" | "homePlate" => {
            let tip = sizes.share("adj", 50_000.0, 1.0 / sx) * sx;
            let mut points = vec![(0.0, 0.0), (1.0 - tip, 0.0), (1.0, 0.5), (1.0 - tip, 1.0), (0.0, 1.0)];
            if name == "chevron" {
                points.push((tip, 0.5));
            }
            points
        }
        "mathPlus" | "plus" => {
            let (share, usual) = if name == "plus" { ("adj", 25_000.0) } else { ("adj1", 23_520.0) };
            let value = sizes.share(share, usual, 0.5);
            // A sign of addition says how thick its strokes are, a cross how deep its corners.
            let (x, y) =
                if name == "plus" { (value * sx, value * sy) } else { ((1.0 - value) / 2.0, (1.0 - value) / 2.0) };
            cross(x, y)
        }
        _ => return arrow(name, sizes),
    };
    Some(points)
}

/// A cross whose corners are cut by `x` across and `y` down.
fn cross(x: f64, y: f64) -> Vec<(f64, f64)> {
    let (right, bottom) = (1.0 - x, 1.0 - y);
    vec![
        (x, 0.0),
        (right, 0.0),
        (right, y),
        (1.0, y),
        (1.0, bottom),
        (right, bottom),
        (right, 1.0),
        (x, 1.0),
        (x, bottom),
        (0.0, bottom),
        (0.0, y),
        (x, y),
    ]
}

/// The thick arrows: a shaft (`adj1`, its thickness) and a head (`adj2`, its length).
fn arrow(name: &str, sizes: &Sizes<'_, '_>) -> Option<Vec<(f64, f64)>> {
    let (sx, sy) = sizes.short();
    let along = if matches!(name, "upArrow" | "downArrow" | "upDownArrow") { sy } else { sx };
    let shaft = sizes.share("adj1", 50_000.0, 1.0);
    let head = |most: f64| sizes.share("adj2", 50_000.0, most / along) * along;
    let (top, bottom) = ((1.0 - shaft) / 2.0, (1.0 + shaft) / 2.0);
    // Drawn pointing right, then turned.
    let right = |head: f64| {
        let neck = 1.0 - head;
        vec![(0.0, top), (neck, top), (neck, 0.0), (1.0, 0.5), (neck, 1.0), (neck, bottom), (0.0, bottom)]
    };
    let both = |head: f64| {
        let neck = 1.0 - head;
        let mut points = vec![(0.0, 0.5), (head, 0.0), (head, top), (neck, top), (neck, 0.0), (1.0, 0.5)];
        points.extend([(neck, 1.0), (neck, bottom), (head, bottom), (head, 1.0)]);
        points
    };
    let turned = |points: Vec<(f64, f64)>, turn: fn((f64, f64)) -> (f64, f64)| points.into_iter().map(turn).collect();
    Some(match name {
        "rightArrow" => right(head(1.0)),
        "leftArrow" => turned(right(head(1.0)), |(x, y)| (1.0 - x, y)),
        "downArrow" => turned(right(head(1.0)), |(x, y)| (y, x)),
        "upArrow" => turned(right(head(1.0)), |(x, y)| (y, 1.0 - x)),
        "leftRightArrow" => both(head(0.5)),
        "upDownArrow" => turned(both(head(0.5)), |(x, y)| (y, x)),
        _ => return None,
    })
}

/// The rectangles with round corners.
fn rounded(name: &str, sizes: &Sizes<'_, '_>) -> Option<Vec<PathNode>> {
    let (sx, sy) = sizes.short();
    // The radius of the corners at the top and at the bottom, as shares of the shorter side.
    let (top, bottom) = match name {
        "roundRect" | "flowChartAlternateProcess" => {
            let radius = sizes.share("adj", 16_667.0, 0.5);
            (radius, radius)
        }
        "round2SameRect" => (sizes.share("adj1", 16_667.0, 0.5), sizes.share("adj2", 0.0, 0.5)),
        "flowChartTerminator" => (0.5, 0.5),
        _ => return None,
    };
    let mut nodes = Vec::new();
    // Each corner from the one at the top left, clockwise: where it is, and which way its
    // sides leave it.
    for (x, y, radius, starts_down) in
        [(0.0, 0.0, top, true), (1.0, 0.0, top, false), (1.0, 1.0, bottom, true), (0.0, 1.0, bottom, false)]
    {
        if radius == 0.0 {
            nodes.push(corner((x, y)));
            continue;
        }
        let (rx, ry) = (radius * sx, radius * sy);
        let (inward_x, inward_y) = (if x == 0.0 { rx } else { -rx }, if y == 0.0 { ry } else { -ry });
        let on_side = (Point { x, y: y + inward_y }, Point { x: 0.0, y: -inward_y * QUARTER });
        let on_edge = (Point { x: x + inward_x, y }, Point { x: -inward_x * QUARTER, y: 0.0 });
        let (first, second) = if starts_down { (on_side, on_edge) } else { (on_edge, on_side) };
        nodes.push(PathNode { point: first.0, before: None, after: Some(first.1) });
        nodes.push(PathNode { point: second.0, before: Some(second.1), after: None });
    }
    Some(nodes)
}

/// The round arrows of the cycles of SmartArt: a band around a circle that ends in a head.
fn ring(name: &str, sizes: &Sizes<'_, '_>) -> Option<Vec<PathNode>> {
    let angle = |name: &str, usual: f64| (sizes.raw(name, usual) / 60_000.0).rem_euclid(360.0);
    let (from, to, thick, head) = match name {
        "circularArrow" => {
            let head = sizes.share("adj5", 12_500.0, 0.25);
            (angle("adj4", 10_800_000.0), angle("adj3", 20_457_681.0), sizes.share("adj1", 12_500.0, 0.25), head)
        }
        "leftCircularArrow" => {
            let head = sizes.share("adj5", 12_500.0, 0.25);
            // Its band runs back from where it starts to its head.
            (angle("adj4", 0.0), angle("adj3", 11_942_319.0), sizes.share("adj1", 12_500.0, 0.25), -head)
        }
        _ => return None,
    };
    let (sx, sy) = sizes.short();
    // The band of a round arrow runs in the middle of the room its head takes.
    let outer = 0.5 - (head.abs() - thick / 2.0).max(0.0);
    let inner = outer - thick;
    let sweep = if head < 0.0 { -(from - to).rem_euclid(360.0) } else { (to - from).rem_euclid(360.0) };
    // `at`: the place at an angle, on a circle of a radius given as a share of the shorter side.
    let at = |degrees: f64, radius: f64| {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        (0.5 + radius * sx * cosine, 0.5 + radius * sy * sine)
    };
    let mut nodes = arc(from, sweep, outer, &at);
    let middle = (outer + inner) / 2.0;
    // The head is as long as it is wide, along the circle.
    let ahead = (head / middle.max(0.05)).to_degrees();
    nodes.extend([
        corner(at(from + sweep, middle + head.abs())),
        corner(at(from + sweep + ahead, middle)),
        corner(at(from + sweep, middle - head.abs())),
    ]);
    nodes.extend(arc(from + sweep, -sweep, inner, &at));
    Some(nodes)
}

/// The nodes of an arc of a circle, from an angle over a sweep, in pieces of at most a quarter.
fn arc(from: f64, sweep: f64, radius: f64, at: &dyn Fn(f64, f64) -> (f64, f64)) -> Vec<PathNode> {
    let pieces = (sweep.abs() / 90.0).ceil().max(1.0);
    let step = sweep / pieces;
    // How long the handles of a piece are, as a share of the radius.
    let handle = 4.0 / 3.0 * (step.to_radians() / 4.0).tan() * radius;
    let center = at(0.0, 0.0);
    let toward = |degrees: f64, length: f64| {
        let (x, y) = at(degrees + 90.0, length);
        Point { x: x - center.0, y: y - center.1 }
    };
    (0..=pieces as usize)
        .map(|piece| {
            let degrees = from + step * piece as f64;
            let (x, y) = at(degrees, radius);
            PathNode {
                point: Point { x, y },
                before: (piece > 0).then(|| toward(degrees, -handle)),
                after: (piece < pieces as usize).then(|| toward(degrees, handle)),
            }
        })
        .collect()
}

/// The size of a shape's frame as the file writes it (`a:ext`), to know its proportions.
pub(super) fn frame_size(properties: Node<'_, '_>) -> (f64, f64) {
    let extent = descendant(properties, A, "xfrm").and_then(|xfrm| descendant(xfrm, A, "ext"));
    let side = |name: &str| extent.and_then(|extent| number(extent, name)).filter(|side| *side > 0.0).unwrap_or(1.0);
    (side("cx"), side("cy"))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::xml::P;
    use super::*;

    /// The outline of a ready-made shape of 200 by 100, with some of its numbers.
    fn of(name: &str, guides: &str) -> Option<Vec<PathNode>> {
        preset(name, guides, |root| outline(root, 200.0, 100.0)).map(|mut pieces| pieces.remove(0).nodes)
    }

    /// What `make` does with the numbers of a ready-made shape of 200 by 100.
    pub fn sizes<R>(name: &str, guides: &str, make: impl Fn(&Sizes<'_, '_>) -> R) -> R {
        preset(name, guides, |root| {
            let preset = descendant(root, A, "prstGeom").expect("a shape");
            make(&Sizes { preset, width: 200.0, height: 100.0 })
        })
    }

    /// What `make` does with the properties of a ready-made shape.
    fn preset<R>(name: &str, guides: &str, make: impl Fn(Node<'_, '_>) -> R) -> R {
        let text = format!(
            "<p:spPr xmlns:p=\"{P}\" xmlns:a=\"{A}\"><a:prstGeom prst=\"{name}\"><a:avLst>{guides}</a:avLst></a:prstGeom>\
             </p:spPr>"
        );
        let tree = roxmltree::Document::parse(&text).expect("well formed");
        make(tree.root_element())
    }

    /// The points of an outline.
    fn points(nodes: &[PathNode]) -> Vec<(f64, f64)> {
        nodes.iter().map(|node| (node.point.x, node.point.y)).collect()
    }

    #[test]
    fn the_numbers_of_a_shape_are_shares_of_its_shorter_side() {
        let arrow = of("rightArrow", "<a:gd name=\"adj2\" fmla=\"val 100000\"/>").expect("an outline");
        // The head is as long as the arrow is high: half its width.
        assert_eq!(points(&arrow)[1], (0.5, 0.25));
        let chevron = of("chevron", "").expect("an outline");
        assert_eq!(points(&chevron), [(0.0, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.0, 1.0), (0.25, 0.5)]);
        let round = of("roundRect", "<a:gd name=\"adj\" fmla=\"val 50000\"/>").expect("an outline");
        assert_eq!(points(&round)[..3], [(0.0, 0.5), (0.25, 0.0), (0.75, 0.0)]);
        assert!(round[0].after.is_some() && round[0].before.is_none());
        assert_eq!(of("cloud", ""), None);
    }

    #[test]
    fn every_outline_stays_in_its_frame() {
        for name in [
            "triangle",
            "diamond",
            "parallelogram",
            "trapezoid",
            "hexagon",
            "pentagon",
            "homePlate",
            "plus",
            "mathPlus",
            "leftArrow",
            "upArrow",
            "downArrow",
            "leftRightArrow",
            "upDownArrow",
            "round2SameRect",
            "blockArc",
            "circularArrow",
            "leftCircularArrow",
            "flowChartTerminator",
        ] {
            for (x, y) in points(&of(name, "").expect("an outline")) {
                assert!((-0.02..=1.02).contains(&x) && (-0.02..=1.02).contains(&y), "{name}: {x}, {y}");
            }
        }
    }
}
