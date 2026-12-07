//! Tables.

use decker_doc::{Align, Block, Part, Table};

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
    }
}
