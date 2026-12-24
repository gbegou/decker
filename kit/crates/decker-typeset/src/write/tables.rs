//! Tables.

use decker_doc::{Align, Block, Part, Table};
use decker_layout::ResolvedLayout;

use super::Writer;
use crate::source::{Call, Value};

impl Writer<'_> {
    /// The call that prints a table: its cells in reading order, each with how far it
    /// spreads, and what is said of its columns.
    pub(super) fn table(&mut self, block: &Block, table: &Table) -> Call {
        let mut cells = Vec::new();
        for (row, texts) in table.rows.iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                // A cell under a merged one is not printed.
                if table.is_covered(row, column) {
                    continue;
                }
                let (rows, columns) = table.merge_at(row, column).map_or((1, 1), |merge| (merge.rows, merge.columns));
                let number = self.text_number(block.id, Part::Cell { row, column });
                cells.push(Value::dict([
                    ("row", row.into()),
                    ("colspan", columns.into()),
                    ("rowspan", rows.into()),
                    ("body", Value::Content(self.text_or_anchor(text, number))),
                ]));
            }
        }
        let aligns = table.columns.iter().map(|column| {
            Value::name(match column.align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            })
        });
        // Widths are given for all columns or for none: a column without one takes what
        // its content needs.
        let widths: Vec<Value> = if table.columns.iter().any(|column| column.width.is_some()) {
            table
                .columns
                .iter()
                .map(|column| column.width.map_or(Value::Auto, |share| Value::Percent(share * 100.0)))
                .collect()
        } else {
            Vec::new()
        };
        let number = self.text_number(block.id, Part::Caption);
        let caption = self.text(&table.caption, number);
        Call::new("decker.table-block")
            .arg(cells)
            .named("columns", table.columns.len().max(1))
            .named("aligns", Value::Array(aligns.collect()))
            .named("widths", widths)
            .named("header", table.header_rows)
            .named("captioned", !caption.is_empty() || block.attrs.label.is_some())
            .named("caption", if caption.is_empty() { Value::None } else { Value::Content(caption) })
            .named("wide", block.attrs.wide)
            .named("grid-lines", self.layout.table_grid)
            .named("long", is_long(table, &self.layout))
    }
}

/// The part of the page above which a table or a listing goes on the next page. A shorter one is
/// moved there whole: one row alone at the top of a page is hard to read.
const LONG: f64 = 0.5;

/// Whether so many points are much of the height a page has for its text.
pub(super) fn is_much(height: f64, layout: &ResolvedLayout) -> bool {
    let page = &layout.page;
    height > LONG * (page.height - page.top - page.bottom)
}

/// Whether a table may be too long for a page. Its height is guessed from its letters, on the
/// high side: a table kept whole that is higher than a page would be printed over its foot.
pub fn is_long(table: &Table, layout: &ResolvedLayout) -> bool {
    let (size, page) = (layout.text.size, &layout.page);
    let even = 1.0 / table.columns.len().max(1) as f64;
    let lines_of = |column: usize, text: &str| {
        let share = table.columns.get(column).and_then(|column| column.width).unwrap_or(even);
        let room = (page.column_width * share - 1.4 * size).max(size);
        let letters = |line: &str| line.chars().count() as f64 * 0.55 * size;
        text.split('\n').map(|line| (letters(line) / room).ceil().max(1.0)).sum::<f64>()
    };
    let rows = table.rows.iter().map(|texts| {
        let lines = texts.iter().enumerate().map(|(column, text)| lines_of(column, &text.to_plain()));
        lines.fold(1.0, f64::max) * (1.0 + layout.text.leading) * size + 0.9 * size
    });
    is_much(rows.sum(), layout)
}
