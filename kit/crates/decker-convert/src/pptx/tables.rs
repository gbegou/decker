//! Tables, as PowerPoint's own (`a:tbl` in a `p:graphicFrame`).
//!
//! A table has a grid of columns with their widths (`a:tblGrid`), then rows (`a:tr`) of
//! cells (`a:tc`). A merged cell spans columns (`gridSpan`) and rows (`rowSpan`); the
//! cells it covers stay in the grid, marked `hMerge` or `vMerge`, as decker keeps them.
//! A cell's properties (`a:tcPr`) hold its borders and its color.
//!
//! No table style is named, so that PowerPoint adds no colors of its own: the header row
//! is marked (`firstRow`) and its colors are written, and the rules are the borders of the cells.

use decker_doc::Align;
use decker_slides::{cell, TableBox, TextBody};
use decker_text::Text;

use super::elements::Placed;
use super::lists::{automatic_numbers, bullet, paragraph_properties};
use super::markup::{dash, emu, frame, hundredths, solid, Orientation};
use super::text::{direction, RunDefaults};
use super::{Part, Writer};

impl Writer<'_> {
    /// A table, in a frame of its own.
    pub(super) fn table(&mut self, part: &mut Part, placed: &Placed<'_>, table: &TableBox) -> String {
        if placed.element.attrs.rotation != 0.0 {
            let place = part.place.clone();
            self.warn(&place, "pptx.table", "PowerPoint cannot rotate a table: the rotation was left out.");
        }
        if !table.table.caption.is_empty() {
            let place = part.place.clone();
            self.warn(&place, "pptx.caption", "PowerPoint tables have no caption: the caption was left out.");
        }
        let grid: String = widths(table, placed.rect.width)
            .iter()
            .map(|width| format!("<a:gridCol w=\"{}\"/>", emu(*width)))
            .collect();
        let rows = table.table.rows.len().max(1);
        let share = |row: usize| table.heights.get(row).copied().unwrap_or(1.0 / rows as f64);
        let size = table.size.or_else(|| self.layout_here(part)?.style.table_size());
        let mut body = String::new();
        for row in 0..table.table.rows.len() {
            body.push_str(&format!("<a:tr h=\"{}\">", emu(placed.rect.height * share(row))));
            for column in 0..table.table.columns.len() {
                body.push_str(&self.cell(part, table, size, row, column));
            }
            body.push_str("</a:tr>");
        }
        let header = if table.table.header_rows > 0 { " firstRow=\"1\"" } else { "" };
        let from_the_right = if table.rtl { " rtl=\"1\"" } else { "" };
        // The frame of a table is never rotated.
        let frame = frame("p:xfrm", placed.rect, Orientation::default());
        format!(
            "<p:graphicFrame><p:nvGraphicFramePr>{}<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/>\
             </p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>{frame}<a:graphic>\
             <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl>\
             <a:tblPr{from_the_right}{header}/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
            placed.identity(""),
        )
    }

    /// One cell: its text of a size, aligned as its column, then its borders and color.
    fn cell(&mut self, part: &mut Part, table: &TableBox, size: Option<f64>, row: usize, column: usize) -> String {
        let grid = &table.table;
        let mut attributes = String::new();
        match grid.merge_at(row, column) {
            Some(merge) if (merge.row, merge.column) == (row, column) => {
                if merge.columns > 1 {
                    attributes.push_str(&format!(" gridSpan=\"{}\"", merge.columns));
                }
                if merge.rows > 1 {
                    attributes.push_str(&format!(" rowSpan=\"{}\"", merge.rows));
                }
            }
            Some(merge) => {
                if column > merge.column {
                    attributes.push_str(" hMerge=\"1\"");
                }
                if row > merge.row {
                    attributes.push_str(" vMerge=\"1\"");
                }
            }
            None => {}
        }
        let align = grid.columns.get(column).map(|own| own.align).unwrap_or(Align::Left);
        // The header takes the accent of the theme and bold text read on it, unless a cell has a color of its own.
        let is_head = row < grid.header_rows;
        let color = is_head.then(|| self.on_accent(part));
        let defaults = RunDefaults { size, font: None, color, bold: is_head };
        let accent = is_head.then(|| self.accent(part));
        let text = grid.cell(row, column).cloned().unwrap_or_default();
        let paragraphs = self.cell_paragraphs(part, &text, align, &defaults);
        let mut properties = String::new();
        // A border that is not there is written too: LibreOffice draws a black one otherwise.
        let line = table.stroke.map_or_else(
            || String::from(" w=\"0\"><a:noFill/>"),
            |stroke| format!(" w=\"{}\">{}{}", emu(stroke.width), solid(stroke.color), dash(stroke.dash)),
        );
        for side in ["lnL", "lnR", "lnT", "lnB"] {
            properties.push_str(&format!("<a:{side}{line}</a:{side}>"));
        }
        if let Some(color) = table.fill(row, column).or(accent) {
            properties.push_str(&solid(color));
        }
        format!(
            "<a:tc{attributes}><a:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</a:txBody>\
             <a:tcPr anchor=\"ctr\">{properties}</a:tcPr></a:tc>"
        )
    }

    /// The text of a cell: one paragraph with its line breaks, or one a line when some are points of a list.
    fn cell_paragraphs(&mut self, part: &mut Part, text: &Text, align: Align, defaults: &RunDefaults) -> String {
        let size = defaults.size.map(|size| format!(" sz=\"{}\"", hundredths(size))).unwrap_or_default();
        let end = format!("<a:endParaRPr{size}/>");
        let body = TextBody { paragraphs: cell::paragraphs(text), ..TextBody::default() };
        // A sign and the space after it are about as wide as the letters are high.
        let room = defaults.size.unwrap_or(18.0);
        if body.paragraphs.iter().all(|paragraph| paragraph.bullet.is_none()) {
            let runs = self.runs(part, text, defaults);
            return format!(
                "<a:p>{}{runs}{end}</a:p>",
                paragraph_properties(Some(align), text.is_rtl().then_some(true), None, (room, room), "")
            );
        }
        let numbers = automatic_numbers(&body);
        let mut out = String::new();
        for (paragraph, numbers) in body.paragraphs.iter().zip(numbers) {
            let rtl = direction(paragraph);
            let runs = self.runs(part, &paragraph.text, defaults);
            let sign = numbers.or_else(|| Some(bullet(paragraph.mark.as_deref().unwrap_or_default())));
            let properties = paragraph_properties(Some(align), rtl, paragraph.bullet.zip(sign), (room, room), "");
            out.push_str(&format!("<a:p>{properties}{runs}{end}</a:p>"));
        }
        out
    }
}

/// The widths of the columns, in points, for a table `total` points wide: those that
/// have a width take it (a share of the table), the others share what is left.
fn widths(table: &TableBox, total: f64) -> Vec<f64> {
    let columns = &table.table.columns;
    let given: f64 = columns.iter().filter_map(|column| column.width).sum();
    let free = columns.iter().filter(|column| column.width.is_none()).count();
    let each = if free == 0 { 0.0 } else { ((1.0 - given).max(0.0) / free as f64).max(0.05) };
    columns.iter().map(|column| column.width.unwrap_or(each) * total).collect()
}
