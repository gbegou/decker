//! A pen that draws the outlines of shapes as Office describes them: lines, curves and pieces of ellipses,
//! in the units of the file, kept as the paths of decker, in shares of the frame.

use decker_slides::{PathNode, Point};

/// One path of a shape: Office draws some shapes in several, which are filled and outlined apart.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Piece {
    /// Its nodes, in shares of the frame.
    pub nodes: Vec<PathNode>,
    /// Whether it comes back to its start.
    pub closed: bool,
    /// Whether it has the fill of the shape.
    pub filled: bool,
    /// Whether it has the outline of the shape.
    pub stroked: bool,
}

impl Piece {
    /// Whether it is filled, and goes around something.
    pub fn has_inside(&self) -> bool {
        let curved = self.nodes.iter().any(|node| node.before.is_some() || node.after.is_some());
        self.filled && (self.nodes.len() > 2 || curved)
    }

    /// The least and the most of its places, across and down.
    fn sides(&self) -> [f64; 4] {
        self.nodes.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |[left, top, right, bottom], node| {
            let Point { x, y } = node.point;
            [left.min(x), top.min(y), right.max(x), bottom.max(y)]
        })
    }

    /// Whether the rectangle around another path is inside that around this one.
    pub fn surrounds(&self, other: &Piece) -> bool {
        let ([left, top, right, bottom], [x, y, to_x, to_y]) = (self.sides(), other.sides());
        left < x && top < y && to_x < right && to_y < bottom
    }
}

/// A pen on a frame, and what it drew.
#[derive(Debug, Clone)]
pub(super) struct Pen {
    /// The width and the height of the frame, in the units the pen is told.
    size: (f64, f64),
    /// Where it is.
    at: (f64, f64),
    /// What it drew.
    pub pieces: Vec<Piece>,
}

impl Pen {
    /// A pen on a frame of `size`.
    pub fn new(size: (f64, f64)) -> Pen {
        Pen { size, at: (0.0, 0.0), pieces: Vec::new() }
    }

    /// Starts a path at a place, filled and outlined.
    pub fn start(&mut self, x: f64, y: f64) -> &mut Pen {
        self.piece(x, y, true, true)
    }

    /// Starts a path at a place, filled or not, outlined or not.
    pub fn piece(&mut self, x: f64, y: f64, filled: bool, stroked: bool) -> &mut Pen {
        self.pieces.push(Piece { filled, stroked, ..Piece::default() });
        self.line(x, y)
    }

    /// The path being drawn.
    fn nodes(&mut self) -> &mut Vec<PathNode> {
        if self.pieces.is_empty() {
            self.pieces.push(Piece { filled: true, stroked: true, ..Piece::default() });
        }
        let last = self.pieces.len() - 1;
        &mut self.pieces[last].nodes
    }

    /// A place in shares of the frame.
    fn share(&self, (x, y): (f64, f64)) -> Point {
        Point { x: fraction(x / self.size.0), y: fraction(y / self.size.1) }
    }

    /// A straight line to a place.
    pub fn line(&mut self, x: f64, y: f64) -> &mut Pen {
        let point = self.share((x, y));
        self.nodes().push(PathNode { point, before: None, after: None });
        self.at = (x, y);
        self
    }

    /// Straight lines through places.
    pub fn lines(&mut self, places: &[(f64, f64)]) -> &mut Pen {
        for (x, y) in places {
            self.line(*x, *y);
        }
        self
    }

    /// A cubic curve to `to`, pulled by `out` as it leaves and by `into` as it arrives.
    pub fn curve(&mut self, out: (f64, f64), into: (f64, f64), to: (f64, f64)) -> &mut Pen {
        let offset = |handle: Point, from: Point| {
            let offset = Point { x: fraction(handle.x - from.x), y: fraction(handle.y - from.y) };
            (offset != Point::default()).then_some(offset)
        };
        let (out, into, point) = (self.share(out), self.share(into), self.share(to));
        let nodes = self.nodes();
        if let Some(last) = nodes.last_mut() {
            last.after = offset(out, last.point);
        }
        nodes.push(PathNode { point, before: offset(into, point), after: None });
        self.at = to;
        self
    }

    /// A quadratic curve to `to`: the cubic whose handles are two thirds of the way to its control point.
    pub fn quadratic(&mut self, control: (f64, f64), to: (f64, f64)) -> &mut Pen {
        let toward =
            |from: (f64, f64)| (from.0 + (control.0 - from.0) * 2.0 / 3.0, from.1 + (control.1 - from.1) * 2.0 / 3.0);
        self.curve(toward(self.at), toward(to), to)
    }

    /// A piece of an ellipse of radii `rx` and `ry` from where the pen is: the angles, in degrees and clockwise, say
    /// where it is on the ellipse and how far it goes. They are those seen from the center, not those of the circle
    /// the ellipse is a view of.
    pub fn arc(&mut self, rx: f64, ry: f64, from: f64, sweep: f64) -> &mut Pen {
        if rx <= 0.0 || ry <= 0.0 || sweep == 0.0 {
            return self;
        }
        let of_circle = |seen: f64| {
            let (sine, cosine) = seen.to_radians().sin_cos();
            // Whole turns and quarters stay what they are.
            let turned = (rx * sine).atan2(ry * cosine).to_degrees();
            turned + ((seen - turned) / 360.0).round() * 360.0
        };
        let (start, end) = (of_circle(from), of_circle(from + sweep));
        let (sine, cosine) = start.to_radians().sin_cos();
        let center = (self.at.0 - rx * cosine, self.at.1 - ry * sine);
        let pieces = ((end - start).abs() / 90.0 - 1e-9).ceil().max(1.0);
        let step = (end - start) / pieces;
        let handle = 4.0 / 3.0 * (step.to_radians() / 4.0).tan();
        for piece in 0..pieces as usize {
            let (sine, cosine) = (start + step * piece as f64).to_radians().sin_cos();
            let (last_sine, last_cosine) = (start + step * (piece + 1) as f64).to_radians().sin_cos();
            let place = |x: f64, y: f64| (center.0 + rx * x, center.1 + ry * y);
            self.curve(
                place(cosine - handle * sine, sine + handle * cosine),
                place(last_cosine + handle * last_sine, last_sine - handle * last_cosine),
                place(last_cosine, last_sine),
            );
        }
        self
    }

    /// A whole ellipse around a place, filled or not, outlined or not.
    pub fn ellipse(&mut self, center: (f64, f64), (rx, ry): (f64, f64), filled: bool, stroked: bool) -> &mut Pen {
        self.piece(center.0 - rx, center.1, filled, stroked).arc(rx, ry, 180.0, 360.0).close()
    }

    /// Comes back to the start of the path. A curved way back ends on the first node: the two are one.
    pub fn close(&mut self) -> &mut Pen {
        let Some(piece) = self.pieces.last_mut() else { return self };
        piece.closed = true;
        if let [first, .., last] = piece.nodes.as_mut_slice() {
            if first.point == last.point {
                first.before = last.before;
                piece.nodes.pop();
            }
        }
        self
    }
}

/// A share kept to five decimals, as decker's export writes them.
pub(super) fn fraction(value: f64) -> f64 {
    (value * 100_000.0).round() / 100_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_of_an_ellipse_ends_on_its_axis() {
        let mut pen = Pen::new((200.0, 100.0));
        pen.start(0.0, 50.0).arc(100.0, 50.0, 180.0, 90.0);
        let [first, last] = pen.pieces[0].nodes.as_slice() else { panic!("one curve") };
        assert_eq!((last.point.x, last.point.y), (0.5, 0.0));
        // It leaves upward and arrives to the right.
        assert_eq!(first.after.map(|after| after.x), Some(0.0));
        assert_eq!(last.before.map(|before| before.y), Some(0.0));
    }

    #[test]
    fn a_whole_ellipse_is_four_nodes() {
        let mut pen = Pen::new((200.0, 100.0));
        pen.ellipse((100.0, 50.0), (100.0, 50.0), true, true);
        assert_eq!(pen.pieces[0].nodes.len(), 4);
        assert!(pen.pieces[0].closed && pen.pieces[0].nodes.iter().all(|node| node.before.is_some()));
    }
}
