//! Where the cells of a table are: what a window draws lightly over the pages, since a table is
//! printed with three rules and an empty cell shows nothing at all.
//!
//! Typst does not say how wide it made each column. It is worked out from what is known: the width
//! given to the column, or else the widest thing printed in it, and on which side its text is.

use std::ops::Range;

use decker_doc::{Align, BlockId, BlockKind, Document, Part, Table};
use decker_layout::resolve;
use serde::Serialize;
use ts_rs::TS;

use super::{Geometry, Spot};
use crate::write::{empty_column_width, INSET_ACROSS, INSET_ALONG};

/// Where a cell of a table is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct CellPlace {
    /// Its box on a page, up to the cells beside it.
    pub place: Spot,
    /// Whether it is in a header row.
    pub header: bool,
    /// Whether nothing is written in it.
    pub empty: bool,
}

/// The most cells whose places are looked for: a longer table has enough in it to show where its
/// cells are, and this is asked at each key.
const MOST_CELLS: usize = 400;

/// How far apart the cells of a table are, in points.
struct Gaps {
    /// Between the text of a cell and its left or right edge.
    across: f64,
    /// Between the text of a cell and its top or bottom edge.
    along: f64,
    /// How far the boxes of letters go over and under what Typst counts as their line.
    letters: f64,
}

/// How far the boxes of letters go over a capital, and under the line they stand on, in the size of the
/// text: a mean of the usual fonts.
const OVER_LETTERS: f64 = 0.24;

impl Geometry {
    /// Where the cells of a table are, row by row; none for a table that is not on the pages, that
    /// has very many, or whose columns cannot be told apart (all merged).
    pub fn cells(&self, document: &Document, block: BlockId) -> Vec<CellPlace> {
        let Some((found, BlockKind::Table(table))) = document.block(block).map(|found| (found, &found.kind)) else {
            return Vec::new();
        };
        if table.columns.is_empty() || table.columns.len() * table.rows.len() > MOST_CELLS {
            return Vec::new();
        }
        let layout = resolve(&document.layout, &document.meta.language);
        let size = layout.text.size;
        let gaps = Gaps { across: INSET_ACROSS * size, along: INSET_ALONG * size, letters: OVER_LETTERS * size };
        let room = if found.attrs.wide { layout.page.text_width } else { layout.page.column_width };
        let drawn = |row: usize, column: usize| self.drawn(block, row, column);
        let columns: Option<Vec<(f64, f64)>> = (0..table.columns.len())
            .map(|column| {
                let given = table.columns[column].width.map(|share| share * room);
                let width = given.or_else(|| is_empty(table, column).then(|| empty_column_width(table, &layout)));
                edges(table, column, width, &gaps, &drawn)
            })
            .collect();
        let Some(columns) = columns.map(|columns| side_by_side(table, &columns)) else { return Vec::new() };
        let rows = rows(table, &gaps, &drawn);
        let mut cells = Vec::new();
        for (row, texts) in table.rows.iter().enumerate() {
            for (column, text) in texts.iter().enumerate().filter(|(column, _)| !table.is_covered(row, *column)) {
                let (down, right) = table.merge_at(row, column).map_or((1, 1), |merge| (merge.rows, merge.columns));
                let Some((page, top, bottom)) = rows.get(row).copied().flatten() else { continue };
                // A cell merged over a page break ends with the page.
                let under = rows.get(row..row + down).into_iter().flatten().flatten().filter(|under| under.0 == page);
                let bottom = under.fold(bottom, |lowest, under| lowest.max(under.2));
                let last = columns.len().min(column + right) - 1;
                let place = Spot {
                    page,
                    left: columns[column].0,
                    right: columns[last].1,
                    top,
                    bottom,
                    rtl: false,
                    space: false,
                };
                cells.push(CellPlace { place, header: row < table.header_rows, empty: text.is_empty() });
            }
        }
        cells
    }

    /// The box around what is drawn of a cell, on the page it starts on.
    pub(super) fn drawn(&self, block: BlockId, row: usize, column: usize) -> Option<Spot> {
        let text = self.text(block, &Part::Cell { row, column })?;
        let mut spots = text.spots.iter().flatten().chain(&text.anchor);
        let first = *spots.next()?;
        Some(spots.filter(|spot| spot.page == first.page).fold(first, |all, spot| Spot {
            left: all.left.min(spot.left),
            right: all.right.max(spot.right),
            top: all.top.min(spot.top),
            bottom: all.bottom.max(spot.bottom),
            ..all
        }))
    }
}

/// Whether nothing is written in a column.
pub(crate) fn is_empty(table: &Table, column: usize) -> bool {
    table.rows.iter().all(|row| row.get(column).is_none_or(decker_text::Text::is_empty))
}

/// The left and right edges of a column by itself: `width` wide, or as wide as what is in it. `None`
/// when each of its cells is merged with one of another column.
fn edges(
    table: &Table,
    column: usize,
    width: Option<f64>,
    gaps: &Gaps,
    drawn: &impl Fn(usize, usize) -> Option<Spot>,
) -> Option<(f64, f64)> {
    let alone = |row: &usize| table.merge_at(*row, column).is_none_or(|merge| merge.columns == 1);
    let spots = (0..table.rows.len()).filter(alone).filter_map(|row| drawn(row, column));
    let (left, right) = spots.map(|spot| (spot.left, spot.right)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    let width = width.unwrap_or(right - left + 2.0 * gaps.across);
    Some(match table.columns[column].align {
        Align::Left => (left - gaps.across, left - gaps.across + width),
        Align::Center => (f64::midpoint(left, right) - width / 2.0, f64::midpoint(left, right) + width / 2.0),
        Align::Right => (right + gaps.across - width, right + gaps.across),
    })
}

/// The columns with one edge between two of them, on the side that is known best: next to the text
/// that is set against it.
fn side_by_side(table: &Table, columns: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut columns = columns.to_vec();
    for right in 1..columns.len() {
        let (before, after) = (columns[right - 1].1, columns[right].0);
        let between = match (table.columns[right - 1].align, table.columns[right].align) {
            (_, Align::Left) => after,
            (Align::Right, _) => before,
            _ => f64::midpoint(before, after),
        };
        columns[right - 1].1 = between;
        columns[right].0 = between;
    }
    columns
}

/// The page, the top and the bottom of each row; `None` for one that shows nothing.
fn rows(table: &Table, gaps: &Gaps, drawn: &impl Fn(usize, usize) -> Option<Spot>) -> Vec<Option<(usize, f64, f64)>> {
    let columns: Range<usize> = 0..table.columns.len();
    let mut rows: Vec<Option<(usize, f64, f64)>> = (0..table.rows.len())
        .map(|row| {
            let alone = |column: &usize| table.merge_at(row, *column).is_none_or(|merge| merge.rows == 1);
            let spots = columns.clone().filter(alone).filter_map(|column| {
                let spot = drawn(row, column)?;
                let over = if table.rows[row][column].is_empty() { 0.0 } else { gaps.letters };
                Some(Spot { top: spot.top + over, bottom: spot.bottom - over, ..spot })
            });
            let of = spots.reduce(|a, b| {
                if a.page == b.page {
                    Spot { top: a.top.min(b.top), bottom: a.bottom.max(b.bottom), ..a }
                } else {
                    a
                }
            })?;
            Some((of.page, of.top - gaps.along, of.bottom + gaps.along))
        })
        .collect();
    // Two rows of a page meet halfway between their texts.
    for under in 1..rows.len() {
        let (Some(above), Some(below)) = (rows[under - 1], rows[under]) else { continue };
        if above.0 == below.0 {
            let between = f64::midpoint(above.2, below.1);
            rows[under - 1] = Some((above.0, above.1, between));
            rows[under] = Some((below.0, between, below.2));
        }
    }
    rows
}
