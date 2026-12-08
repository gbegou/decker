//! Tables as Word tables.
//!
//! A Word table is `<w:tbl>`: its properties (`w:tblPr`: width, borders), the widths of
//! its columns (`w:tblGrid`), then rows (`w:tr`) of cells (`w:tc`), each cell holding
//! paragraphs. A cell that spans columns says how many (`w:gridSpan`) and the cells it
//! covers are left out; a cell that spans rows starts a vertical merge
//! (`<w:vMerge w:val="restart"/>`) that the cells under it continue (`<w:vMerge/>`).
//!
//! Tables are ruled as `booktabs` rules them (a line above, one under the header, one
//! below), or around every cell when the layout asks for a grid. Header rows are
//! repeated by Word at the top of each page the table runs onto.

use decker_doc::{Align, Block, Table};

use super::markup::{style, twips};
use super::Writer;

/// A rule of a table: a single line half a point thick.
const RULE: &str = "w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"";

/// A heavier rule, for the top and the bottom.
const HEAVY: &str = "w:val=\"single\" w:sz=\"8\" w:space=\"0\" w:color=\"000000\"";

impl Writer<'_> {
    /// A table and its caption, above or below it as the layout says.
    pub(super) fn table(&mut self, block: &Block, table: &Table) -> String {
        let caption = self.caption(block, &table.caption);
        let widths = self.column_widths(block, table);
        let mut out = String::from("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:jc w:val=\"center\"/>");
        out.push_str(&format!("<w:tblBorders><w:top {HEAVY}/>"));
        if self.layout.table_grid {
            out.push_str(&format!("<w:left {RULE}/><w:bottom {HEAVY}/><w:right {RULE}/>"));
            out.push_str(&format!("<w:insideH {RULE}/><w:insideV {RULE}/>"));
        } else {
            out.push_str(&format!("<w:bottom {HEAVY}/>"));
        }
        out.push_str("</w:tblBorders><w:tblLayout w:type=\"fixed\"/>");
        out.push_str(
            "<w:tblCellMar><w:left w:w=\"100\" w:type=\"dxa\"/><w:right w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar>",
        );
        out.push_str("</w:tblPr><w:tblGrid>");
        for width in &widths {
            out.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
        }
        out.push_str("</w:tblGrid>");
        for row in 0..table.rows.len() {
            out.push_str(&self.row(table, row, &widths));
        }
        out.push_str("</w:tbl>");
        if self.layout.captions.table_above {
            format!("{caption}{out}")
        } else {
            format!("{out}{caption}")
        }
    }

    /// The widths of the columns, in twentieths of a point: those the document gives,
    /// and the width left shared among the others.
    fn column_widths(&self, block: &Block, table: &Table) -> Vec<i64> {
        let width = self.width_of(block);
        let given: f64 = table.columns.iter().filter_map(|column| column.width).sum::<f64>() * width;
        let free = table.columns.iter().filter(|column| column.width.is_none()).count();
        // A count of columns is small: as a number with a fraction it is exact.
        let share = if free == 0 { 0.0 } else { ((width - given).max(36.0 * free as f64)) / free as f64 };
        table.columns.iter().map(|column| twips(column.width.map_or(share, |fraction| fraction * width))).collect()
    }

    /// One row: its cells, merged as the table says.
    fn row(&mut self, table: &Table, row: usize, widths: &[i64]) -> String {
        let header = row < table.header_rows && table.rows.len() > 1;
        let mut out = String::from(if header { "<w:tr><w:trPr><w:tblHeader/></w:trPr>" } else { "<w:tr>" });
        let mut column = 0;
        while column < table.columns.len() {
            let merge = table.merge_at(row, column).copied();
            let (columns, rows) = merge.map_or((1, 1), |merge| (merge.columns.max(1), merge.rows.max(1)));
            // A merge seen from a column after its first: that cell is covered.
            let start = merge.map_or(column, |merge| merge.column);
            let columns = columns - (column - start);
            let first_row = merge.is_none_or(|merge| merge.row == row);
            let mut properties = format!(
                "<w:tcW w:w=\"{}\" w:type=\"dxa\"/>",
                widths[column..(column + columns).min(widths.len())].iter().sum::<i64>()
            );
            if columns > 1 {
                properties.push_str(&format!("<w:gridSpan w:val=\"{columns}\"/>"));
            }
            if rows > 1 {
                properties.push_str(if first_row { "<w:vMerge w:val=\"restart\"/>" } else { "<w:vMerge/>" });
            }
            if row + 1 == table.header_rows && !self.layout.table_grid {
                properties.push_str(&format!("<w:tcBorders><w:bottom {RULE}/></w:tcBorders>"));
            }
            // Only the first cell of a merge shows its text; the cells under it are
            // empty, but their texts are written all the same when they hold some, so
            // that nothing is lost.
            let content = match table.cell(row, column) {
                Some(text) if first_row || !text.is_empty() => self.text(text),
                _ => String::new(),
            };
            let align = match table.columns.get(column).map(|column| column.align) {
                Some(Align::Center) => "<w:jc w:val=\"center\"/>",
                Some(Align::Right) => "<w:jc w:val=\"right\"/>",
                _ => "",
            };
            let paragraph = self.paragraph(&format!("{}{align}", style("TableText")), &content);
            out.push_str(&format!("<w:tc><w:tcPr>{properties}</w:tcPr>{paragraph}</w:tc>"));
            column += columns;
        }
        out.push_str("</w:tr>");
        out
    }
}
