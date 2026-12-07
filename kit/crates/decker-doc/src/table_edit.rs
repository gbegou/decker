//! Changing the shape of a table: rows and columns added and removed, cells merged.
//!
//! These work on a [`Table`] alone and keep it sound: the grid stays full, the merged
//! cells follow the rows and columns they cover, the header rows are counted again. The
//! editing commands (`edit/tables.rs`) call them on a copy of the table and put the copy
//! in the document with one operation.

use decker_text::Text;

use crate::table::{Column, Merge, Table};

/// A row or a column: the two directions a table is changed along. Naming them lets one
/// function do for both what would otherwise be written twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// A row.
    Row,
    /// A column.
    Column,
}

impl Merge {
    /// Where the merge starts and how many lines it covers, along rows or columns, lent
    /// for changing.
    fn extent(&mut self, line: Line) -> (&mut usize, &mut usize) {
        match line {
            Line::Row => (&mut self.row, &mut self.rows),
            Line::Column => (&mut self.column, &mut self.columns),
        }
    }

    /// Whether the merge covers more than one cell: one that does not is no merge.
    fn is_real(&self) -> bool {
        self.rows * self.columns > 1
    }

    /// Whether two merges share a cell.
    fn overlaps(&self, other: &Merge) -> bool {
        let apart = |start: usize, count: usize, other_start: usize, other_count: usize| {
            start + count <= other_start || other_start + other_count <= start
        };
        !apart(self.row, self.rows, other.row, other.rows)
            && !apart(self.column, self.columns, other.column, other.columns)
    }
}

impl Table {
    /// Adds an empty row before row `at` (after the last when `at` is the number of
    /// rows). A row added among the header rows is a header row; one added inside a
    /// merged cell is covered by it. Gives `false`, changing nothing, when `at` is past
    /// the end.
    pub fn insert_row(&mut self, at: usize) -> bool {
        if at > self.rows.len() {
            return false;
        }
        self.rows.insert(at, vec![Text::new(); self.columns.len()]);
        if at < self.header_rows {
            self.header_rows += 1;
        }
        self.merges_after_insert(Line::Row, at);
        true
    }

    /// Adds an empty column before column `at`, with the alignment of the column it is
    /// added next to. Gives `false`, changing nothing, when `at` is past the end.
    pub fn insert_column(&mut self, at: usize) -> bool {
        if at > self.columns.len() {
            return false;
        }
        // The column before, or the one after for a first column, gives its alignment.
        let like = self.columns.get(at.saturating_sub(1)).or(self.columns.first()).copied().unwrap_or_default();
        self.columns.insert(at, Column { align: like.align, width: None });
        for row in &mut self.rows {
            row.insert(at, Text::new());
        }
        self.merges_after_insert(Line::Column, at);
        true
    }

    /// Removes a row, with what its cells hold. Gives `false`, changing nothing, when
    /// there is no such row.
    pub fn remove_row(&mut self, row: usize) -> bool {
        if row >= self.rows.len() {
            return false;
        }
        self.rows.remove(row);
        if row < self.header_rows {
            self.header_rows -= 1;
        }
        self.merges_after_remove(Line::Row, row);
        true
    }

    /// Removes a column, with what its cells hold. Gives `false`, changing nothing, when
    /// there is no such column.
    pub fn remove_column(&mut self, column: usize) -> bool {
        if column >= self.columns.len() {
            return false;
        }
        self.columns.remove(column);
        for row in &mut self.rows {
            row.remove(column);
        }
        self.merges_after_remove(Line::Column, column);
        true
    }

    /// Merges cells into one. The merges it would overlap are undone first. Gives
    /// `false`, changing nothing, when the cells are not all in the table or are a single
    /// cell.
    pub fn merge(&mut self, merge: Merge) -> bool {
        let inside = merge.row + merge.rows <= self.rows.len() && merge.column + merge.columns <= self.columns.len();
        if !inside || !merge.is_real() {
            return false;
        }
        self.merges.retain(|old| !old.overlaps(&merge));
        self.merges.push(merge);
        true
    }

    /// Undoes the merge that covers a cell. Gives `false` when the cell is not merged.
    pub fn unmerge(&mut self, row: usize, column: usize) -> bool {
        let before = self.merges.len();
        let cell = Merge { row, column, rows: 1, columns: 1 };
        self.merges.retain(|merge| !merge.overlaps(&cell));
        self.merges.len() != before
    }

    /// Moves and grows the merges for a row or column added before line `at`.
    fn merges_after_insert(&mut self, line: Line, at: usize) {
        for merge in &mut self.merges {
            let (start, count) = merge.extent(line);
            if at <= *start {
                *start += 1;
            } else if at < *start + *count {
                *count += 1;
            }
        }
    }

    /// Moves and shrinks the merges for row or column `at` removed. A merge left with one
    /// cell is no merge any more.
    fn merges_after_remove(&mut self, line: Line, at: usize) {
        for merge in &mut self.merges {
            let (start, count) = merge.extent(line);
            if at < *start {
                *start -= 1;
            } else if at < *start + *count {
                *count -= 1;
            }
        }
        // A merge whose only row or column was removed covers nothing: it goes too.
        self.merges.retain(|merge| merge.rows > 0 && merge.columns > 0 && merge.is_real());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 × 3 table whose cells say where they are, with a merge of four cells in its
    /// lower right corner.
    fn table() -> Table {
        let mut table = Table::new(3, 3);
        for (r, row) in table.rows.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                *cell = Text::plain(&format!("{r}{c}"));
            }
        }
        table.merges.push(Merge { row: 1, column: 1, rows: 2, columns: 2 });
        table
    }

    /// The texts of a row, joined.
    fn row(table: &Table, row: usize) -> String {
        table.rows[row].iter().map(Text::to_plain).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_row_added_among_the_header_rows_is_one_of_them() {
        let mut table = table();
        assert!(table.insert_row(0));
        assert_eq!((table.rows.len(), table.header_rows), (4, 2));
        assert_eq!((row(&table, 0).as_str(), row(&table, 1).as_str()), ("  ", "00 01 02"));
        assert_eq!(table.merges, [Merge { row: 2, column: 1, rows: 2, columns: 2 }], "the merge moved down");
        assert!(table.insert_row(4) && !table.insert_row(9));
        assert_eq!(table.header_rows, 2);
    }

    #[test]
    fn a_line_added_inside_a_merge_is_covered_by_it() {
        let mut table = table();
        assert!(table.insert_row(2) && table.insert_column(2));
        assert_eq!(table.merges, [Merge { row: 1, column: 1, rows: 3, columns: 3 }]);
        assert!(table.rows.iter().all(|row| row.len() == 4), "the grid is full");
    }

    #[test]
    fn a_column_takes_the_alignment_of_its_neighbour() {
        let mut table = table();
        table.columns[2].align = crate::table::Align::Right;
        assert!(table.insert_column(3));
        assert_eq!(table.columns[3].align, crate::table::Align::Right);
        assert_eq!(row(&table, 0), "00 01 02 ");
    }

    #[test]
    fn removing_lines_shrinks_merges_until_they_are_gone() {
        let mut table = table();
        assert!(table.remove_row(1));
        assert_eq!(table.merges, [Merge { row: 1, column: 1, rows: 1, columns: 2 }]);
        assert!(table.remove_column(2));
        assert_eq!(table.merges, [], "one cell is not a merge");
        assert_eq!((row(&table, 0).as_str(), row(&table, 1).as_str()), ("00 01", "20 21"));
        assert!(table.remove_row(0) && !table.remove_row(5) && !table.remove_column(2));
        assert_eq!(table.header_rows, 0);
    }

    #[test]
    fn a_new_merge_undoes_those_it_overlaps() {
        let mut table = table();
        assert!(table.merge(Merge { row: 0, column: 0, rows: 2, columns: 2 }));
        assert_eq!(table.merges, [Merge { row: 0, column: 0, rows: 2, columns: 2 }]);
        assert!(!table.merge(Merge { row: 2, column: 2, rows: 2, columns: 1 }), "outside the table");
        assert!(!table.merge(Merge { row: 2, column: 2, rows: 1, columns: 1 }), "a single cell");
        assert!(table.unmerge(1, 1) && !table.unmerge(1, 1));
    }
}
