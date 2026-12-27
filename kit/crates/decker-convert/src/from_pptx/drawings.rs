//! The ready-made shapes of PowerPoint that take curves, several paths or a tail out of their frame: callouts,
//! braces, stars, pies, cans. The simpler ones are in `presets.rs`.
//!
//! Lengths are in the units of the file, and a number of a shape (`adj`) is a share of 100 000, as there.

use super::pen::{Pen, Piece};
use super::presets::Sizes;

/// The paths of the ready-made shape `name`; `None` for one that is not drawn here.
pub(super) fn pieces(name: &str, sizes: &Sizes<'_, '_>) -> Option<Vec<Piece>> {
    let mut pen = Pen::new((sizes.width, sizes.height));
    let known = callout(name, sizes, &mut pen)
        || star(name, sizes, &mut pen)
        || bracket(name, sizes, &mut pen)
        || arrow(name, sizes, &mut pen)
        || cut(name, sizes, &mut pen)
        || straight(name, sizes, &mut pen)
        || sliced(name, sizes, &mut pen)
        || round(name, sizes, &mut pen)
        || solid(name, sizes, &mut pen)
        || cloud(name, sizes, &mut pen)
        || connector(name, sizes, &mut pen);
    known.then_some(pen.pieces)
}

/// The puffs of a cloud, around it: the radii of each arc in a frame of 43 200, where it starts and how far it goes.
const PUFFS: [[f64; 4]; 11] = [
    [6_753.0, 9_190.0, -11_429_249.0, 7_426_832.0],
    [5_333.0, 7_267.0, -8_646_143.0, 5_396_714.0],
    [4_365.0, 5_945.0, -8_748_475.0, 5_983_381.0],
    [4_857.0, 6_595.0, -7_859_164.0, 7_034_504.0],
    [5_333.0, 7_273.0, -4_722_533.0, 6_541_615.0],
    [6_775.0, 9_220.0, -2_776_035.0, 7_816_140.0],
    [5_785.0, 7_867.0, 37_501.0, 6_842_000.0],
    [6_752.0, 9_215.0, 1_347_096.0, 6_910_353.0],
    [7_720.0, 10_543.0, 3_974_558.0, 4_542_661.0],
    [4_360.0, 5_918.0, -16_496_525.0, 8_804_134.0],
    [4_345.0, 5_945.0, -14_809_710.0, 9_151_131.0],
];

/// The lines inside a cloud: where each starts, then its arc as in [`PUFFS`].
const FOLDS: [[f64; 6]; 11] = [
    [4_693.0, 26_177.0, 4_345.0, 5_945.0, 5_204_520.0, 1_585_770.0],
    [6_928.0, 34_899.0, 4_360.0, 5_918.0, 4_416_628.0, 686_848.0],
    [16_478.0, 39_090.0, 6_752.0, 9_215.0, 8_257_449.0, 844_866.0],
    [28_827.0, 34_751.0, 6_752.0, 9_215.0, 387_196.0, 959_901.0],
    [34_129.0, 22_954.0, 5_785.0, 7_867.0, -4_217_541.0, 4_255_042.0],
    [41_798.0, 15_354.0, 5_333.0, 7_273.0, 1_819_082.0, 1_665_090.0],
    [38_324.0, 5_426.0, 4_857.0, 6_595.0, -824_660.0, 891_534.0],
    [29_078.0, 3_952.0, 4_857.0, 6_595.0, -8_950_887.0, 1_091_722.0],
    [22_141.0, 4_720.0, 4_365.0, 5_945.0, -9_809_656.0, 1_061_181.0],
    [14_000.0, 5_192.0, 6_753.0, 9_190.0, -4_002_417.0, 739_161.0],
    [4_127.0, 15_789.0, 6_753.0, 9_190.0, 9_459_261.0, 711_490.0],
];

/// A cloud, and a thought: a cloud with three bubbles toward a place.
fn cloud(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    if !matches!(name, "cloud" | "cloudCallout") {
        return false;
    }
    let (w, h) = (sizes.width, sizes.height);
    // The arcs are those of a square, drawn as wide and high as it: the shape follows its frame.
    const SQUARE: f64 = 43_200.0;
    let mut own = Pen::new((SQUARE, SQUARE));
    own.start(3_900.0, 14_370.0);
    for [rx, ry, from, sweep] in PUFFS {
        own.arc(rx, ry, from / 60_000.0, sweep / 60_000.0);
    }
    own.close();
    for [x, y, rx, ry, from, sweep] in FOLDS {
        own.piece(x, y, false, true).arc(rx, ry, from / 60_000.0, sweep / 60_000.0);
    }
    pen.pieces.append(&mut own.pieces);
    if name == "cloudCallout" {
        let short = w.min(h) / 21_600.0;
        let (dx, dy) = (w * sizes.of("adj1", -20_833.0), h * sizes.of("adj2", 62_500.0));
        let tip = (w / 2.0 + dx, h / 2.0 + dy);
        // From the tip to where the ellipse of the frame is on the way to it.
        let toward = (w / 2.0 * dy).atan2(h / 2.0 * dx);
        let (x, y) = (w / 2.0 * (1.0 + toward.cos()) - tip.0, h / 2.0 * (1.0 + toward.sin()) - tip.1);
        let long = x.hypot(y).max(1.0);
        let third = (long - 6_600.0 * short) / 3.0;
        for (radius, far) in
            [(600.0, 0.0), (1_200.0, third - 1_800.0 * short), (1_800.0, 4_800.0 * short + 2.0 * third)]
        {
            let radius = radius * short;
            pen.ellipse((tip.0 + far * x / long, tip.1 + far * y / long), (radius, radius), true, true);
        }
    }
    true
}

/// The connectors with corners or curves. A curved one goes through the middles of the sides of the one with corners.
fn connector(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let at = |name: &str, side: f64| side * sizes.of(name, 50_000.0);
    let (curved, corners) = match name.strip_prefix("bent").map(|rest| (false, rest)) {
        Some(found) => found,
        None => match name.strip_prefix("curved") {
            Some(rest) => (true, rest),
            None => return false,
        },
    };
    let places = match corners {
        "Connector2" => vec![(w, 0.0)],
        "Connector3" => vec![(at("adj1", w), 0.0), (at("adj1", w), h)],
        "Connector4" => {
            let (x, y) = (at("adj1", w), at("adj2", h));
            vec![(x, 0.0), (x, y), (w, y)]
        }
        "Connector5" => {
            let (x, y, last) = (at("adj1", w), at("adj2", h), at("adj3", w));
            vec![(x, 0.0), (x, y), (last, y), (last, h)]
        }
        _ => return false,
    };
    pen.piece(0.0, 0.0, false, true);
    if !curved {
        pen.lines(&places).line(w, h);
        return true;
    }
    let middle = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let mut from = (0.0, 0.0);
    for (rank, corner) in places.iter().enumerate() {
        let to = places.get(rank + 1).map_or((w, h), |next| middle(*corner, *next));
        pen.curve(middle(from, *corner), middle(*corner, to), to);
        from = to;
    }
    true
}

/// A callout: a rectangle or an ellipse with a tail to a place that is most often out of the frame.
fn callout(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let (dx, dy) = (w * sizes.of("adj1", -20_833.0), h * sizes.of("adj2", 62_500.0));
    let tip = (w / 2.0 + dx, h / 2.0 + dy);
    let radius = match name {
        "wedgeRectCallout" => 0.0,
        "wedgeRoundRectCallout" => sizes.length("adj3", 16_667.0, 0.5),
        "wedgeEllipseCallout" => {
            // The tail leaves the ellipse eleven degrees on each side of where it points.
            let toward = (dy * w).atan2(dx * h);
            let on = |angle: f64| (w / 2.0 * (1.0 + angle.cos()), h / 2.0 * (1.0 + angle.sin()));
            let aside = 11f64.to_radians();
            let (first, last) = (toward + aside, toward - aside);
            let seen = |angle: f64| (h * angle.sin()).atan2(w * angle.cos()).to_degrees();
            let (x, y) = on(first);
            pen.start(tip.0, tip.1).line(x, y);
            pen.arc(w / 2.0, h / 2.0, seen(first), (seen(last) - seen(first)).rem_euclid(360.0)).close();
            return true;
        }
        _ => return false,
    };
    // The side the tail leaves from, and the half of that side.
    let stands = dy.abs() - (dx * h / w).abs() > 0.0;
    let share = |positive: bool| if positive { (7.0 / 12.0, 10.0 / 12.0) } else { (2.0 / 12.0, 5.0 / 12.0) };
    let ((x1, x2), (y1, y2)) = (share(dx > 0.0), share(dy > 0.0));
    let ((x1, x2), (y1, y2)) = ((x1 * w, x2 * w), (y1 * h, y2 * h));
    let r = radius;
    pen.start(0.0, r).arc(r, r, 180.0, 90.0);
    if stands && dy <= 0.0 {
        pen.lines(&[(x1, 0.0), tip, (x2, 0.0)]);
    }
    pen.line(w - r, 0.0).arc(r, r, 270.0, 90.0);
    if !stands && dx > 0.0 {
        pen.lines(&[(w, y1), tip, (w, y2)]);
    }
    pen.line(w, h - r).arc(r, r, 0.0, 90.0);
    if stands && dy > 0.0 {
        pen.lines(&[(x2, h), tip, (x1, h)]);
    }
    pen.line(r, h).arc(r, r, 90.0, 90.0);
    if !stands && dx <= 0.0 {
        pen.lines(&[(0.0, y2), tip, (0.0, y1)]);
    }
    pen.close();
    true
}

/// A star of any number of points, or a sun.
fn star(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    // How many points, how far in its corners are (half of 100 000: on the tips), and how much the circle of the tips
    // is wider and higher than the frame, which some do not fill to its four sides.
    let (points, usual, wider, higher) = match name {
        "star4" => (4, 12_500.0, 1.0, 1.0),
        "star5" => (5, 19_098.0, 1.05146, 1.10557),
        "star6" => (6, 28_868.0, 1.1547, 1.0),
        "star7" => (7, 34_601.0, 1.02572, 1.0521),
        "star8" => (8, 37_500.0, 1.0, 1.0),
        "star10" => (10, 42_533.0, 1.05146, 1.0),
        "star12" => (12, 37_500.0, 1.0, 1.0),
        "star16" => (16, 37_500.0, 1.0, 1.0),
        "star24" => (24, 37_500.0, 1.0, 1.0),
        "star32" => (32, 37_500.0, 1.0, 1.0),
        "sun" => {
            sun(sizes, pen);
            return true;
        }
        _ => return false,
    };
    let inner = 2.0 * sizes.of("adj", usual).clamp(0.0, 0.5);
    let (rx, ry) = (w / 2.0 * wider, h / 2.0 * higher);
    let corners: Vec<(f64, f64)> = (0..2 * points)
        .map(|at| {
            let (sine, cosine) = (std::f64::consts::PI * f64::from(at) / f64::from(points)).sin_cos();
            let far = if at % 2 == 0 { 1.0 } else { inner };
            (w / 2.0 + rx * far * sine, ry * (1.0 - far * cosine))
        })
        .collect();
    pen.start(corners[0].0, corners[0].1).lines(&corners[1..]).close();
    true
}

/// A disk and its eight rays.
fn sun(sizes: &Sizes<'_, '_>, pen: &mut Pen) {
    let (w, h) = (sizes.width, sizes.height);
    let disk = 0.5 - sizes.of("adj", 25_000.0).clamp(0.125, 0.46875);
    pen.ellipse((w / 2.0, h / 2.0), (w * disk, h * disk), true, true);
    // The places of a ray, in shares of the frame, by the sine and the cosine of an angle of 22.5 degrees.
    let (near, far) = ((0.5 - disk * 30_274.0 / 32_768.0) * 0.75, (0.5 - disk * 12_540.0 / 32_768.0) * 0.75);
    let straight = [(0.0, 0.5), (near, far + 0.125), (near, 0.875 - far)];
    let (corner, one, other) = (3_163.0 / 21_600.0, near + 0.03662, far + 0.03662);
    let aslant = [(corner, corner), (one, other), (other, one)];
    for turn in 0..4 {
        for ray in [straight, aslant] {
            let [first, rest @ ..] = ray.map(|(x, y)| {
                let (x, y) = (0..turn).fold((x, y), |(x, y), _| (1.0 - y, x));
                (x * w, y * h)
            });
            pen.start(first.0, first.1).lines(&rest).close();
        }
    }
}

/// The braces and the brackets, alone or in pairs: lines that are not closed, with a fill behind them when there is one.
fn bracket(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let short = w.min(h);
    // The line of the right side: how wide it is, the height of its curves, and where its point is.
    let brace = matches!(name, "leftBrace" | "rightBrace" | "bracePair");
    let (width, curve, middle) = match name {
        "leftBrace" | "rightBrace" => {
            let middle = sizes.of("adj2", 50_000.0).clamp(0.0, 1.0);
            let most = middle.min(1.0 - middle) / 2.0 * h;
            (w, (sizes.of("adj1", 8_333.0) * short).clamp(0.0, most), middle * h)
        }
        "leftBracket" | "rightBracket" => (w, (sizes.of("adj", 8_333.0) * short).clamp(0.0, h / 2.0), h / 2.0),
        "bracePair" => {
            let curve = sizes.length("adj", 8_333.0, 0.25);
            (2.0 * curve, curve, h / 2.0)
        }
        "bracketPair" => {
            let curve = sizes.length("adj", 16_667.0, 0.5);
            (curve, curve, h / 2.0)
        }
        _ => return false,
    };
    let side = |pen: &mut Pen| {
        let from = w - width;
        if brace {
            let half = width / 2.0;
            pen.line(from, 0.0).arc(half, curve, 270.0, 90.0).line(from + half, middle - curve);
            pen.arc(half, curve, 180.0, -90.0).arc(half, curve, 270.0, -90.0);
            pen.line(from + half, h - curve).arc(half, curve, 0.0, 90.0);
        } else {
            pen.line(from, 0.0).arc(width, curve, 270.0, 90.0);
            pen.line(w, h - curve).arc(width, curve, 0.0, 90.0);
        }
    };
    let mut right = Pen::new((w, h));
    side(&mut right);
    let line = right.pieces.remove(0).nodes;
    let left: Vec<_> = line.iter().map(super::shapes::mirrored(true, false)).collect();
    let pair = name.ends_with("Pair");
    let whole = |nodes| Piece { nodes, closed: false, filled: false, stroked: true };
    if pair {
        // From the left side up to the right side, which goes down.
        let around =
            left.iter().rev().map(|node| decker_slides::PathNode { before: node.after, after: node.before, ..*node });
        let nodes = around.chain(line.iter().copied()).collect();
        pen.pieces.push(Piece { nodes, closed: true, filled: true, stroked: false });
        pen.pieces.extend([whole(left), whole(line)]);
    } else {
        let line = if name.starts_with("left") { left } else { line };
        pen.pieces.push(Piece { nodes: line.clone(), closed: true, filled: true, stroked: false });
        pen.pieces.push(whole(line));
    }
    true
}

/// The arrows that turn, and those with stripes or a notch.
fn arrow(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let short = w.min(h);
    match name {
        "stripedRightArrow" => {
            let half = h * sizes.of("adj1", 50_000.0).clamp(0.0, 1.0) / 2.0;
            let neck = w - (sizes.of("adj2", 50_000.0) * short).clamp(0.0, 0.84375 * w);
            let (top, bottom) = (h / 2.0 - half, h / 2.0 + half);
            for (from, to) in [(0.0, short / 32.0), (short / 16.0, short / 8.0)] {
                pen.start(from, top).lines(&[(to, top), (to, bottom), (from, bottom)]).close();
            }
            let from = short * 5.0 / 32.0;
            pen.start(from, top);
            pen.lines(&[(neck, top), (neck, 0.0), (w, h / 2.0), (neck, h), (neck, bottom), (from, bottom)]).close();
        }
        "notchedRightArrow" => {
            let half = h * sizes.of("adj1", 50_000.0).clamp(0.0, 1.0) / 2.0;
            let head = (sizes.of("adj2", 50_000.0) * short).clamp(0.0, w);
            let (neck, notch) = (w - head, half * head / (h / 2.0));
            let (top, bottom) = (h / 2.0 - half, h / 2.0 + half);
            pen.start(0.0, top).lines(&[(neck, top), (neck, 0.0), (w, h / 2.0), (neck, h)]);
            pen.lines(&[(neck, bottom), (0.0, bottom), (notch, h / 2.0)]).close();
        }
        "bentUpArrow" => {
            let thick = sizes.length("adj1", 25_000.0, 0.5);
            let half = sizes.length("adj2", 25_000.0, 0.5);
            let neck = sizes.length("adj3", 25_000.0, 0.5);
            let middle = w - half;
            let (left, right, top) = (middle - thick / 2.0, middle + thick / 2.0, h - thick);
            pen.start(0.0, top).lines(&[(left, top), (left, neck), (middle - half, neck), (middle, 0.0)]);
            pen.lines(&[(w, neck), (right, neck), (right, h), (0.0, h)]).close();
        }
        "bentArrow" => {
            let half = sizes.length("adj2", 25_000.0, 0.5);
            let thick = sizes.length("adj1", 25_000.0, 2.0 * half / short);
            let neck = w - sizes.length("adj3", 25_000.0, 0.5);
            let top = half - thick / 2.0;
            let outer = (sizes.of("adj4", 43_750.0) * short).clamp(0.0, neck.min(h - top));
            let inner = (outer - thick).max(0.0);
            pen.start(0.0, h).line(0.0, top + outer).arc(outer, outer, 180.0, 90.0);
            pen.lines(&[(neck, top), (neck, 0.0), (w, half), (neck, 2.0 * half), (neck, top + thick)]);
            pen.line(thick + inner, top + thick).arc(inner, inner, 270.0, -90.0).line(thick, h).close();
        }
        _ => return false,
    }
    true
}

/// The rectangles with some of their corners cut or round.
fn cut(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let some = |name: &str, usual: f64| sizes.length(name, usual, 0.5);
    // The corners from the one at the top left, clockwise: how deep each is, and whether it is round.
    let (corners, round) = match name {
        "snip1Rect" => ([0.0, some("adj", 16_667.0), 0.0, 0.0], false),
        "round1Rect" => ([0.0, some("adj", 16_667.0), 0.0, 0.0], true),
        "snip2SameRect" => {
            let (top, bottom) = (some("adj1", 16_667.0), some("adj2", 0.0));
            ([top, top, bottom, bottom], false)
        }
        "snip2DiagRect" | "round2DiagRect" => {
            let snipped = name == "snip2DiagRect";
            let usual = if snipped { (0.0, 16_667.0) } else { (16_667.0, 0.0) };
            let (one, other) = (some("adj1", usual.0), some("adj2", usual.1));
            ([one, other, one, other], !snipped)
        }
        "octagon" => ([some("adj", 29_289.0); 4], false),
        _ => return false,
    };
    let [a, b, c, d] = corners;
    pen.start(0.0, a);
    let mut corner = |line: (f64, f64), deep: f64, from: f64, to: (f64, f64)| {
        if from != 180.0 {
            pen.line(line.0, line.1);
        }
        if round {
            pen.arc(deep, deep, from, 90.0);
        } else if deep > 0.0 {
            pen.line(to.0, to.1);
        }
    };
    corner((0.0, a), a, 180.0, (a, 0.0));
    corner((w - b, 0.0), b, 270.0, (w, b));
    corner((w, h - c), c, 0.0, (w - c, h));
    corner((d, h), d, 90.0, (0.0, h - d));
    pen.close();
    true
}

/// The corner, the half frame, and the shapes with straight sides whose corners are at fixed places.
fn straight(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let short = w.min(h);
    match name {
        "corner" => {
            let (low, side) = (sizes.of("adj1", 50_000.0), sizes.of("adj2", 50_000.0));
            let (top, side) = (h - (low * short).clamp(0.0, h), (side * short).clamp(0.0, w));
            pen.start(0.0, 0.0).lines(&[(side, 0.0), (side, top), (w, top), (w, h), (0.0, h)]).close();
            true
        }
        "halfFrame" => {
            let side = (sizes.of("adj2", 33_333.0) * short).clamp(0.0, w);
            let top = (sizes.of("adj1", 33_333.0) * short).clamp(0.0, h - h * side / w);
            let (right, bottom) = (w - top * w / h, h - h * side / w);
            pen.start(0.0, 0.0).lines(&[(w, 0.0), (right, top), (side, top), (side, bottom), (0.0, h)]).close();
            true
        }
        "flowChartManualInput" => polygon(pen, (w, h), &[(0.0, 0.2), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "flowChartManualOperation" => polygon(pen, (w, h), &[(0.0, 0.0), (1.0, 0.0), (0.8, 1.0), (0.2, 1.0)]),
        "flowChartPreparation" => {
            polygon(pen, (w, h), &[(0.0, 0.5), (0.2, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.2, 1.0)])
        }
        "flowChartOffpageConnector" => {
            polygon(pen, (w, h), &[(0.0, 0.0), (1.0, 0.0), (1.0, 0.8), (0.5, 1.0), (0.0, 0.8)])
        }
        "lightningBolt" => {
            let of = |x: f64, y: f64| (x / 21_600.0, y / 21_600.0);
            let places = [
                of(8_472.0, 0.0),
                of(12_860.0, 6_080.0),
                of(11_050.0, 6_797.0),
                of(16_577.0, 12_007.0),
                of(14_767.0, 12_877.0),
                of(21_600.0, 21_600.0),
                of(10_012.0, 14_915.0),
                of(12_222.0, 13_987.0),
                of(5_022.0, 9_705.0),
                of(7_602.0, 8_382.0),
                of(0.0, 3_890.0),
            ];
            polygon(pen, (w, h), &places)
        }
        _ => false,
    }
}

/// A shape with straight sides, by its corners in shares of the frame.
fn polygon(pen: &mut Pen, (w, h): (f64, f64), corners: &[(f64, f64)]) -> bool {
    let [first, rest @ ..] = corners else { return false };
    let rest: Vec<(f64, f64)> = rest.iter().map(|(x, y)| (x * w, y * h)).collect();
    pen.start(first.0 * w, first.1 * h).lines(&rest).close();
    true
}

/// The pies, the chords, the arcs and the bands: a part of the ellipse of the frame.
fn sliced(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (rx, ry) = (sizes.width / 2.0, sizes.height / 2.0);
    let angle = |name: &str, usual: f64| (sizes.raw(name, usual) / 60_000.0).rem_euclid(360.0);
    let (from, to) = match name {
        "arc" => (angle("adj1", 16_200_000.0), angle("adj2", 0.0)),
        "pie" => (angle("adj1", 0.0), angle("adj2", 16_200_000.0)),
        "chord" => (angle("adj1", 2_700_000.0), angle("adj2", 16_200_000.0)),
        "blockArc" => (angle("adj1", 10_800_000.0), angle("adj2", 0.0)),
        _ => return false,
    };
    let sweep = (to - from).rem_euclid(360.0);
    // The place on an ellipse of an angle seen from its center.
    let on = |(across, down): (f64, f64), seen: f64| {
        let (sine, cosine) = seen.to_radians().sin_cos();
        let (sine, cosine) = (across * sine).atan2(down * cosine).sin_cos();
        (rx + across * cosine, ry + down * sine)
    };
    let (x, y) = on((rx, ry), from);
    pen.piece(x, y, true, name != "arc").arc(rx, ry, from, sweep);
    if name == "blockArc" {
        let thick = sizes.length("adj3", 25_000.0, 0.5);
        let inner = ((rx - thick).max(0.0), (ry - thick).max(0.0));
        let (x, y) = on(inner, to);
        pen.line(x, y).arc(inner.0, inner.1, to, -sweep);
    } else if name != "chord" {
        pen.line(rx, ry);
    }
    pen.close();
    if name == "arc" {
        pen.piece(x, y, false, true).arc(rx, ry, from, sweep);
    }
    true
}

/// What is made of circles: a ring, a face, a heart.
fn round(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    let (rx, ry) = (w / 2.0, h / 2.0);
    match name {
        "donut" => {
            let thick = sizes.length("adj", 25_000.0, 0.5);
            // The fill goes around, then back inside; the two circles have the line.
            pen.piece(0.0, ry, true, false).arc(rx, ry, 180.0, 360.0);
            pen.line(thick, ry).arc(rx - thick, ry - thick, 180.0, -360.0).close();
            pen.ellipse((rx, ry), (rx, ry), false, true);
            pen.ellipse((rx, ry), (rx - thick, ry - thick), false, true);
        }
        "frame" => {
            let thick = sizes.length("adj1", 12_500.0, 0.5);
            let outer = [(w, 0.0), (w, h), (0.0, h)];
            let inner = [(thick, h - thick), (w - thick, h - thick), (w - thick, thick)];
            pen.piece(0.0, 0.0, true, false).lines(&outer).lines(&[(0.0, 0.0), (thick, thick)]);
            pen.lines(&inner).line(thick, thick).close();
            pen.piece(0.0, 0.0, false, true).lines(&outer).close();
            pen.piece(thick, thick, false, true).lines(&inner).close();
        }
        "teardrop" => {
            // The point goes from the ellipse (0) through the corner of the frame (1) to as far again.
            let point = sizes.of("adj", 100_000.0).clamp(0.0, 2.0);
            let (x, y) = (rx * (1.0 + point), ry * (1.0 - point));
            pen.start(0.0, ry).arc(rx, ry, 180.0, 90.0);
            pen.quadratic(((rx + x) / 2.0, 0.0), (x, y)).quadratic((w, (ry + y) / 2.0), (w, ry));
            pen.arc(rx, ry, 0.0, 180.0).close();
        }
        "flowChartConnector" => {
            pen.ellipse((rx, ry), (rx, ry), true, true);
        }
        "flowChartDelay" => {
            pen.start(0.0, 0.0).line(rx, 0.0).arc(rx, ry, 270.0, 180.0).line(0.0, h).close();
        }
        "flowChartDocument" => {
            let bottom = h * 17_322.0 / 21_600.0;
            pen.start(0.0, 0.0).lines(&[(w, 0.0), (w, bottom)]);
            pen.curve((rx, bottom), (rx, h * 23_922.0 / 21_600.0), (0.0, h * 20_172.0 / 21_600.0)).close();
        }
        "smileyFace" => {
            let of = |x: f64, y: f64| (x * w / 21_600.0, y * h / 21_600.0);
            pen.ellipse((rx, ry), (rx, ry), true, true);
            for eye in [7_340.0, 14_260.0] {
                pen.ellipse(of(eye, 7_570.0), of(1_125.0, 1_125.0), true, true);
            }
            let smile = h * sizes.of("adj", 4_653.0).clamp(-0.04653, 0.04653);
            let (x, y) = of(4_969.0, 16_515.0);
            pen.piece(x, y - smile, false, true).quadratic((rx, y + 3.0 * smile), (w - x, y - smile));
        }
        "heart" => {
            let (far, near) = (w * 49.0 / 48.0, w * 10.0 / 48.0);
            let (dip, above) = (h / 4.0, -h / 3.0);
            pen.start(rx, dip).curve((rx + near, above), (rx + far, dip), (rx, h));
            pen.curve((rx - far, dip), (rx - near, above), (rx, dip)).close();
        }
        _ => return false,
    }
    true
}

/// What looks like a solid: a can, a cube.
fn solid(name: &str, sizes: &Sizes<'_, '_>, pen: &mut Pen) -> bool {
    let (w, h) = (sizes.width, sizes.height);
    match name {
        "can" | "flowChartMagneticDisk" => {
            let lid =
                if name == "can" { (sizes.of("adj", 25_000.0) * w.min(h) / 2.0).clamp(0.0, h / 4.0) } else { h / 6.0 };
            pen.start(0.0, lid).arc(w / 2.0, lid, 180.0, 180.0).line(w, h - lid).arc(w / 2.0, lid, 0.0, 180.0).close();
            pen.piece(0.0, lid, false, true).arc(w / 2.0, lid, 180.0, -180.0);
        }
        "cube" => {
            let deep = sizes.length("adj", 25_000.0, 1.0);
            pen.start(0.0, deep).lines(&[(deep, 0.0), (w, 0.0), (w, h - deep), (w - deep, h), (0.0, h)]).close();
            pen.piece(0.0, deep, false, true).lines(&[(w - deep, deep), (w - deep, h)]);
            pen.piece(w - deep, deep, false, true).line(w, 0.0);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::presets::tests::sizes;
    use super::*;

    /// The pieces of a shape of 200 by 100, with some of its numbers.
    fn of(name: &str, guides: &str) -> Vec<Piece> {
        sizes(name, guides, |sizes| pieces(name, sizes)).unwrap_or_else(|| panic!("{name} is not drawn"))
    }

    /// The places of a piece, in shares of the frame.
    fn places(piece: &Piece) -> Vec<(f64, f64)> {
        piece.nodes.iter().map(|node| (node.point.x, node.point.y)).collect()
    }

    #[test]
    fn a_callout_points_to_a_place_out_of_its_frame() {
        let below = of("wedgeRectCallout", "");
        assert!(places(&below[0]).contains(&(0.29167, 1.125)), "{below:?}");
        let left = "<a:gd name=\"adj1\" fmla=\"val -70000\"/><a:gd name=\"adj2\" fmla=\"val 0\"/>";
        for name in ["wedgeRoundRectCallout", "wedgeEllipseCallout"] {
            assert!(places(&of(name, left)[0]).contains(&(-0.2, 0.5)), "{name}");
        }
    }

    #[test]
    fn a_brace_is_a_line_that_is_not_closed() {
        let brace = of("rightBrace", "<a:gd name=\"adj2\" fmla=\"val 25000\"/>");
        assert_eq!((brace[0].filled, brace[0].stroked), (true, false), "the fill, when there is one");
        assert!(!brace[1].closed && brace[1].stroked);
        assert!(places(&brace[1]).contains(&(1.0, 0.25)));
        assert!(places(&of("leftBrace", "")[1]).contains(&(0.0, 0.5)));
    }

    #[test]
    fn a_star_has_its_points_on_its_frame() {
        let star = of("star8", "");
        assert_eq!(star[0].nodes.len(), 16);
        for tip in [(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)] {
            assert!(places(&star[0]).contains(&tip), "{tip:?}");
        }
        assert_eq!(of("sun", "").len(), 9);
    }

    #[test]
    fn what_is_drawn_stays_in_its_frame() {
        for name in [
            "star4",
            "star5",
            "star6",
            "star7",
            "star10",
            "star12",
            "sun",
            "leftBracket",
            "bracePair",
            "bracketPair",
            "stripedRightArrow",
            "notchedRightArrow",
            "bentUpArrow",
            "bentArrow",
            "snip1Rect",
            "snip2SameRect",
            "snip2DiagRect",
            "round1Rect",
            "round2DiagRect",
            "octagon",
            "corner",
            "halfFrame",
            "flowChartManualInput",
            "flowChartManualOperation",
            "flowChartPreparation",
            "flowChartOffpageConnector",
            "lightningBolt",
            "blockArc",
            "arc",
            "pie",
            "chord",
            "donut",
            "frame",
            "flowChartConnector",
            "flowChartDelay",
            "flowChartDocument",
            "cloud",
            "smileyFace",
            "heart",
            "can",
            "flowChartMagneticDisk",
            "cube",
        ] {
            for (x, y) in of(name, "").iter().flat_map(places) {
                assert!((-0.002..=1.002).contains(&x) && (-0.002..=1.002).contains(&y), "{name}: {x}, {y}");
            }
        }
    }
}
