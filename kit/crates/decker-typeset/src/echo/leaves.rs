//! What is drawn on a page, thing by thing, and whether the blocks that changed drew it.
//!
//! Typst keeps with each thing drawn the place in the source it comes from; that is what tells the
//! letters of a paragraph from those of the next. What has no such place (a rule, a running head) is
//! said to be of unknown origin, and stays where it is.

use std::collections::HashMap;
use std::ops::Range;

use decker_doc::BlockId;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::syntax::Span;

use crate::geometry::{Starts, COPY_LABEL};
use crate::write::{ATOM_LABEL, BLOCK_LABEL};

/// Where a thing drawn comes from, seen from the blocks that changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    /// What is before them in the document.
    Before,
    /// Them.
    Inside,
    /// What is after them.
    After,
    /// Not known: a rule, the number of a formula, a running head.
    Unknown,
    /// Something out of the flow of the text: a note at the foot of the page, a figure at
    /// its top. It does not move with the text.
    Aside,
}

/// A thing drawn: a run of letters, a line, a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Leaf {
    /// Its left edge.
    pub(super) left: f64,
    /// Its right edge.
    pub(super) right: f64,
    /// Its top edge.
    pub(super) top: f64,
    /// Its bottom edge.
    pub(super) bottom: f64,
    /// Where it comes from.
    pub(super) from: From,
}

impl Leaf {
    /// The middle of its height.
    pub(super) fn middle(&self) -> f64 {
        f64::midpoint(self.top, self.bottom)
    }
}

/// Where the nodes of a source start, and which part of it is that of the blocks.
pub(super) struct Origins<'a> {
    /// Where each node starts.
    pub(super) starts: &'a Starts,
    /// The stretch of the source the blocks were written in.
    pub(super) inside: Range<usize>,
    /// Where each block starts in the source.
    pub(super) blocks: &'a HashMap<BlockId, usize>,
}

impl Origins<'_> {
    /// Where a place of the source is from.
    fn at(&self, at: usize) -> From {
        if at < self.inside.start {
            From::Before
        } else if at < self.inside.end {
            From::Inside
        } else {
            From::After
        }
    }

    /// Where what is drawn from a span is from.
    fn span(&self, span: Span) -> From {
        self.starts.of(span).map_or(From::Unknown, |at| self.at(at))
    }
}

/// Everything drawn in a frame, in the order it is drawn.
pub(super) fn leaves(frame: &Frame, origins: &Origins<'_>) -> Vec<Leaf> {
    let mut found = Vec::new();
    walk(frame, Transform::identity(), None, origins, &mut found);
    found
}

/// Goes through a frame placed by `place`. `told` is where all that is inside is from, when
/// something around says so.
fn walk(frame: &Frame, place: Transform, told: Option<From>, origins: &Origins<'_>, out: &mut Vec<Leaf>) {
    for (position, item) in frame.items() {
        let here = place.pre_concat(Transform::translate(position.x, position.y));
        let mut draw = |from: From, a: Point, b: Point| {
            let (a, b) = (a.transform(here), b.transform(here));
            out.push(Leaf {
                left: a.x.min(b.x).to_pt(),
                right: a.x.max(b.x).to_pt(),
                top: a.y.min(b.y).to_pt(),
                bottom: a.y.max(b.y).to_pt(),
                from: told.unwrap_or(from),
            });
        };
        match item {
            FrameItem::Group(group) => {
                let label = group.label.map(|label| label.resolve());
                let label = label.as_ref().map(|label| label.as_str());
                let of_block = || {
                    let label = label?;
                    let atom = || label.strip_prefix(ATOM_LABEL)?.split('-').next();
                    let id = label.strip_prefix(BLOCK_LABEL).or_else(atom)?.parse().ok()?;
                    origins.blocks.get(&BlockId(id)).map(|at| origins.at(*at))
                };
                // A group with a parent is laid out away from where it is written.
                let inside = if group.parent.is_some() {
                    Some(From::Aside)
                } else if label == Some(COPY_LABEL) {
                    Some(From::Unknown)
                } else {
                    told.or_else(of_block)
                };
                walk(&group.frame, here.pre_concat(group.transform), inside, origins, out);
            }
            FrameItem::Text(text) => {
                let metrics = text.font.metrics();
                let (above, below) = (metrics.ascender.at(text.size), metrics.descender.at(text.size));
                // The first letter that says where it is from: in "Figure 1: The tank", what
                // Typst adds says nothing.
                let mut from = text.glyphs.iter().map(|glyph| origins.span(glyph.span.0));
                let from = from.find(|from| *from != From::Unknown).unwrap_or(From::Unknown);
                draw(from, Point::new(Abs::zero(), -above), Point::new(text.width(), -below));
            }
            FrameItem::Shape(shape, span) => {
                draw(origins.span(*span), Point::zero(), shape.geometry.bbox_size().to_point());
            }
            FrameItem::Image(_, size, span) => draw(origins.span(*span), Point::zero(), size.to_point()),
            FrameItem::Link(..) | FrameItem::Tag(_) => {}
        }
    }
}

/// The height at which to cut between what ends at `above` and what starts at `below`: in the
/// middle of the widest empty space between them, given all that is drawn there.
pub(super) fn cut(leaves: &[Leaf], above: f64, below: f64) -> f64 {
    let mut between: Vec<(f64, f64)> = leaves
        .iter()
        .filter(|leaf| leaf.bottom > above && leaf.top < below)
        .map(|leaf| (leaf.top, leaf.bottom))
        .collect();
    between.push((below, below));
    between.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut end, mut widest) = (above, (f64::MIN, f64::midpoint(above, below)));
    for (top, bottom) in between {
        if top - end > widest.0 {
            widest = (top - end, f64::midpoint(end, top));
        }
        end = end.max(bottom);
    }
    widest.1
}
