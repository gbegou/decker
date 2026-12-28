//! Tables: a grid of texts.
//!
//! The grid is always full, merged cells included: a cell covered by a merge keeps its place and its
//! text. So a row and a column mean the same thing to the page, to the file and to a script, and
//! undoing a merge gives back what was there. `table_edit.rs` has what adds, removes and merges.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How the content of a column is aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Align {
    /// To the left.
    #[default]
    Left,
    /// Centered.
    Center,
    /// To the right.
    Right,
}

/// A column of a table.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Column {
    /// How its cells are aligned.
    pub align: Align,
    /// Its width as a fraction of the width of the text; `None` for a column as wide as
    /// its content.
    pub width: Option<f64>,
}

/// Cells merged into one. The merged cell shows the text of its top-left cell; the cells
/// it covers stay in the grid, so that rows and columns keep their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Merge {
    /// The row of the top-left cell.
    pub row: usize,
    /// The column of the top-left cell.
    pub column: usize,
    /// How many rows it covers, at least 1.
    pub rows: usize,
    /// How many columns it covers, at least 1.
    pub columns: usize,
}

/// A table.
///
/// The grid is always full: every row has one text per column, which [`Table::new`] and
/// the operations on tables guarantee.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Table {
    /// What holds for a whole column, one entry for each; their number is the width of the grid.
    pub columns: Vec<Column>,
    /// The rows, each with one text per column.
    pub rows: Vec<Vec<Text>>,
    /// How many rows at the top are header rows, repeated when the table continues on
    /// another page.
    pub header_rows: usize,
    /// The merged cells.
    pub merges: Vec<Merge>,
    /// The rows that a tracked change adds or removes, by their ranks from 0. Once a decision leaves no words in one
    /// of them, the row goes; any other row stays, blank.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revised_rows: Vec<usize>,
    /// The columns that a tracked change adds or removes, likewise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revised_columns: Vec<usize>,
    /// The caption; empty for none.
    pub caption: Text,
}

impl Table {
    /// An empty table of a size, with one header row.
    pub fn new(rows: usize, columns: usize) -> Table {
        Table {
            columns: vec![Column::default(); columns],
            // `vec![value; count]` makes a list of `count` copies of the value.
            rows: vec![vec![Text::new(); columns]; rows],
            header_rows: usize::from(rows > 1),
            merges: Vec::new(),
            revised_rows: Vec::new(),
            revised_columns: Vec::new(),
            caption: Text::new(),
        }
    }

    /// The text of a cell; `None` outside the table.
    pub fn cell(&self, row: usize, column: usize) -> Option<&Text> {
        self.rows.get(row)?.get(column)
    }

    /// The text of a cell, lent for changing; `None` outside the table.
    pub fn cell_mut(&mut self, row: usize, column: usize) -> Option<&mut Text> {
        self.rows.get_mut(row)?.get_mut(column)
    }

    /// The merge that covers a cell, if any.
    pub fn merge_at(&self, row: usize, column: usize) -> Option<&Merge> {
        let covers = |merge: &&Merge| {
            (merge.row..merge.row + merge.rows).contains(&row)
                && (merge.column..merge.column + merge.columns).contains(&column)
        };
        self.merges.iter().find(covers)
    }

    /// Whether a cell is hidden by a merge: covered, and not its top-left cell.
    pub fn is_covered(&self, row: usize, column: usize) -> bool {
        self.merge_at(row, column).is_some_and(|merge| (merge.row, merge.column) != (row, column))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_table_is_a_full_grid_with_a_header() {
        let table = Table::new(3, 2);
        assert_eq!((table.rows.len(), table.columns.len(), table.header_rows), (3, 2, 1));
        assert!(table.rows.iter().all(|row| row.len() == 2));
        assert!(table.cell(2, 1).is_some() && table.cell(3, 0).is_none() && table.cell(0, 2).is_none());
        assert_eq!(Table::new(1, 4).header_rows, 0, "a single row is not a header");
    }

    #[test]
    fn a_merge_hides_the_cells_it_covers_but_its_first() {
        let mut table = Table::new(3, 3);
        table.merges.push(Merge { row: 0, column: 1, rows: 2, columns: 2 });
        assert!(!table.is_covered(0, 1), "the top-left cell shows");
        assert!(table.is_covered(0, 2) && table.is_covered(1, 1) && table.is_covered(1, 2));
        assert!(!table.is_covered(0, 0) && !table.is_covered(2, 1));
    }
}
