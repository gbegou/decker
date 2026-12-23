//! Whether two pages show the same, and if not, what differs.

use typst::layout::{Frame, FrameItem, Page, Point};

/// Something drawn: what it is, and where, in hundredths of a point.
type Mark = (String, i64, i64);

/// Everything drawn in a frame, in order.
fn marks(frame: &Frame, from: Point, out: &mut Vec<Mark>) {
    for (place, item) in frame.items() {
        let at = from + *place;
        let what = match item {
            FrameItem::Group(group) => {
                // A turned or scaled group is taken as moved only: enough to compare it with itself.
                marks(&group.frame, at + Point::new(group.transform.tx, group.transform.ty), out);
                continue;
            }
            FrameItem::Text(text) => format!("{} {:?}", text.text, text.size),
            FrameItem::Shape(shape, _) => format!("shape {:?}", shape.geometry),
            FrameItem::Image(_, size, _) => format!("image {size:?}"),
            // What a link leads to is not seen.
            FrameItem::Link(..) | FrameItem::Tag(_) => continue,
        };
        let hundredths = |length: typst::layout::Abs| (length.to_pt() * 100.0).round() as i64;
        out.push((what, hundredths(at.x), hundredths(at.y)));
    }
}

/// How two stretches of pages compare.
#[derive(Debug, Clone, Default)]
pub struct Compared {
    /// How many pages show exactly the same.
    pub same: usize,
    /// How many show the same words and pictures, some of them elsewhere on the page.
    pub moved: usize,
    /// How many show something else.
    pub other: usize,
    /// The farthest a thing moved on a page that shows the same words, in points.
    pub farthest: f64,
    /// The first thing that differs, as each has it.
    pub first: Option<(usize, String, String)>,
}

/// Compares pages one by one.
pub fn compare(ours: &[Page], theirs: &[Page]) -> Compared {
    let mut found = Compared { other: ours.len().abs_diff(theirs.len()), ..Compared::default() };
    for (rank, (one, other)) in ours.iter().zip(theirs).enumerate() {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        marks(&one.frame, Point::zero(), &mut left);
        marks(&other.frame, Point::zero(), &mut right);
        left.push((format!("number {}", one.number), 0, 0));
        right.push((format!("number {}", other.number), 0, 0));
        if left == right {
            found.same += 1;
            continue;
        }
        // The order in which things are drawn is not seen.
        left.sort();
        right.sort();
        let words = |marks: &[Mark]| marks.iter().map(|mark| mark.0.clone()).collect::<Vec<_>>();
        if words(&left) == words(&right) {
            found.moved += 1;
            for (one, other) in left.iter().zip(&right) {
                let far = (one.1 - other.1).abs().max((one.2 - other.2).abs());
                found.farthest = found.farthest.max(far as f64 / 100.0);
            }
        } else {
            found.other += 1;
            let differ = left.iter().zip(&right).find(|(one, other)| one.0 != other.0);
            let said = |mark: Option<&Mark>| mark.map(|mark| mark.0.clone()).unwrap_or_default();
            found.first.get_or_insert((rank, said(differ.map(|pair| pair.0)), said(differ.map(|pair| pair.1))));
        }
    }
    found
}
