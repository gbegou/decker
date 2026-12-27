//! The room above, under and between the lines of a paragraph (`a:spcBef`, `a:spcAft`, `a:lnSpc`).
//!
//! PowerPoint gives it in points, or as a share of the height of a line, which changes with the size of the text.
//! decker has points for the first two and a share for the last: a room is settled once the size is known. Each level of
//! a list has its own; decker has one for a placeholder, so a paragraph of another level or another size says its own.

use decker_slides::{Paragraph, PlaceholderStyle};
use roxmltree::Node;

use super::xml::{child, number, A};

/// How high a line is, for letters one point high: about that of the fonts of Office.
const LINE: f64 = 1.2;

/// The size of a text that says none, in points.
const SIZE: f64 = 18.0;

/// From how many points on a room that follows from the size of the text is worth saying in a paragraph.
const SEEN: f64 = 1.0;

/// A room, as PowerPoint gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Room {
    /// In points.
    Points(f64),
    /// As a share of the height of a line.
    Share(f64),
}

impl Room {
    /// What a child of the properties of a paragraph says.
    fn of(properties: Node<'_, '_>, tag: &str) -> Option<Room> {
        let said = child(properties, A, tag)?;
        let points = child(said, A, "spcPts").and_then(|points| number(points, "val"));
        let share = || child(said, A, "spcPct").and_then(|share| share_of(share.attribute("val")?));
        points.map(|points| Room::Points(points / 100.0)).or_else(|| share().map(Room::Share))
    }

    /// The room in points, for a text of a size.
    fn points(self, size: f64) -> f64 {
        let points = match self {
            Room::Points(points) => points,
            Room::Share(share) => share * size * LINE,
        };
        (points * 10.0).round() / 10.0
    }

    /// The room as a share of the height of a line, for a text of a size.
    fn share(self, size: f64) -> f64 {
        let share = match self {
            Room::Points(points) => points / (size * LINE),
            Room::Share(share) => share,
        };
        (share * 100.0).round() / 100.0
    }
}

/// A share, in thousandths of a percent, or as `90%`.
fn share_of(value: &str) -> Option<f64> {
    match value.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok().map(|percent| percent / 100.0),
        None => value.parse::<f64>().ok().map(|thousandths| thousandths / 100_000.0),
    }
}

/// The room around a paragraph; `None` for what is not said.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Spaces {
    /// Above it.
    before: Option<Room>,
    /// Under it.
    after: Option<Room>,
    /// From one line to the next.
    lines: Option<Room>,
}

impl Spaces {
    /// What the properties of a paragraph or of a level say.
    fn of(properties: Option<Node<'_, '_>>) -> Spaces {
        let room = |tag| properties.and_then(|properties| Room::of(properties, tag));
        Spaces { before: room("spcBef"), after: room("spcAft"), lines: room("lnSpc") }
    }

    /// These, with what they do not say taken from others.
    fn over(self, base: Spaces) -> Spaces {
        Spaces {
            before: self.before.or(base.before),
            after: self.after.or(base.after),
            lines: self.lines.or(base.lines),
        }
    }
}

/// The room around the paragraphs of each level of a list style.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Levels([Spaces; 9]);

impl Levels {
    /// What a list style says (`a:lstStyle`, a style of the master).
    pub fn of(list: Option<Node<'_, '_>>) -> Levels {
        let level = |rank: usize| Spaces::of(list.and_then(|list| child(list, A, &format!("lvl{}pPr", rank + 1))));
        Levels(std::array::from_fn(level))
    }

    /// These, with what they do not say taken from others.
    pub fn over(self, base: Levels) -> Levels {
        Levels(std::array::from_fn(|rank| self.0[rank].over(base.0[rank])))
    }

    /// A style without the room that the first level says itself.
    pub fn unsaid(self, style: PlaceholderStyle) -> PlaceholderStyle {
        let [first, ..] = self.0;
        PlaceholderStyle {
            space_before: style.space_before.filter(|_| first.before.is_none()),
            space_after: style.space_after.filter(|_| first.after.is_none()),
            line_spacing: style.line_spacing.filter(|_| first.lines.is_none()),
            ..style
        }
    }

    /// Gives the style of a placeholder the room of its first level.
    pub fn settle(self, style: &mut PlaceholderStyle, usual: Option<f64>) {
        let size = style.size.or(usual).unwrap_or(SIZE);
        let [first, ..] = self.0;
        style.space_before = first.before.map(|room| room.points(size));
        style.space_after = first.after.map(|room| room.points(size));
        style.line_spacing = first.lines.map(|room| room.share(size)).filter(|share| *share > 0.0);
    }

    /// Gives a paragraph of a level the room it has, where that is not the one of its placeholder (`inherit`).
    pub fn give(
        self,
        paragraph: &mut Paragraph,
        properties: Option<Node<'_, '_>>,
        level: u8,
        inherit: &PlaceholderStyle,
    ) {
        let own = Spaces::of(properties);
        let whole = own.over(self.0[usize::from(level).min(self.0.len() - 1)]);
        let of_level = || inherit.level(level).size;
        let size = paragraph.size.or_else(of_level).or(inherit.size).unwrap_or(SIZE);
        let points = |room: Option<Room>, own: Option<Room>, usual: Option<f64>| {
            // PowerPoint leaves none where nothing is said.
            let points = room.map_or(0.0, |room| room.points(size));
            let seen = if own.is_some() { 0.05 } else { SEEN };
            ((points - usual.unwrap_or(0.0)).abs() >= seen).then_some(points)
        };
        paragraph.space_before = points(whole.before, own.before, inherit.space_before);
        paragraph.space_after = points(whole.after, own.after, inherit.space_after);
        let lines = whole.lines.map(|room| room.share(size)).filter(|share| *share > 0.0);
        paragraph.line_spacing =
            Some(lines.unwrap_or(1.0)).filter(|lines| *lines != inherit.line_spacing.unwrap_or(1.0));
    }
}
