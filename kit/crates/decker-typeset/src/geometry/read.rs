//! Reading the pages: which place of which text each glyph is.
//!
//! Typst notes on every glyph the place of the source it was made from (its *span*).
//! The writer noted where each character of the document went in the source
//! ([`crate::source::Placed`]). Put together, a glyph leads to a place of a text.
//!
//! What has no usable span (a picture, the text Typst makes for a reference) is found
//! by the label of the box the writer put it in.
//!
//! The same reading serves a presentation (`crate::slides::geometry`): what it needs of
//! what was written is gathered in [`Traces`], which both writers can give. One label is
//! a presentation's own: the box of an element ([`ELEMENT_LABEL`]), read as if it were
//! not rotated, so that the places of a rotated text box are in its own directions.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`,
//! `TextItem` and `Glyph` (their spans and ranges), `GroupItem::label`,
//! `Source::range`.*

use std::collections::HashMap;
use std::ops::Range;

use decker_doc::BlockId;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::syntax::{LinkedNode, Source, Span};

use super::{BlockGeometry, Spot, TextGeometry};
use crate::engine::Compiled;
use crate::source::Placed;
use crate::write::{Written, ATOM_LABEL, BLOCK_LABEL, TEXT_LABEL};

/// The label of what copies a text printed elsewhere (an entry of the table of
/// contents, a running head): it is not read.
pub(crate) const COPY_LABEL: &str = "decker-copy";

/// The start of the label of the box that holds what an element of a slide is:
/// `decker-e-7` is element 7. What is inside is read as if the element were not rotated.
pub(crate) const ELEMENT_LABEL: &str = "decker-e-";

/// What the reading needs to know of what the pages were written from: the same for a
/// document and a presentation.
pub(crate) struct Traces<'a> {
    /// Where the characters of the texts went in the source, in its order.
    pub(crate) placed: &'a [Placed],
    /// For each text, by its number: how many places it has, and the block it is in
    /// (`None` for a text that is in no block, as those of a slide).
    pub(crate) texts: Vec<(usize, Option<BlockId>)>,
    /// The number of each text, by the name it has in the labels.
    pub(crate) names: HashMap<&'a str, usize>,
    /// Where each block went in the source, in the order of the source (empty for a
    /// presentation).
    pub(crate) blocks: &'a [(Range<usize>, BlockId)],
}

impl Traces<'_> {
    /// Those of a document.
    pub(crate) fn of(written: &Written) -> Traces<'_> {
        Traces {
            placed: &written.placed,
            texts: written.texts.iter().map(|text| (text.len, Some(text.block))).collect(),
            names: written.texts.iter().enumerate().map(|(rank, text)| (text.name.as_str(), rank)).collect(),
            blocks: &written.blocks,
        }
    }
}

/// What the reading found, by text and by block.
pub(crate) struct Found {
    /// For each text, the box of each of its places.
    pub(crate) spots: Vec<Vec<Option<Spot>>>,
    /// For each text, its anchor, when it is empty.
    pub(crate) anchors: Vec<Option<Spot>>,
    /// For each block of [`Traces::blocks`], its boxes.
    pub(crate) boxes: Vec<Vec<Spot>>,
}

/// What is known while the pages are read.
struct Reader<'a> {
    /// The source the pages were compiled from.
    source: &'a Source,
    /// What the pages were written from.
    written: &'a Traces<'a>,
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
    /// For each block of `written.blocks`, the rank of the block it is directly inside
    /// (a paragraph in a theorem), if any.
    outer: Vec<Option<usize>>,
    /// Where each node of the source starts, by the number of its span, sorted: see
    /// [`span_starts`].
    starts: &'a [(u64, usize)],
}

/// Reads the pages of a document.
pub(super) fn read(
    compiled: &Compiled,
    written: &Written,
    starts: &[(u64, usize)],
) -> (Vec<TextGeometry>, Vec<BlockGeometry>) {
    let traces = Traces::of(written);
    let found = read_pages(compiled, &traces, 0..compiled.document.pages.len(), starts);
    let texts = written.texts.iter().zip(found.spots).zip(found.anchors);
    let texts =
        texts.map(|((text, spots), anchor)| TextGeometry { block: text.block, part: text.part.clone(), spots, anchor });
    let blocks = written.blocks.iter().zip(found.boxes).filter(|(_, boxes)| !boxes.is_empty());
    let blocks = blocks.map(|((_, id), boxes)| BlockGeometry { id: *id, boxes });
    (texts.collect(), blocks.collect())
}

/// Reads some pages (`pages`, by rank): where the places of the texts are on them.
/// What is on other pages is not looked at.
///
/// `starts` are the starts of the nodes of the source ([`span_starts`]).
pub(crate) fn read_pages(
    compiled: &Compiled,
    written: &Traces<'_>,
    pages: Range<usize>,
    starts: &[(u64, usize)],
) -> Found {
    let mut reader = Reader {
        source: &compiled.source,
        written,
        leaves: written.placed.iter().filter(|placed| !placed.atom).collect(),
        atoms: written.placed.iter().filter(|placed| placed.atom).collect(),
        spots: written.texts.iter().map(|(len, _)| vec![None; *len]).collect(),
        anchors: vec![None; written.texts.len()],
        boxes: vec![Vec::new(); written.blocks.len()],
        by_id: written.blocks.iter().enumerate().map(|(rank, (_, id))| (*id, rank)).collect(),
        outer: outer_blocks(written.blocks),
        starts,
    };
    for (page, sheet) in compiled.document.pages.iter().enumerate().filter(|(page, _)| pages.contains(page)) {
        reader.frame(&sheet.frame, Transform::identity(), page);
    }
    Found { spots: reader.spots, anchors: reader.anchors, boxes: reader.boxes }
}

/// Where the inside of a frame is on its page once its rotation is taken away: moved so
/// that its centre stays where it is. `inside` is how the frame is placed, turn
/// included; `size` is its size.
fn unrotated(inside: Transform, size: Point) -> Transform {
    let centre = Point::new(size.x * 0.5, size.y * 0.5).transform(inside);
    Transform::translate(centre.x - size.x * 0.5, centre.y - size.y * 0.5)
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
    /// frame is moved (and possibly rotated or scaled) on its page.
    fn frame(&mut self, frame: &Frame, transform: Transform, page: usize) {
        for (position, item) in frame.items() {
            let here = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Group(group) => {
                    let mut inside = here.pre_concat(group.transform);
                    let size = Point::new(group.frame.width(), group.frame.height());
                    let label = group.label.map(|label| label.resolve());
                    match label.as_ref().map(|label| label.as_str()) {
                        Some(COPY_LABEL) => continue,
                        Some(label) if label.starts_with(ELEMENT_LABEL) => inside = unrotated(inside, size),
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
        } else if let Some(text) = label.strip_prefix(TEXT_LABEL).and_then(|name| self.written.names.get(name).copied())
        {
            if let Some(slot) = self.anchors.get_mut(text) {
                *slot = Some(found);
            }
            self.in_block_of_text(text, found);
        } else if let Some((text, place)) = label.strip_prefix(ATOM_LABEL).and_then(|rest| rest.rsplit_once('-')) {
            let (Some(text), Ok(place)) = (self.written.names.get(text).copied(), place.parse::<usize>()) else {
                return;
            };
            if let Some(slot) = self.spots.get_mut(text).and_then(|spots| spots.get_mut(place)) {
                *slot = Some(found);
            }
            self.in_block_of_text(text, found);
        }
    }

    /// Where the node of a span starts in the source; `None` for a span of another file
    /// or of nothing.
    fn start(&self, span: Span) -> Option<usize> {
        let number = span.into_raw().get();
        let found = self.starts.binary_search_by_key(&number, |(number, _)| *number).ok()?;
        Some(self.starts[found].1)
    }

    /// Something drawn from a span: it widens the boxes of the blocks it is in.
    fn drawn(&mut self, span: Span, found: Spot) {
        if let Some(at) = self.start(span) {
            self.in_blocks_at(at, found);
        }
    }

    /// Widens the boxes of the blocks whose source holds a place of the source.
    fn in_blocks_at(&mut self, at: usize, found: Spot) {
        // The blocks are in the order they start, and two blocks are either apart or
        // one inside the other. So the last block that starts before `at` either holds
        // it, or one of the blocks around that block does. This is done for every
        // glyph: it must not look at every block.
        let before = self.written.blocks.partition_point(|(range, _)| range.start <= at);
        let mut rank = before.checked_sub(1);
        while let Some(inner) = rank {
            if self.written.blocks[inner].0.contains(&at) {
                extend(&mut self.boxes[inner], found);
            }
            rank = self.outer[inner];
        }
    }

    /// Widens the boxes of the block a text is in.
    fn in_block_of_text(&mut self, text: usize, found: Spot) {
        let block = self.written.texts.get(text).and_then(|(_, block)| *block);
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

/// Where each node of the source starts, by the number of its span, sorted by number.
///
/// Typst can find the node of a span itself (`Source::range`), but it walks the tree
/// from the top each time, and this is asked for every word of the document. Walking
/// the tree once and searching a sorted list is what keeps reading the pages fast.
///
/// *Typst 0.14: a span is a number (`Span::into_raw`) that holds its file and its rank
/// in the file; two nodes of the main source never share one.*
pub(crate) fn span_starts(source: &Source) -> Vec<(u64, usize)> {
    let mut starts = Vec::new();
    // The nodes still to visit. A list used as a stack, in the place of a function
    // that calls itself: the tree can be deep.
    let mut waiting = vec![LinkedNode::new(source.root())];
    while let Some(node) = waiting.pop() {
        starts.push((node.span().into_raw().get(), node.offset()));
        waiting.extend(node.children());
    }
    starts.sort_unstable();
    starts
}

/// For each block, the rank of the block it is directly inside, if any.
fn outer_blocks(blocks: &[(Range<usize>, BlockId)]) -> Vec<Option<usize>> {
    // The blocks that are still open at the block being looked at, outermost first.
    let mut open: Vec<usize> = Vec::new();
    let mut outer = Vec::with_capacity(blocks.len());
    for (rank, (range, _)) in blocks.iter().enumerate() {
        // Blocks that ended before this one starts are closed.
        while open.last().is_some_and(|last| blocks[*last].0.end <= range.start) {
            open.pop();
        }
        outer.push(open.last().copied());
        open.push(rank);
    }
    outer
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
