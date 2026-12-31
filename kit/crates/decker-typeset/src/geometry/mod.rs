//! Where things are on the pages: the box of every character and of every block.
//!
//! The pages Typst makes are drawings: glyphs at positions. Editing needs the way back:
//! where to draw the caret for a place in a text, and which place a click is at.
//! [`Geometry::read`] goes through the pages once and notes, for each place of each text
//! of the document, the box of what is drawn there (a [`Spot`]); the questions are then
//! answered from these notes:
//!
//! - [`Geometry::caret`]: where the caret stands for a position;
//! - [`Geometry::hit`]: the position at a point of a page;
//! - [`Geometry::line`] and [`Geometry::vertical`]: the ends of a line, the line above
//!   and below, for the Home, End and arrow keys;
//! - [`Geometry::block`]: the boxes of a block, to show it selected or to scroll to it.
//!
//! Lengths are in points, from the top left corner of the page.

mod by_part;
mod cells;
mod read;

pub(crate) use cells::is_empty as is_empty_column;
pub use cells::CellPlace;

pub(crate) use by_part::{Kept, Piece};
pub(crate) use read::{read_pages, span_starts, start_among, Starts, Traces, COPY_LABEL, ELEMENT_LABEL};

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ts_rs::TS;

use decker_doc::{BlockId, Part, Position};

use crate::echo::Landing;
use crate::engine::{Compiled, Origin};
use crate::write::Written;

/// The box of something on a page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Spot {
    /// The page, from 0.
    pub page: usize,
    /// Its left edge.
    pub left: f64,
    /// Its right edge.
    pub right: f64,
    /// Its top edge.
    pub top: f64,
    /// Its bottom edge.
    pub bottom: f64,
    /// Whether it is a letter written from the right: the text before it is at its right. The window has
    /// no use for it.
    #[serde(skip)]
    #[ts(skip)]
    pub rtl: bool,
    /// Whether it is a space. The window has no use for it either.
    #[serde(skip)]
    #[ts(skip)]
    pub space: bool,
}

impl Spot {
    /// The edge its text comes from.
    fn start(&self) -> f64 {
        if self.rtl {
            self.right
        } else {
            self.left
        }
    }

    /// The edge its text goes on from.
    fn end(&self) -> f64 {
        if self.rtl {
            self.left
        } else {
            self.right
        }
    }
}

/// Where the caret stands: a vertical line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Caret {
    /// The page, from 0.
    pub page: usize,
    /// Where the line is, from the left of the page.
    pub x: f64,
    /// Its top end.
    pub top: f64,
    /// Its bottom end.
    pub bottom: f64,
}

/// The places of one text of the document.
#[derive(Debug, Clone, PartialEq)]
pub struct TextGeometry {
    /// The block the text is in.
    pub block: BlockId,
    /// Which text of the block.
    pub part: Part,
    /// For each place of the text, the box of what is drawn there; `None` for a place
    /// that draws nothing (a space dropped at the end of a line, an index mark).
    pub spots: Vec<Option<Spot>>,
    /// Where an empty text is: a box without width, where its caret stands.
    pub anchor: Option<Spot>,
}

/// Where a block is: one box on each page it has something on.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockGeometry {
    /// The block.
    pub id: BlockId,
    /// Its boxes, in the order of the pages.
    pub boxes: Vec<Spot>,
}

/// Where everything of a typeset document is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Geometry {
    /// The texts, in the order they were written. Each is behind an `Arc`, a pointer that
    /// several can hold: after a key all but a few are those of the geometry before.
    texts: Vec<Arc<TextGeometry>>,
    /// The blocks, in the order of the document.
    blocks: Vec<BlockGeometry>,
    /// The rank of each text in `texts`.
    ///
    /// A `HashMap` finds a value by its key without going through the list.
    by_part: HashMap<(BlockId, Part), usize>,
    /// Whether the caption of a table is above it, as the layout says.
    table_captions_above: bool,
}

/// How tall a caret is where nothing says: in an empty block.
const DEFAULT_CARET: f64 = 12.0;

/// The room between an empty cell of the first or last row of a table and its rules, in points; the boxes of
/// letters take half of it.
const BESIDE_ROWS: f64 = 5.0;

/// How tall the caret is in the caption of a table that has none: there is less room than a line has.
const CAPTION_CARET: f64 = 10.0;

/// Half the room the word "Caption" takes in its place, in points.
const CAPTION_HALF: f64 = 25.0;

impl Geometry {
    /// Reads where everything is from compiled pages and what they were written from.
    pub fn read(compiled: &Compiled, written: &Written) -> Geometry {
        Geometry::read_with(compiled, written, &compiled.starts())
    }

    /// Reads as [`Geometry::read`] does, given where the nodes of the source start.
    pub(crate) fn read_with(compiled: &Compiled, written: &Written, starts: &Starts) -> Geometry {
        let table_captions_above = written.table_captions_above;
        if let Origin::Parts(parts) = &compiled.origin {
            if let Some((texts, blocks)) = by_part::read(compiled, written, starts, &parts.pieces()) {
                return Geometry { table_captions_above, ..Geometry::of(texts, blocks) };
            }
        }
        let (texts, blocks) = read::read(compiled, written, starts);
        Geometry { table_captions_above, ..Geometry::of(texts.into_iter().map(Arc::new).collect(), blocks) }
    }

    /// A geometry of these texts and blocks.
    fn of(texts: Vec<Arc<TextGeometry>>, blocks: Vec<BlockGeometry>) -> Geometry {
        let by_part = texts.iter().enumerate().map(|(rank, text)| ((text.block, text.part.clone()), rank)).collect();
        Geometry { texts, blocks, by_part, table_captions_above: false }
    }

    /// This geometry with the texts and boxes of the blocks `old` replaced by others, and what
    /// is under them on the page of `landing` moved with it (see `crate::echo`).
    pub(crate) fn patched(
        &self,
        old: &BTreeSet<BlockId>,
        texts: Vec<Arc<TextGeometry>>,
        blocks: Vec<BlockGeometry>,
        landing: Option<&Landing>,
    ) -> Geometry {
        let first = self.texts.iter().position(|text| old.contains(&text.block)).unwrap_or(self.texts.len());
        let mut all: Vec<Arc<TextGeometry>> = self.texts[..first].to_vec();
        all.extend(texts);
        let page = landing.map_or(0, Landing::page);
        for text in self.texts[first..].iter().filter(|text| !old.contains(&text.block)) {
            // What is under the blocks starts on their page.
            let start = text.spots.iter().flatten().next().or(text.anchor.as_ref());
            let here = start.is_some_and(|spot| spot.page == page);
            let mut text = Arc::clone(text);
            if let Some(landing) = landing.filter(|_| here) {
                // `make_mut` copies the text first when another geometry holds it too.
                let own = Arc::make_mut(&mut text);
                for spot in own.spots.iter_mut().flatten().chain(&mut own.anchor) {
                    landing.push(spot);
                }
            }
            all.push(text);
        }
        let mut boxes: Vec<BlockGeometry> =
            self.blocks.iter().filter(|block| !old.contains(&block.id)).cloned().collect();
        for spot in boxes.iter_mut().flat_map(|block| &mut block.boxes) {
            if let Some(landing) = landing {
                landing.push(spot);
            }
        }
        boxes.extend(blocks);
        Geometry { table_captions_above: self.table_captions_above, ..Geometry::of(all, boxes) }
    }

    /// Where texts are, with no blocks around them: what a presentation gives for the
    /// texts of one element (`crate::slides::ElementGeometry`).
    pub(crate) fn of_texts(texts: Vec<TextGeometry>) -> Geometry {
        Geometry::of(texts.into_iter().map(Arc::new).collect(), Vec::new())
    }

    /// The texts, in the order they were written.
    pub fn texts(&self) -> &[Arc<TextGeometry>] {
        &self.texts
    }

    /// Whether the captions of tables are above them.
    pub fn table_captions_above(&self) -> bool {
        self.table_captions_above
    }

    /// Where a block is; `None` for a block that is not on the pages.
    pub fn block(&self, id: BlockId) -> Option<&BlockGeometry> {
        self.blocks.iter().find(|block| block.id == id)
    }

    /// The places of a text.
    fn text(&self, block: BlockId, part: &Part) -> Option<&TextGeometry> {
        // The key is built by cloning the part: a `HashMap` is asked with a key of the
        // type it holds.
        self.by_part.get(&(block, part.clone())).map(|rank| &*self.texts[*rank])
    }

    /// Whether the place of a text is drawn on another line than the one before it.
    fn starts_line(text: &TextGeometry, offset: usize) -> bool {
        let Some(before) = offset.checked_sub(1).and_then(|before| text.spots.get(before)?.as_ref()) else {
            return false;
        };
        let here = text.spots.get(offset).and_then(Option::as_ref);
        here.is_some_and(|here| here.page != before.page || !same_line(here, before.top, before.bottom))
    }

    /// Whether what is drawn at a position is on another line than what is before it: a word was cut there, or the
    /// space that ended the line is.
    pub fn is_cut(&self, position: &Position) -> bool {
        self.text(position.block, &position.part).is_some_and(|text| Geometry::starts_line(text, position.offset))
    }

    /// Whether the place just before a position is a space.
    pub fn is_after_space(&self, position: &Position) -> bool {
        let text = self.text(position.block, &position.part);
        let before = position.offset.checked_sub(1).and_then(|before| *text?.spots.get(before)?);
        before.is_some_and(|spot| spot.space)
    }

    /// Where the caret stands after what is before a position, which is at the end of its line when the position is
    /// where the next one starts: where the End key puts it.
    pub fn caret_after(&self, position: &Position) -> Option<Caret> {
        let text = self.text(position.block, &position.part)?;
        let spot = position.offset.checked_sub(1).and_then(|before| *text.spots.get(before)?)?;
        Some(Caret { page: spot.page, x: spot.end(), top: spot.top, bottom: spot.bottom })
    }

    /// Where the caret stands for a position; `None` when its text is not on the pages.
    ///
    /// The caret is at the left of what is drawn at its place. Where nothing is drawn
    /// there (the end of the text, a space dropped at the end of a line), it is at the
    /// right of the nearest thing drawn before, or at the left of the nearest after.
    /// For a letter written from the right, left and right change places.
    pub fn caret(&self, position: &Position) -> Option<Caret> {
        let text = self.text(position.block, &position.part)?;
        let offset = position.offset.min(text.spots.len());
        if let Some(Some(spot)) = text.spots.get(offset) {
            return Some(Caret { page: spot.page, x: spot.start(), top: spot.top, bottom: spot.bottom });
        }
        // `rev` goes backwards; `flatten` skips the places that draw nothing.
        if let Some(spot) = text.spots[..offset].iter().rev().flatten().next() {
            return Some(Caret { page: spot.page, x: spot.end(), top: spot.top, bottom: spot.bottom });
        }
        if let Some(spot) = text.spots[offset..].iter().flatten().next() {
            return Some(Caret { page: spot.page, x: spot.start(), top: spot.top, bottom: spot.bottom });
        }
        if let Some(anchor) = text.anchor {
            return Some(Caret { page: anchor.page, x: anchor.left, top: anchor.top, bottom: anchor.bottom });
        }
        if position.part == Part::Caption {
            return self.empty_caption(position.block);
        }
        // A text that draws nothing: the caret is at the top left of its block.
        let first = self.block(position.block)?.boxes.first()?;
        let bottom = first.bottom.min(first.top + DEFAULT_CARET).max(first.top + 1.0);
        Some(Caret { page: first.page, x: first.left, top: first.top, bottom })
    }

    /// Where the caret stands in a caption without words, which nothing on the page shows: in
    /// the middle of the room the caption will take. That is under a figure, and above a
    /// table unless the layout says otherwise: in a cell the caret would seem to be in the cell.
    fn empty_caption(&self, id: BlockId) -> Option<Caret> {
        let boxes = &self.block(id)?.boxes;
        let above = self.table_captions_above;
        // The row beside the caption: whether it is there at all, and whether something is written in it.
        let row_of = |text: &TextGeometry| match text.part {
            Part::Cell { row, .. } if text.block == id => Some((row, !text.spots.is_empty())),
            _ => None,
        };
        let rows = || self.texts.iter().filter_map(|text| row_of(text));
        let Some(beside) = (if above { rows().map(|(row, _)| row).min() } else { rows().map(|(row, _)| row).max() })
        else {
            let Spot { page, left, right, bottom, .. } = *boxes.last()?;
            return Some(Caret { page, x: f64::midpoint(left, right), top: bottom, bottom: bottom + DEFAULT_CARET });
        };
        let gap = if rows().any(|(row, written)| written && row == beside) { BESIDE_ROWS / 2.0 } else { BESIDE_ROWS };
        let table = if above { *boxes.first()? } else { *boxes.last()? };
        let middle = f64::midpoint(table.left, table.right);
        let over = (middle, table.top - gap - CAPTION_CARET);
        let under = (middle, table.bottom + gap);
        let aside = (self.right_of_rows(id, beside).max(table.right) + BESIDE_ROWS + CAPTION_HALF, table.top);
        // Right under a heading there is no room above a table: its caption is then written beside it.
        let places = if above { [over, aside, under] } else { [under, aside, over] };
        let caret = |(x, top): (f64, f64)| Caret { page: table.page, x, top, bottom: top + CAPTION_CARET };
        let mut free = places.into_iter().map(caret).filter(|caret| self.is_free(caret, id, &table));
        Some(free.next().unwrap_or_else(|| caret(places[0])))
    }

    /// How far a row of a table goes to the right. Nothing is drawn in an empty cell, whose text has only a place at
    /// its left: the last column is then taken to be as wide as the one before it.
    fn right_of_rows(&self, table: BlockId, row: usize) -> f64 {
        /// How wide a table of one column is when nothing is written in it.
        const ALONE: f64 = 60.0;
        let cell = |column: usize| self.drawn(table, row, column);
        let of_row = |text: &&Arc<TextGeometry>| {
            text.block == table && matches!(text.part, Part::Cell { row: own, .. } if own == row)
        };
        let last = self.texts.iter().filter(of_row).count().saturating_sub(1);
        let Some(Spot { left, right, .. }) = cell(last) else { return 0.0 };
        let before = last.checked_sub(1).and_then(cell).map(|before| before.left);
        right.max(left + before.map_or(ALONE, |before| left - before))
    }

    /// Whether nothing is printed where the word "Caption" goes, around the caret of the empty caption of a
    /// table. What the table is in (a theorem) is not counted.
    fn is_free(&self, caret: &Caret, table: BlockId, around: &Spot) -> bool {
        /// How much of a line may be under the word: the room below its letters.
        const TOUCH: f64 = 2.0;
        let hides = |spot: &Spot| {
            let holds = spot.top <= around.top && spot.bottom >= around.bottom;
            spot.page == caret.page
                && !(holds && spot.left <= around.left && spot.right >= around.right)
                && spot.left < caret.x + CAPTION_HALF
                && spot.right > caret.x - CAPTION_HALF
                && spot.top < caret.bottom - TOUCH
                && spot.bottom > caret.top + TOUCH
        };
        !self.blocks.iter().filter(|block| block.id != table).any(|block| block.boxes.iter().any(hides))
    }

    /// The boxes of a stretch of a text, one for each line it runs over: what is
    /// painted behind a selection. Empty when the stretch draws nothing.
    pub fn stretch(&self, block: BlockId, part: &Part, start: usize, end: usize) -> Vec<Spot> {
        let Some(text) = self.text(block, part) else { return Vec::new() };
        let end = end.min(text.spots.len());
        let mut boxes: Vec<Spot> = Vec::new();
        for spot in text.spots.get(start..end).into_iter().flatten().flatten() {
            match boxes.last_mut() {
                // On the line of the box before: the box grows.
                Some(last) if last.page == spot.page && same_line(spot, last.top, last.bottom) => {
                    last.left = last.left.min(spot.left);
                    last.right = last.right.max(spot.right);
                    last.top = last.top.min(spot.top);
                    last.bottom = last.bottom.max(spot.bottom);
                }
                _ => boxes.push(*spot),
            }
        }
        boxes
    }

    /// The block whose box holds a point of a page, the innermost when several do
    /// (a paragraph inside a theorem); `None` for a point in a margin.
    pub fn block_at(&self, page: usize, x: f64, y: f64) -> Option<BlockId> {
        let holds =
            |spot: &Spot| spot.page == page && spot.left <= x && x <= spot.right && spot.top <= y && y <= spot.bottom;
        // The smallest box that holds the point is the innermost.
        let area = |spot: &Spot| (spot.right - spot.left) * (spot.bottom - spot.top);
        self.blocks
            .iter()
            .flat_map(|block| block.boxes.iter().filter(|spot| holds(spot)).map(move |spot| (area(spot), block.id)))
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(_, id)| id)
    }

    /// The position at a point of a page: the place nearest to it, in the line nearest
    /// to it. `None` for a page without text.
    pub fn hit(&self, page: usize, x: f64, y: f64) -> Option<Position> {
        let mut best: Option<(f64, f64, usize, usize)> = None;
        for (rank, text) in self.texts.iter().enumerate() {
            // An empty text is its anchor, which stands for its only place.
            let places = text.spots.iter().chain(text.spots.is_empty().then_some(&text.anchor));
            for (place, spot) in places.enumerate() {
                let Some(spot) = spot.filter(|spot| spot.page == page) else { continue };
                let (away, aside) = (distance(y, spot.top, spot.bottom), distance(x, spot.left, spot.right));
                // The line first, then the place in the line.
                if best.is_none_or(|(best_away, best_aside, ..)| (away, aside) < (best_away, best_aside)) {
                    best = Some((away, aside, rank, place));
                }
            }
        }
        let (_, _, rank, place) = best?;
        let text = &self.texts[rank];
        let Some(spot) = text.spots.get(place).copied().flatten() else {
            return Some(Position { block: text.block, part: text.part.clone(), offset: 0 });
        };
        // The half of a character its text goes on from is the place after it.
        let after = (x > f64::midpoint(spot.left, spot.right)) != spot.rtl;
        // After the last of a line comes the start of the next, where nobody pointed.
        let after = after && !Geometry::starts_line(text, place + 1);
        Some(Position { block: text.block, part: text.part.clone(), offset: place + usize::from(after) })
    }

    /// Whether a point of a page is under all its texts, but those of notes.
    pub fn is_under_all(&self, page: usize, y: f64) -> bool {
        let texts = self.texts.iter().filter(|text| !matches!(text.part, Part::Note { .. }));
        texts
            .flat_map(|text| text.spots.iter().flatten().chain(&text.anchor))
            .all(|spot| spot.page != page || spot.bottom < y)
    }

    /// The first and the last place of the line a position is on, in its text: where the
    /// Home and End keys go.
    pub fn line(&self, position: &Position) -> Option<(usize, usize)> {
        let text = self.text(position.block, &position.part)?;
        let caret = self.caret(position)?;
        let on_line = |spot: &Spot| spot.page == caret.page && same_line(spot, caret.top, caret.bottom);
        let places = || text.spots.iter().enumerate().filter_map(|(place, spot)| Some((place, spot.as_ref()?)));
        let first = places().find(|(_, spot)| on_line(spot))?.0;
        let last = places().rfind(|(_, spot)| on_line(spot))?.0;
        Some((first, last + 1))
    }

    /// The position one line above or below another, as near as can be to the distance
    /// `x` from the left of the page: where the up and down arrows go. `None` at the top
    /// of the first page and at the bottom of the last.
    ///
    /// The caller keeps `x` from one press of an arrow to the next, so that going down
    /// through a short line does not move the caret to the left for good.
    pub fn vertical(&self, position: &Position, down: bool, x: f64) -> Option<Position> {
        let caret = self.caret(position)?;
        // The lines after (or before) this one: what is drawn on the same page clear of
        // the caret's line, or on a later (earlier) page.
        let beyond = |spot: &Spot| match (down, spot.page.cmp(&caret.page)) {
            (true, std::cmp::Ordering::Equal) => spot.top >= caret.bottom - 0.5,
            (false, std::cmp::Ordering::Equal) => spot.bottom <= caret.top + 0.5,
            (true, order) => order == std::cmp::Ordering::Greater,
            (false, order) => order == std::cmp::Ordering::Less,
        };
        // How far a spot is in the direction of travel: pages first, then height.
        let rank = |spot: &Spot| {
            let page = if down { spot.page } else { usize::MAX - spot.page };
            (page, if down { spot.top } else { -spot.bottom })
        };
        let spots =
            || self.texts.iter().flat_map(|text| text.spots.iter().chain(std::iter::once(&text.anchor)).flatten());
        let nearest = spots()
            .filter(|spot| beyond(spot))
            .min_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal))?;
        self.hit(nearest.page, x, f64::midpoint(nearest.top, nearest.bottom))
    }
}

/// How far a value is from a range: 0 inside it.
fn distance(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low - value
    } else if value > high {
        value - high
    } else {
        0.0
    }
}

/// Whether a spot is on the line that spans `top..bottom`: more than half of the
/// shorter of the two is shared.
fn same_line(spot: &Spot, top: f64, bottom: f64) -> bool {
    let shared = spot.bottom.min(bottom) - spot.top.max(top);
    shared > 0.5 * (spot.bottom - spot.top).min(bottom - top)
}

#[cfg(test)]
pub(crate) mod tests;
