//! Tables of an HTML page.
//!
//! The rows are gathered whatever the element around them (`<thead>`, `<tbody>`, or none).
//! Cells that span rows or columns are given a merge and the cells they cover are left
//! empty, which is how the model has them. Header rows are those of a `<thead>`, or those
//! made of `<th>` cells alone, at the top.

use decker_doc::{Align, BlockKind, Column, Merge, Table};
use decker_text::Text;
use dom_query::NodeRef;

use super::read::Reader;
use super::read_inline::{attribute, declarations};

/// The most a cell may span: pages with `colspan="1000"` are not to make a huge grid.
const SPAN_LIMIT: usize = 64;

/// A cell as written in the page.
struct Cell {
    /// Its text.
    text: Text,
    /// How many columns it takes.
    columns: usize,
    /// How many rows it takes.
    rows: usize,
    /// A `<th>`.
    header: bool,
    /// How its text is aligned.
    align: Align,
}

impl Reader {
    /// A table: it is one block, with its caption.
    pub(super) fn table(&mut self, node: &NodeRef) {
        self.flush();
        let mut caption = Text::new();
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        let mut in_head = 0;
        gather(self, node, &mut rows, &mut caption, &mut in_head);
        if rows.is_empty() {
            return;
        }
        let header_rows =
            if in_head > 0 { in_head } else { rows.iter().take_while(|row| row.iter().all(|c| c.header)).count() };
        self.blocks.push(BlockKind::Table(grid(rows, header_rows, caption)));
    }
}

/// Goes through the elements of a table in the order of the page, nested tables excluded.
fn gather(reader: &Reader, node: &NodeRef, rows: &mut Vec<Vec<Cell>>, caption: &mut Text, in_head: &mut usize) {
    for child in node.children() {
        let name = child.node_name().map(|name| name.to_lowercase()).unwrap_or_default();
        match name.as_str() {
            "caption" => *caption = reader.text_of(&child),
            "tr" => {
                let cells: Vec<Cell> = child.children().iter().filter_map(|cell| cell_of(reader, cell)).collect();
                // A `<thead>` row is a header row, whatever its cells are.
                if node.node_name().is_some_and(|parent| parent.eq_ignore_ascii_case("thead")) {
                    *in_head += 1;
                }
                rows.push(cells);
            }
            "thead" | "tbody" | "tfoot" => gather(reader, &child, rows, caption, in_head),
            _ => {}
        }
    }
}

/// A `<td>` or a `<th>` read; `None` for any other element.
fn cell_of(reader: &Reader, node: &NodeRef) -> Option<Cell> {
    let name = node.node_name()?.to_lowercase();
    if name != "td" && name != "th" {
        return None;
    }
    let span = |attribute_name: &str| {
        attribute(node, attribute_name).trim().parse::<usize>().unwrap_or(1).clamp(1, SPAN_LIMIT)
    };
    let side = declarations(node)
        .into_iter()
        .find(|(property, _)| property == "text-align")
        .map(|(_, value)| value)
        .unwrap_or_else(|| attribute(node, "align").to_lowercase());
    let align = match side.as_str() {
        "center" => Align::Center,
        "right" => Align::Right,
        _ => Align::Left,
    };
    Some(Cell {
        text: reader.text_of(node),
        columns: span("colspan"),
        rows: span("rowspan"),
        header: name == "th",
        align,
    })
}

/// Lays the cells on a rectangular grid: a cell that spans takes the places after and
/// below it, and the rows are made as long as the longest.
fn grid(rows: Vec<Vec<Cell>>, header_rows: usize, caption: Text) -> Table {
    let mut taken: Vec<Vec<bool>> = vec![Vec::new(); rows.len()];
    let mut placed: Vec<(usize, usize, Cell)> = Vec::new();
    for (row, cells) in rows.into_iter().enumerate() {
        let mut column = 0;
        for cell in cells {
            while taken[row].get(column).copied().unwrap_or(false) {
                column += 1;
            }
            for covered in row..(row + cell.rows).min(taken.len()) {
                if taken[covered].len() < column + cell.columns {
                    taken[covered].resize(column + cell.columns, false);
                }
                taken[covered][column..column + cell.columns].fill(true);
            }
            let width = cell.columns;
            placed.push((row, column, cell));
            column += width;
        }
    }
    let width = Table::width(taken.len(), taken.iter().map(Vec::len).max().unwrap_or(0));
    let mut table = Table::new(taken.len(), width);
    table.header_rows = header_rows.min(taken.len());
    table.caption = caption;
    for (row, column, cell) in placed.into_iter().filter(|(_, column, _)| *column < width) {
        // `align` of a column is that of the first cell found in it.
        if table.columns[column] == Column::default() {
            table.columns[column].align = cell.align;
        }
        let rows = cell.rows.min(table.rows.len() - row);
        if rows > 1 || cell.columns > 1 {
            table.merges.push(Merge { row, column, rows, columns: cell.columns });
        }
        table.rows[row][column] = cell.text;
    }
    table.settled()
}
