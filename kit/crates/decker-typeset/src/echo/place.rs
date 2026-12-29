//! Putting the blocks typeset apart where they were on the pages.
//!
//! Nothing of a page is drawn again but the blocks that changed. A page is taken as the picture
//! it was, cut in **pieces**: what is above the blocks stays, what is under them moves by as
//! much as they grew, the foot of the page stays. In the gap goes a **strip**: the picture of
//! the blocks as they are now.
//!
//! ```text
//!   ┌──────────┐      ┌──────────┐
//!   │ piece    │      │ piece    │  as it was
//!   ├──────────┤      ├──────────┤
//!   │ blocks   │  →   │ strip    │  one line more
//!   ├──────────┤      │          │
//!   │ piece    │      ├──────────┤
//!   │          │      │ piece    │  one line lower
//!   ├──────────┤      ├──────────┤
//!   │ foot     │      │ foot     │  as it was
//!   └──────────┘      └──────────┘
//! ```
//!
//! Blocks that run over the end of a column or a page have a **landing** in each: the lines
//! that were in one stay in it, and those added go to the last.

use typst::layout::{Frame, FrameItem, Point, Size, Transform};

use super::apart::Apart;
use super::leaves::{cut, From, Leaf};
use super::{EchoPage, PagePiece, PageStrip};
use crate::geometry::Spot;

/// A column of a page: the band of the page it is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Column {
    /// Its left edge, half the gutter included.
    pub(super) left: f64,
    /// Its right edge.
    pub(super) right: f64,
}

impl Column {
    /// Whether a place is in it.
    fn holds(&self, x: f64) -> bool {
        self.left <= x && x < self.right
    }
}

/// A page the blocks are on, before they changed.
pub(super) struct OldPage {
    /// Its rank.
    pub(super) index: usize,
    /// Its height, in points.
    pub(super) height: f64,
    /// Where the text ends at the latest.
    pub(super) foot: f64,
    /// Its columns of text, from left to right; one when the text is not in columns.
    pub(super) columns: Vec<Column>,
    /// What is drawn on it.
    pub(super) leaves: Vec<Leaf>,
}

/// Where a part of the blocks lands: in one column of one page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Landing {
    /// The rank of the page in the document, from 0.
    page: usize,
    /// The column of that page, by its edges.
    column: Column,
    /// The stretch of the tall page that lands here.
    from: (f64, f64),
    /// How far right and down it moves to get here.
    offset: (f64, f64),
    /// The stretch of the page that moves with what is above it.
    under: (f64, f64),
    /// How far down that stretch moves.
    down: f64,
    /// The heights the page is cut at: the top of the gap, the bottom of what moves (after
    /// which nothing is shown of it), the top of the foot.
    cuts: (f64, f64, f64),
}

/// Finds where the blocks land. `old` and `new` are the blocks typeset apart, as they were and
/// as they are. `None` when what the page shows is not what the old blocks draw.
pub(super) fn landings(pages: &[OldPage], old: &Apart, new: &Apart) -> Option<Vec<Landing>> {
    let was = old.inside();
    let mut found: Vec<(&OldPage, Column, Vec<Leaf>)> = Vec::new();
    for page in pages {
        for column in &page.columns {
            let here = page.leaves.iter().filter(|leaf| leaf.from == From::Inside);
            let here: Vec<Leaf> =
                here.filter(|leaf| column.holds(f64::midpoint(leaf.left, leaf.right))).copied().collect();
            if !here.is_empty() {
                found.push((page, *column, here));
            }
        }
    }
    let drawn: usize = found.iter().map(|(_, _, here)| here.len()).sum();
    if found.is_empty() || (found.len() > 1 && drawn != was.len()) {
        return None;
    }
    let grown = new.after()? - old.after()?;
    // The heights the tall page is cut at, one before each landing after the first.
    let now = new.inside();
    let mut from = cut(&new.leaves, bottom(&new.leaves, From::Before), top(&now)?);
    let (last, mut rank) = (found.len() - 1, 0);
    let mut out = Vec::new();
    for (at, (page, column, here)) in found.iter().enumerate() {
        let first = was.get(rank)?;
        rank += here.len();
        let until = if at == last {
            cut(&new.leaves, lowest(&now), new.after()?)
        } else {
            let split = cut(&old.leaves, lowest(&was[..rank]), top(&was[rank..])?);
            let (above, below): (Vec<Leaf>, Vec<Leaf>) = now.iter().partition(|leaf| leaf.middle() < split);
            top(&below).map_or(f64::INFINITY, |below| cut(&new.leaves, lowest(&above), below))
        };
        let offset = (here[0].left - first.left, here[0].top - first.top);
        out.push(land(page, *column, here, (from, until), offset, if at == last { grown } else { 0.0 })?);
        from = until;
    }
    Some(out)
}

/// The landing in a column, given what the blocks drew there.
fn land(
    page: &OldPage,
    column: Column,
    here: &[Leaf],
    from: (f64, f64),
    offset: (f64, f64),
    down: f64,
) -> Option<Landing> {
    let beside: Vec<Leaf> =
        page.leaves.iter().filter(|leaf| column.holds(f64::midpoint(leaf.left, leaf.right))).copied().collect();
    let (start, end) = (top(here)?, lowest(here));
    let above = beside.iter().filter(|leaf| leaf.bottom <= start + 1.0 && leaf.from == From::Before);
    let gap = cut(&beside, above.map(|leaf| leaf.bottom).fold(0.0, f64::max), start);
    // What follows in the same column, and what is under all of it: the notes, the foot.
    let after: Vec<Leaf> = beside.iter().filter(|leaf| leaf.from == From::After && leaf.top > start).copied().collect();
    let flow = lowest(&after).max(end);
    let foot = beside.iter().filter(|leaf| leaf.middle() > flow).map(|leaf| leaf.top).fold(page.height, f64::min);
    let foot = f64::midpoint(flow, foot.max(flow));
    let moving = top(&after).map_or(foot, |next| cut(&beside, end, next));
    // What would run over the foot is not shown: it will be on the next page.
    let room = if foot < page.foot { foot } else { page.foot.max(foot) };
    let shown = foot.min(room - down).max(moving);
    let cuts = (gap, shown, foot);
    Some(Landing { page: page.index, column, from, offset, under: (moving, foot), down, cuts })
}

/// The lowest edge of some leaves; far above the page when there is none.
fn lowest(leaves: &[Leaf]) -> f64 {
    leaves.iter().map(|leaf| leaf.bottom).fold(0.0, f64::max)
}

/// The lowest edge of what is from one side.
fn bottom(leaves: &[Leaf], from: From) -> f64 {
    leaves.iter().filter(|leaf| leaf.from == from).map(|leaf| leaf.bottom).fold(0.0, f64::max)
}

/// The highest edge of some leaves.
fn top(leaves: &[Leaf]) -> Option<f64> {
    leaves.iter().map(|leaf| leaf.top).min_by(f64::total_cmp)
}

impl Landing {
    /// Where a spot of the tall page is on its page; `None` when it lands elsewhere.
    pub(super) fn land(&self, spot: &Spot) -> Option<Spot> {
        let middle = f64::midpoint(spot.top, spot.bottom);
        (self.from.0 <= middle && middle < self.from.1).then_some(Spot {
            page: self.page,
            left: spot.left + self.offset.0,
            right: spot.right + self.offset.0,
            top: spot.top + self.offset.1,
            bottom: spot.bottom + self.offset.1,
            ..*spot
        })
    }

    /// The part of a box of the tall page that lands here, if any.
    pub(super) fn part(&self, whole: &Spot) -> Option<Spot> {
        let (top, bottom) = (whole.top.max(self.from.0), whole.bottom.min(self.from.1));
        (top < bottom).then_some(Spot {
            page: self.page,
            left: whole.left + self.offset.0,
            right: whole.right + self.offset.0,
            top: top + self.offset.1,
            bottom: bottom + self.offset.1,
            ..*whole
        })
    }

    /// Moves a spot of what follows the blocks, when it is under them.
    pub(crate) fn push(&self, spot: &mut Spot) -> bool {
        let middle = f64::midpoint(spot.top, spot.bottom);
        let moved = spot.page == self.page
            && self.down != 0.0
            && self.column.holds(f64::midpoint(spot.left, spot.right))
            && self.under.0 <= middle
            && middle < self.under.1;
        if moved {
            spot.top += self.down;
            spot.bottom += self.down;
        }
        moved
    }

    /// The page after which nothing moves.
    pub(crate) fn page(&self) -> usize {
        self.page
    }
}

/// The pages as they are to be drawn.
pub(super) fn drawn(pages: &[OldPage], landings: &[Landing], new: &Apart) -> Vec<EchoPage> {
    let mut out = Vec::new();
    for page in pages {
        let here: Vec<&Landing> = landings.iter().filter(|landing| landing.page == page.index).collect();
        if here.is_empty() {
            continue;
        }
        let mut pieces = Vec::new();
        for column in &page.columns {
            let mut piece = |top: f64, bottom: f64, down: f64| {
                if bottom > top {
                    pieces.push(PagePiece { left: column.left, top, right: column.right, bottom, down });
                }
            };
            match here.iter().find(|landing| landing.column == *column) {
                None => piece(0.0, page.height, 0.0),
                Some(landing) => {
                    let (gap, shown, foot) = landing.cuts;
                    piece(0.0, gap, 0.0);
                    piece(landing.under.0, shown, landing.down);
                    piece(foot, page.height, 0.0);
                }
            }
        }
        let strips = here.iter().filter_map(|landing| strip(landing, &new.frame)).collect();
        out.push(EchoPage { index: page.index, pieces, strips });
    }
    out
}

/// The picture of what lands in a place.
fn strip(landing: &Landing, frame: &Frame) -> Option<PageStrip> {
    let mut items = Vec::new();
    pick(frame, Point::zero(), landing.from, &mut items);
    let edges = items.iter().map(|(_, _, top, bottom)| (*top, *bottom));
    let (above, below) = edges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    // A little more on each side, for what a letter draws outside its box.
    let (above, below) = (above - 3.0, below + 3.0);
    let size = Size::new(frame.width(), typst::layout::Abs::pt(below - above));
    let mut shown = Frame::soft(size);
    for (position, item, ..) in items {
        shown.push(position - Point::with_y(typst::layout::Abs::pt(above)), item);
    }
    let shown = crate::svg_letters::frame_with_shapes(&shown).unwrap_or(shown);
    Some(PageStrip {
        left: landing.offset.0,
        top: above + landing.offset.1,
        width: frame.width().to_pt(),
        height: below - above,
        svg: typst_svg::svg_frame(&shown),
    })
}

/// A thing of a frame: its place, itself, its top and its bottom.
type Picked = (Point, FrameItem, f64, f64);

/// Takes out of a frame the things that are in a stretch of it, by their middle.
fn pick(frame: &Frame, at: Point, stretch: (f64, f64), out: &mut Vec<Picked>) {
    for (position, item) in frame.items() {
        let here = at + *position;
        if let FrameItem::Group(group) = item {
            let plain = group.transform == Transform::identity() && group.clip.is_none();
            if plain && group.label.is_none() && group.parent.is_none() {
                pick(&group.frame, here, stretch, out);
                continue;
            }
        }
        let mut one = Frame::soft(frame.size());
        one.push(here, item.clone());
        let nowhere = super::leaves::Origins {
            starts: &crate::geometry::Starts::Nowhere,
            inside: 0..0,
            blocks: &std::collections::HashMap::new(),
        };
        let drawn = super::leaves::leaves(&one, &nowhere);
        let (Some(above), below) = (top(&drawn), lowest(&drawn)) else { continue };
        let middle = f64::midpoint(above, below);
        if stretch.0 <= middle && middle < stretch.1 {
            out.push((here, item.clone(), above, below));
        }
    }
}
