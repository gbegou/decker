//! Reading the pages: which place of which text each glyph is.
//!
//! Typst notes on every glyph the place of the source it was made from (its *span*).
//! The writer noted where each character of the document went in the source
//! ([`crate::source::Placed`]). Put together, a glyph leads to a place of a text.
//!
//! What has no usable span (a picture, the text Typst makes for a reference) is found
//! by the label of the box the writer put it in.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`,
//! `TextItem` and `Glyph` (their spans and ranges), `GroupItem::label`,
//! `Source::range`.*

use std::collections::HashMap;

use decker_doc::BlockId;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::syntax::{Source, Span};

use super::{BlockGeometry, Spot, TextGeometry};
use crate::engine::Compiled;
use crate::source::Placed;
use crate::write::{Written, ATOM_LABEL, BLOCK_LABEL, TEXT_LABEL};

/// The label of what copies a text printed elsewhere (an entry of the table of
/// contents, a running head): it is not read.
const COPY_LABEL: &str = "decker-copy";

/// What is known while the pages are read.
struct Reader<'a> {
    /// The source the pages were compiled from.
    source: &'a Source,
    /// What the pages were written from.
    written: &'a Written,
    /// The places that are not atoms, in the order of the source: none is inside
    /// another.
    leaves: Vec<&'a Placed>,
    /// The atoms, in the order they start: one can be inside another.
    atoms: Vec<&'a Placed>,
    /// The spots found so far, for each text.
    spots: Vec<Vec<Option<Spot>>>,
    /// The anchors found so far, for each text.
    anchors: Vec<Option<Spot>>,
    /// The boxes found so far, for each block of `written.blocks`.
    boxes: Vec<Vec<Spot>>,
    /// The rank in `written.blocks` of each block.
    by_id: HashMap<BlockId, usize>,
    /// The last span looked up and where it starts in the source: the glyphs of a word
    /// share their span.
    last: Option<(Span, Option<usize>)>,
}

/// Reads the pages.
pub(super) fn read(compiled: &Compiled, written: &Written) -> (Vec<TextGeometry>, Vec<BlockGeometry>) {
    let mut reader = Reader {
        source: &compiled.source,
        written,
        leaves: written.placed.iter().filter(|placed| !placed.atom).collect(),
        atoms: written.placed.iter().filter(|placed| placed.atom).collect(),
        spots: written.texts.iter().map(|text| vec![None; text.len]).collect(),
        anchors: vec![None; written.texts.len()],
        boxes: vec![Vec::new(); written.blocks.len()],
        by_id: written.blocks.iter().enumerate().map(|(rank, (_, id))| (*id, rank)).collect(),
        last: None,
    };
    for (page, sheet) in compiled.document.pages.iter().enumerate() {
        reader.frame(&sheet.frame, Transform::identity(), page);
    }
    let texts = written.texts.iter().zip(reader.spots).zip(reader.anchors);
    let texts =
        texts.map(|((text, spots), anchor)| TextGeometry { block: text.block, part: text.part.clone(), spots, anchor });
    let blocks = written.blocks.iter().zip(reader.boxes).filter(|(_, boxes)| !boxes.is_empty());
    let blocks = blocks.map(|((_, id), boxes)| BlockGeometry { id: *id, boxes });
    (texts.collect(), blocks.collect())
}

/// The box around two corners once moved by a transform.
fn spot(page: usize, transform: Transform, from: Point, to: Point) -> Spot {
    let (a, b) = (from.transform(transform), to.transform(transform));
    Spot {
        page,
        left: a.x.min(b.x).to_pt(),
        right: a.x.max(b.x).to_pt(),
        top: a.y.min(b.y).to_pt(),
        bottom: a.y.max(b.y).to_pt(),
    }
}

impl Reader<'_> {
    /// Reads a frame: a page, or a group of things inside one. `transform` is how the
    /// frame is moved (and possibly turned or scaled) on its page.
    fn frame(&mut self, frame: &Frame, transform: Transform, page: usize) {
        for (position, item) in frame.items() {
            let here = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Group(group) => {
                    let inside = here.pre_concat(group.transform);
                    let size = Point::new(group.frame.width(), group.frame.height());
                    let label = group.label.map(|label| label.resolve().to_string());
                    match label.as_deref() {
                        Some(COPY_LABEL) => continue,
                        Some(label) => self.labelled(label, spot(page, inside, Point::zero(), size)),
                        None => {}
                    }
                    self.frame(&group.frame, inside, page);
                }
                FrameItem::Text(text) => {
                    let metrics = text.font.metrics();
                    let (above, below) = (metrics.ascender.at(text.size), metrics.descender.at(text.size));
                    let mut x = Abs::zero();
                    for glyph in &text.glyphs {
                        let next = x + glyph.x_advance.at(text.size);
                        // How many characters the glyph shows: several for a ligature.
                        let shown = text.text.get(glyph.range()).map_or(1, |shown| shown.chars().count()).max(1);
                        let found = spot(page, here, Point::new(x, -above), Point::new(next, -below));
                        self.glyph(glyph.span, shown, found);
                        x = next;
                    }
                }
                FrameItem::Shape(shape, span) => {
                    let size = shape.geometry.bbox_size();
                    self.drawn(*span, spot(page, here, Point::zero(), size.to_point()));
                }
                FrameItem::Image(_, size, span) => self.drawn(*span, spot(page, here, Point::zero(), size.to_point())),
                _ => {}
            }
        }
    }

    /// A box the writer labelled: that of an atom or of a part of a block.
    fn labelled(&mut self, label: &str, found: Spot) {
        if let Some(id) = label.strip_prefix(BLOCK_LABEL).and_then(|id| id.parse().ok()) {
            if let Some(rank) = self.by_id.get(&BlockId(id)).copied() {
                extend(&mut self.boxes[rank], found);
            }
        } else if let Some(text) = label.strip_prefix(TEXT_LABEL).and_then(|text| text.parse::<usize>().ok()) {
            if let Some(slot) = self.anchors.get_mut(text) {
                *slot = Some(found);
            }
            self.in_block_of_text(text, found);
        } else if let Some((text, place)) = label.strip_prefix(ATOM_LABEL).and_then(|rest| rest.split_once('-')) {
            let (Ok(text), Ok(place)) = (text.parse::<usize>(), place.parse::<usize>()) else { return };
            if let Some(slot) = self.spots.get_mut(text).and_then(|spots| spots.get_mut(place)) {
                *slot = Some(found);
            }
            self.in_block_of_text(text, found);
        }
    }

    /// Where the node of a span starts in the source; `None` for a span of another file
    /// or of nothing.
    fn start(&mut self, span: Span) -> Option<usize> {
        if let Some((last, start)) = self.last {
            if last == span {
                return start;
            }
        }
        let start = self.source.range(span).map(|range| range.start);
        self.last = Some((span, start));
        start
    }

    /// Something drawn from a span: it widens the boxes of the blocks it is in.
    fn drawn(&mut self, span: Span, found: Spot) {
        if let Some(at) = self.start(span) {
            self.in_blocks_at(at, found);
        }
    }

    /// Widens the boxes of the blocks whose source holds a place of the source.
    fn in_blocks_at(&mut self, at: usize, found: Spot) {
        // The blocks are in the order they start; those that hold `at` are among the
        // ones that start before it. A block inside another is after it, so going
        // backwards meets the innermost first, and stops at the first block that is not
        // inside another.
        let before = self.written.blocks.partition_point(|(range, _)| range.start <= at);
        for rank in (0..before).rev() {
            let range = &self.written.blocks[rank].0;
            if range.contains(&at) {
                extend(&mut self.boxes[rank], found);
            } else if !self.written.blocks[..rank].iter().any(|(outer, _)| outer.contains(&range.start)) {
                break;
            }
        }
    }

    /// Widens the boxes of the block a text is in.
    fn in_block_of_text(&mut self, text: usize, found: Spot) {
        let block = self.written.texts.get(text).map(|text| text.block);
        if let Some(rank) = block.and_then(|block| self.by_id.get(&block)).copied() {
            extend(&mut self.boxes[rank], found);
        }
    }

    /// A glyph drawn from a span, that shows `shown` characters.
    fn glyph(&mut self, span: (Span, u16), shown: usize, found: Spot) {
        let Some(at) = self.start(span.0).map(|start| start + usize::from(span.1)) else { return };
        self.in_blocks_at(at, found);
        // A character of a text, if the glyph is one.
        let leaf = self.leaves.partition_point(|placed| placed.source.end <= at);
        if let Some(placed) = self.leaves.get(leaf).copied().filter(|placed| placed.source.start <= at) {
            // An escaped character is one place whatever its bytes; in a stretch, the
            // place is counted in characters from its start.
            let within = self.source.text().get(placed.source.start..at).map_or(0, |before| before.chars().count());
            let within = within.min(placed.chars.saturating_sub(1));
            // The width of a ligature is shared between its characters.
            let count = shown.min(placed.chars - within).max(1);
            let step = (found.right - found.left) / f64::from(u32::try_from(count).unwrap_or(1));
            let spots = &mut self.spots[placed.text];
            let mut left = found.left;
            for place in placed.offset + within..placed.offset + within + count {
                // The first glyph of a character wins: the hyphen added where a word is
                // cut comes from the same place as the letter before it.
                if let Some(slot @ None) = spots.get_mut(place) {
                    *slot = Some(Spot { left, right: left + step, ..found });
                }
                left += step;
            }
            return;
        }
        // Otherwise, part of an atom: the innermost that holds the place.
        let before = self.atoms.partition_point(|placed| placed.source.start <= at);
        let Some(atom) = self.atoms[..before].iter().rev().find(|placed| placed.source.contains(&at)) else { return };
        if let Some(slot) = self.spots[atom.text].get_mut(atom.offset) {
            match slot {
                // The glyphs of an atom on one line make one box.
                Some(known) if known.page == found.page && super::same_line(known, found.top, found.bottom) => {
                    known.left = known.left.min(found.left);
                    known.right = known.right.max(found.right);
                    known.top = known.top.min(found.top);
                    known.bottom = known.bottom.max(found.bottom);
                }
                Some(_) => {}
                None => *slot = Some(found),
            }
        }
    }
}

/// Widens the box a block has on the page of a spot, or gives it one there.
fn extend(boxes: &mut Vec<Spot>, found: Spot) {
    match boxes.iter_mut().find(|known| known.page == found.page) {
        Some(known) => {
            known.left = known.left.min(found.left);
            known.right = known.right.max(found.right);
            known.top = known.top.min(found.top);
            known.bottom = known.bottom.max(found.bottom);
        }
        None => boxes.push(found),
    }
}
