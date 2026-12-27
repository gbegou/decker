//! What is wider than its room: a formula that runs into the margins, a table whose words are printed
//! over the next column.
//!
//! Typst says nothing of either. They are looked for on the finished pages, from the places
//! `geometry` noted, so it costs no typesetting.

use std::collections::BTreeMap;

use decker_doc::{BlockId, BlockKind, Diagnostic, Document, Part, Place};

use crate::engine::Compiled;
use crate::geometry::{Geometry, Spot};

/// How far something may go past its room before it is said, in points: less is not seen.
const UNSEEN: f64 = 1.5;

/// The formulas and the tables of a document that do not fit where they are printed.
pub fn too_wide(document: &Document, compiled: &Compiled, geometry: &Geometry) -> Vec<Diagnostic> {
    let layout = decker_layout::resolve(&document.layout, &document.meta.language);
    let page = &layout.page;
    let crowded = crowded_tables(geometry);
    let mut found = Vec::new();
    for block in document.blocks() {
        let room = |spot: &Spot| {
            let sheet = compiled.page_size(spot.page).map_or(page.width, |(width, _)| width);
            // A page turned sideways has its own width, and one column.
            if block.attrs.wide || page.columns < 2 || (sheet - page.width).abs() > UNSEEN {
                sheet - page.left - page.right
            } else {
                page.column_width
            }
        };
        let boxes = geometry.block(block.id).map_or(&[][..], |block| &block.boxes);
        let overflows = boxes.iter().any(|spot| spot.right - spot.left > room(spot) + UNSEEN);
        let said = match &block.kind {
            BlockKind::Equation(_) if overflows => Diagnostic::warning(
                "equation.too-wide",
                Place::Block(block.id),
                "The equation is wider than the text and goes into the margins.",
            )
            .with_hint("Cut it into lines: type \\ where a new line can start."),
            // A long table goes on in the next column, so its box may hold two.
            BlockKind::Table(_) if crowded.contains(&block.id) || overflows && page.columns < 2 => Diagnostic::warning(
                "table.too-wide",
                Place::Block(block.id),
                "The table is too wide: some words are printed over the next column or in the margin.",
            )
            .with_hint("Shorten its longest words, change the column widths, or check Landscape page in Properties."),
            _ => continue,
        };
        found.push(said);
    }
    found
}

/// The tables in which what a cell prints covers what another prints beside it.
fn crowded_tables(geometry: &Geometry) -> Vec<BlockId> {
    // What each cell covers, by table, page and row.
    let mut rows: BTreeMap<(BlockId, usize, usize), Vec<Spot>> = BTreeMap::new();
    for text in geometry.texts() {
        let Part::Cell { row, .. } = text.part else { continue };
        let mut cells: BTreeMap<usize, Spot> = BTreeMap::new();
        for spot in text.spots.iter().flatten() {
            cells.entry(spot.page).and_modify(|cell| *cell = around(cell, spot)).or_insert(*spot);
        }
        for (page, cell) in cells {
            rows.entry((text.block, page, row)).or_default().push(cell);
        }
    }
    let covers = |one: &Spot, other: &Spot| {
        let across = one.right.min(other.right) - one.left.max(other.left);
        let down = one.bottom.min(other.bottom) - one.top.max(other.top);
        across > UNSEEN && down > UNSEEN
    };
    let mut found: Vec<BlockId> = Vec::new();
    for ((block, ..), cells) in &rows {
        let crowded = cells.iter().enumerate().any(|(rank, one)| cells[rank + 1..].iter().any(|two| covers(one, two)));
        if crowded && found.last() != Some(block) {
            found.push(*block);
        }
    }
    found
}

/// The box around two others, on the same page.
fn around(one: &Spot, other: &Spot) -> Spot {
    Spot {
        left: one.left.min(other.left),
        right: one.right.max(other.right),
        top: one.top.min(other.top),
        bottom: one.bottom.max(other.bottom),
        ..*one
    }
}
