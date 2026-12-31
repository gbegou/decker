//! Reading the pages: which place of which text each glyph is.
//!
//! Typst notes on every glyph the place of the source it was made from (its *span*).
//! The writer noted where each character of the document went in the source
//! ([`crate::source::Placed`]). Put together, a glyph leads to a place of a text.
//!
//! What has no usable span (a picture, the text Typst makes for a reference) is found
//! by the label of the box the writer put it in. In a formula, a symbol that a notation
//! prints comes from where the notation is defined: it is found by the formula it is in,
//! which Typst says with a tag at its start and one at its end.
//!
//! The same reading serves a presentation (`crate::slides::geometry`): what it needs of
//! what was written is gathered in [`Traces`], which both writers can give. One label is
//! a presentation's own: the box of an element ([`ELEMENT_LABEL`]), read as if it were
//! not rotated, so that the places of a rotated text box are in its own directions.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `Frame::items`, `FrameItem`,
//! `TextItem` and `Glyph` (their spans and ranges), `GroupItem::label`, `Tag`,
//! `Source::range`.*

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use decker_doc::BlockId;
use typst::introspection::{Location, Tag};
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::math::EquationElem;
use typst::model::OutlineEntry;
use typst::syntax::{LinkedNode, Source, Span};
use typst::text::TextItem;

use super::{BlockGeometry, Spot, TextGeometry};
use crate::engine::Compiled;
use crate::parts::Parts;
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

/// Where the nodes of what was compiled start in the source of the document, by their span.
pub(crate) enum Starts {
    /// Nowhere: for what is compared with nothing.
    Nowhere,
    /// Those of one source ([`span_starts`]).
    One(Vec<(u64, usize)>),
    /// Those of the source of each part.
    Parts(Arc<Parts>),
}

impl std::fmt::Debug for Starts {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Starts")
    }
}

impl Starts {
    /// Where the node of a span starts; `None` for a span of another file or of nothing.
    pub(crate) fn of(&self, span: Span) -> Option<usize> {
        match self {
            Starts::Nowhere => None,
            Starts::One(starts) => start_among(starts, span),
            Starts::Parts(parts) => parts.start(span),
        }
    }
}

/// Where the node of a span starts, from what [`span_starts`] gave.
pub(crate) fn start_among(starts: &[(u64, usize)], span: Span) -> Option<usize> {
    let number = span.into_raw().get();
    let found = starts.binary_search_by_key(&number, |(number, _)| *number).ok()?;
    Some(starts[found].1)
}

/// What is known before the pages are read: what each place of the source is.
pub(super) struct Index<'a> {
    /// The source the pages were compiled from.
    source: &'a str,
    /// What the pages were written from.
    written: &'a Traces<'a>,
    /// The places that are not atoms, in the order of the source: none is inside
    /// another.
    leaves: Vec<&'a Placed>,
    /// The atoms, in the order they start: one can be inside another.
    atoms: Vec<&'a Placed>,
    /// For each of `atoms`, the rank of the one it is directly inside, if any.
    around: Vec<Option<usize>>,
    /// The rank in `written.blocks` of each block.
    by_id: HashMap<BlockId, usize>,
    /// For each block of `written.blocks`, the rank of the block it is directly inside
    /// (a paragraph in a theorem), if any.
    outer: Vec<Option<usize>>,
    /// Where each node of the source starts.
    starts: &'a Starts,
}

/// What was seen on some pages. A text nothing was seen of has an empty list of spots.
pub(super) struct Seen {
    /// For each text, the box of each of its places.
    pub(super) spots: Vec<Vec<Option<Spot>>>,
    /// For each text, its anchor.
    pub(super) anchors: Vec<Option<Spot>>,
    /// For each block, its boxes.
    pub(super) boxes: Vec<Vec<Spot>>,
}

/// Pages being read.
struct Reader<'a> {
    /// What each place of the source is.
    index: &'a Index<'a>,
    /// What was seen so far.
    seen: Seen,
    /// The formulas being read, outermost first: where each starts in the source.
    formulas: Vec<(Location, usize)>,
    /// The entry being read of a list Typst makes: also in one that raw Typst asks for (`#outline()`), the
    /// words are a copy of a heading or a caption.
    entry: Option<Location>,
}

impl<'a> Index<'a> {
    /// Gathers what the reading needs.
    pub(super) fn new(compiled: &'a Compiled, written: &'a Traces<'a>, starts: &'a Starts) -> Index<'a> {
        let atoms: Vec<&Placed> = written.placed.iter().filter(|placed| placed.atom).collect();
        Index {
            source: compiled.source(),
            written,
            leaves: written.placed.iter().filter(|placed| !placed.atom).collect(),
            around: outer(atoms.iter().map(|atom| &atom.source)),
            atoms,
            by_id: written.blocks.iter().enumerate().map(|(rank, (_, id))| (*id, rank)).collect(),
            outer: outer(written.blocks.iter().map(|(range, _)| range)),
            starts,
        }
    }

    /// Whether a place of the source is in a text or a block, and not in what is written around them (the
    /// definitions of the notations).
    fn is_written(&self, at: usize) -> bool {
        let blocks = self.written.blocks;
        let block = blocks.partition_point(|(range, _)| range.start <= at).checked_sub(1);
        let atom = self.atoms.partition_point(|placed| placed.source.start <= at).checked_sub(1);
        holding(at, block, &self.outer, |rank| &blocks[rank].0).next().is_some()
            || holding(at, atom, &self.around, |rank| &self.atoms[rank].source).next().is_some()
    }

    /// Reads some pages, by rank.
    pub(super) fn pages(&self, compiled: &Compiled, pages: Range<usize>) -> Seen {
        let (texts, blocks) = (self.written.texts.len(), self.written.blocks.len());
        let seen = Seen { spots: vec![Vec::new(); texts], anchors: vec![None; texts], boxes: vec![Vec::new(); blocks] };
        let mut reader = Reader { index: self, seen, formulas: Vec::new(), entry: None };
        for (page, sheet) in compiled.document.pages.iter().enumerate().filter(|(page, _)| pages.contains(page)) {
            reader.frame(&sheet.frame, Transform::identity(), page);
            reader.formulas.clear();
            reader.entry = None;
        }
        reader.seen
    }
}

/// Reads the pages of a document.
pub(super) fn read(compiled: &Compiled, written: &Written, starts: &Starts) -> (Vec<TextGeometry>, Vec<BlockGeometry>) {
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
/// `starts` are the starts of the nodes of the source.
pub(crate) fn read_pages(compiled: &Compiled, written: &Traces<'_>, pages: Range<usize>, starts: &Starts) -> Found {
    let mut seen = Index::new(compiled, written, starts).pages(compiled, pages);
    for (spots, (len, _)) in seen.spots.iter_mut().zip(&written.texts) {
        spots.resize(*len, None);
    }
    Found { spots: seen.spots, anchors: seen.anchors, boxes: seen.boxes }
}

/// Where the inside of a frame is on its page once its rotation is taken away: moved so
/// that its center stays where it is. `inside` is how the frame is placed, turn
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
        rtl: false,
        space: false,
    }
}

/// Whether glyphs set together are written from the right to the left: the first is the last of its text. One
/// alone is so when its letter is.
fn from_the_right(text: &TextItem) -> bool {
    match (text.glyphs.first(), text.glyphs.last()) {
        (Some(first), Some(last)) if first.range.start != last.range.start => first.range.start > last.range.start,
        _ => text.text.chars().next().is_some_and(decker_text::from_the_right),
    }
}

impl Reader<'_> {
    /// Reads a frame: a page, or a group of things inside one. `transform` is how the
    /// frame is moved (and possibly rotated or scaled) on its page.
    fn frame(&mut self, frame: &Frame, transform: Transform, page: usize) {
        for (position, item) in frame.items() {
            let here = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Tag(tag) => self.tag(tag),
                // What is in a group can end the entry: groups are gone through all the same.
                FrameItem::Text(_) | FrameItem::Shape(..) | FrameItem::Image(..) if self.entry.is_some() => {}
                FrameItem::Group(group) => {
                    let mut inside = here.pre_concat(group.transform);
                    let size = Point::new(group.frame.width(), group.frame.height());
                    let label = group.label.map(|label| label.resolve());
                    match label.as_ref().map(|label| label.as_str()) {
                        Some(COPY_LABEL) => continue,
                        Some(label) if label.starts_with(ELEMENT_LABEL) => inside = unrotated(inside, size),
                        Some(label) if self.entry.is_none() => {
                            self.labelled(label, spot(page, inside, Point::zero(), size));
                        }
                        Some(_) => {}
                        None => {}
                    }
                    self.frame(&group.frame, inside, page);
                }
                FrameItem::Text(text) => {
                    let metrics = text.font.metrics();
                    let (above, below) = (metrics.ascender.at(text.size), metrics.descender.at(text.size));
                    let rtl = from_the_right(text);
                    let mut x = Abs::zero();
                    for glyph in &text.glyphs {
                        let next = x + glyph.x_advance.at(text.size);
                        // How many characters the glyph shows: several for a ligature.
                        let letters = text.text.get(glyph.range()).unwrap_or_default();
                        let shown = letters.chars().count().max(1);
                        let space = !letters.is_empty() && letters.chars().all(char::is_whitespace);
                        let found =
                            Spot { rtl, space, ..spot(page, here, Point::new(x, -above), Point::new(next, -below)) };
                        self.glyph(glyph.span, shown, found);
                        x = next;
                    }
                }
                FrameItem::Shape(shape, span) => {
                    let size = shape.geometry.bbox_size();
                    self.drawn(*span, spot(page, here, Point::zero(), size.to_point()));
                }
                FrameItem::Image(_, size, span) => self.drawn(*span, spot(page, here, Point::zero(), size.to_point())),
                FrameItem::Link(..) => {}
            }
        }
    }

    /// The start or the end of something on the page: only formulas and the entries of lists are followed.
    fn tag(&mut self, tag: &Tag) {
        match tag {
            Tag::Start(content, _) if content.is::<OutlineEntry>() => self.entry = content.location(),
            Tag::End(location, ..) if self.entry == Some(*location) => self.entry = None,
            Tag::Start(content, _) if content.is::<EquationElem>() => {
                if let (Some(location), Some(start)) = (content.location(), self.index.starts.of(content.span())) {
                    self.formulas.push((location, start));
                }
            }
            Tag::End(location, ..) if self.formulas.last().is_some_and(|(open, _)| open == location) => {
                self.formulas.pop();
            }
            _ => {}
        }
    }

    /// The place of the source something was drawn from: its own, or the start of the formula it is in for what
    /// a notation prints there.
    fn origin(&self, own: Option<usize>) -> Option<usize> {
        match self.formulas.last() {
            Some((_, formula)) if !own.is_some_and(|at| self.index.is_written(at)) => Some(*formula),
            _ => own,
        }
    }

    /// A box the writer labeled: that of an atom or of a part of a block.
    fn labelled(&mut self, label: &str, found: Spot) {
        if let Some(id) = label.strip_prefix(BLOCK_LABEL).and_then(|id| id.parse().ok()) {
            if let Some(rank) = self.index.by_id.get(&BlockId(id)).copied() {
                extend(&mut self.seen.boxes[rank], found);
            }
        } else if let Some(text) =
            label.strip_prefix(TEXT_LABEL).and_then(|name| self.index.written.names.get(name).copied())
        {
            if let Some(slot) = self.seen.anchors.get_mut(text) {
                *slot = Some(found);
            }
            self.in_block_of_text(text, found);
        } else if let Some((text, place)) = label.strip_prefix(ATOM_LABEL).and_then(|rest| rest.rsplit_once('-')) {
            // `7.0` is the first word of the acronym at place 7 (`acronym-box` in the template).
            let place = place.split('.').next().unwrap_or(place);
            let (Some(text), Ok(place)) = (self.index.written.names.get(text).copied(), place.parse::<usize>()) else {
                return;
            };
            if let Some(slot) = self.spots(text).get_mut(place) {
                // The words before a citation are its own, and are not in its box.
                let words = slot.filter(|words| same_place(words, &found));
                *slot = Some(words.map_or(found, |words| Spot {
                    left: words.left.min(found.left),
                    right: words.right.max(found.right),
                    ..found
                }));
            }
            self.in_block_of_text(text, found);
        }
    }

    /// The spots of a text.
    fn spots(&mut self, text: usize) -> &mut Vec<Option<Spot>> {
        let spots = &mut self.seen.spots[text];
        if spots.is_empty() {
            spots.resize(self.index.written.texts[text].0, None);
        }
        spots
    }

    /// Something drawn from a span: it widens the boxes of the blocks it is in.
    fn drawn(&mut self, span: Span, found: Spot) {
        if let Some(at) = self.origin(self.index.starts.of(span)) {
            self.in_blocks_at(at, found);
        }
    }

    /// Widens the boxes of the blocks whose source holds a place of the source.
    fn in_blocks_at(&mut self, at: usize, found: Spot) {
        let blocks = self.index.written.blocks;
        let last = blocks.partition_point(|(range, _)| range.start <= at).checked_sub(1);
        for rank in holding(at, last, &self.index.outer, |rank| &blocks[rank].0) {
            extend(&mut self.seen.boxes[rank], found);
        }
    }

    /// Widens the boxes of the block a text is in.
    fn in_block_of_text(&mut self, text: usize, found: Spot) {
        let block = self.index.written.texts.get(text).and_then(|(_, block)| *block);
        if let Some(rank) = block.and_then(|block| self.index.by_id.get(&block)).copied() {
            extend(&mut self.seen.boxes[rank], found);
        }
    }

    /// A glyph drawn from a span, that shows `shown` characters.
    fn glyph(&mut self, span: (Span, u16), shown: usize, found: Spot) {
        let own = self.index.starts.of(span.0).map(|start| start + usize::from(span.1));
        let Some(at) = self.origin(own) else { return };
        self.in_blocks_at(at, found);
        // A character of a text, if the glyph is one.
        let leaf = self.index.leaves.partition_point(|placed| placed.source.end <= at);
        if let Some(placed) = self.index.leaves.get(leaf).copied().filter(|placed| placed.source.start <= at) {
            // An escaped character is one place whatever its bytes; in a stretch, the
            // place is counted in characters from its start.
            let within = self.index.source.get(placed.source.start..at).map_or(0, |before| before.chars().count());
            let within = within.min(placed.chars.saturating_sub(1));
            // The width of a ligature is shared between its characters.
            let count = shown.min(placed.chars - within).max(1);
            let step = (found.right - found.left) / f64::from(u32::try_from(count).unwrap_or(1));
            let spots = self.spots(placed.text);
            let mut left = if found.rtl { found.right - step } else { found.left };
            for place in placed.offset + within..placed.offset + within + count {
                // The first glyph of a character wins: the hyphen added where a word is
                // cut comes from the same place as the letter before it. But a font of Arabic may draw the dots
                // of a letter apart: from the right they come before it, and take no room.
                let is_mark = |known: &Spot| known.rtl && found.rtl && known.right - known.left < 0.01;
                if let Some(slot) = spots.get_mut(place).filter(|slot| slot.as_ref().is_none_or(is_mark)) {
                    *slot = Some(Spot { left, right: left + step, ..found });
                }
                left += if found.rtl { -step } else { step };
            }
            return;
        }
        // Otherwise, part of an atom: the innermost that holds the place.
        let last = self.index.atoms.partition_point(|placed| placed.source.start <= at).checked_sub(1);
        let Some(rank) = holding(at, last, &self.index.around, |rank| &self.index.atoms[rank].source).next() else {
            return;
        };
        let atom = self.index.atoms[rank];
        if let Some(slot) = self.spots(atom.text).get_mut(atom.offset) {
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

/// For each stretch of the source, the rank of the stretch it is directly inside, if any. The
/// stretches are in the order they start, and two of them are apart or one inside the other.
pub(super) fn outer<'a>(ranges: impl Iterator<Item = &'a Range<usize>>) -> Vec<Option<usize>> {
    // The stretches that are still open at the one being looked at, outermost first, each with
    // its end.
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut outer = Vec::new();
    for (rank, range) in ranges.enumerate() {
        // Those that ended before this one starts are closed.
        while open.last().is_some_and(|(_, end)| *end <= range.start) {
            open.pop();
        }
        outer.push(open.last().map(|(rank, _)| *rank));
        open.push((rank, range.end));
    }
    outer
}

/// The stretches that hold a place of the source, innermost first. `last` is the last that starts
/// before the place, `outer` what [`outer`] says, `range` where each stretch is.
///
/// The last that starts before the place either holds it, or one of those around it does. This is
/// asked for every glyph of the document: looking at every stretch before the place, it took most
/// of the time of reading a thesis.
pub(super) fn holding<'a>(
    at: usize,
    last: Option<usize>,
    outer: &'a [Option<usize>],
    range: impl Fn(usize) -> &'a Range<usize> + 'a,
) -> impl Iterator<Item = usize> + 'a {
    std::iter::successors(last, |rank| outer[*rank]).filter(move |rank| range(*rank).contains(&at))
}

/// Whether two things are drawn on one line of a page.
fn same_place(one: &Spot, other: &Spot) -> bool {
    one.page == other.page && super::same_line(one, other.top, other.bottom)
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
