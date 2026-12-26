//! Commands on tables: rows, columns, merged cells, colors of cells.
//!
//! The table is the one selected, or the one the caret is in. Each command copies it,
//! changes the copy with the functions of a document's table (`decker_doc::Table`), and
//! puts it back with one operation; undoing puts the old table back. What a slide adds
//! around the table follows: the colors of cells move with their cells, and a row added
//! or removed makes the table taller or shorter, so that rows keep their height.

use decker_doc::{Column, Merge};
use decker_text::Paint;

use super::{transaction, Change, EditError, Editor, Position, Selection};
use crate::element::{ElementAttrs, ElementId, ElementKind};
use crate::kinds::{CellFill, TableBox};
use crate::operation::Operation;
use crate::Part;

/// Which way the lines of a table change, for the colors of the cells to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// A row added before this rank.
    RowAdded(usize),
    /// This row removed.
    RowRemoved(usize),
    /// A column added before this rank.
    ColumnAdded(usize),
    /// This column removed.
    ColumnRemoved(usize),
}

/// The colors of cells after a row or a column is added or removed: those of a removed
/// line go, those after it move along.
fn shift(fills: &[CellFill], line: Line) -> Vec<CellFill> {
    let mut shifted = Vec::new();
    for fill in fills {
        let mut fill = *fill;
        match line {
            Line::RowAdded(at) if fill.row >= at => fill.row += 1,
            Line::RowRemoved(at) if fill.row == at => continue,
            Line::RowRemoved(at) if fill.row > at => fill.row -= 1,
            Line::ColumnAdded(at) if fill.column >= at => fill.column += 1,
            Line::ColumnRemoved(at) if fill.column == at => continue,
            Line::ColumnRemoved(at) if fill.column > at => fill.column -= 1,
            _ => {}
        }
        shifted.push(fill);
    }
    shifted
}

/// Where a caret goes once its table has changed: the same cell and offset when they are
/// still there, else the nearest. A cell covered by a merged one gives its place to it.
fn caret_in(table: &TableBox, caret: Position) -> Position {
    let Part::Cell { row, column } = caret.part else { return caret };
    let row = row.min(table.table.rows.len().saturating_sub(1));
    let column = column.min(table.table.columns.len().saturating_sub(1));
    let (row, column) = table.table.merge_at(row, column).map_or((row, column), |merge| (merge.row, merge.column));
    let length = table.table.cell(row, column).map_or(0, decker_text::Text::len);
    Position { part: Part::Cell { row, column }, offset: caret.offset.min(length), ..caret }
}

impl Editor<'_> {
    /// The table a selection is about, and its id.
    fn table_of(&self, selection: &Selection) -> Result<(ElementId, &TableBox), EditError> {
        let [id] = selection.element_ids()[..] else { return Err(EditError::Unfit("Select a table first.")) };
        match &self.element(id)?.kind {
            ElementKind::Table(table) => Ok((id, table)),
            _ => Err(EditError::NotATable(id)),
        }
    }

    /// Changes the table selected with `change`, which says whether it could. A caret in a
    /// cell stays in the cell at the same place (so it goes into a row added above it), or
    /// in the nearest one left.
    ///
    /// `impl FnOnce(&mut TableBox) -> bool` is "any function or closure that takes a table
    /// to change and gives a boolean, and is called once".
    fn edit_table(
        &mut self,
        selection: &Selection,
        name: &str,
        change: impl FnOnce(&mut TableBox) -> bool,
    ) -> Result<Change, EditError> {
        let (id, table) = self.table_of(selection)?;
        let rows = table.table.rows.len();
        let mut table = table.clone();
        if !change(&mut table) {
            return Err(EditError::OutOfTable(id));
        }
        let mut operations = Vec::new();
        // Rows keep their height: the table grows or shrinks with their number.
        let new_rows = table.table.rows.len();
        if new_rows != rows && rows > 0 {
            let attrs = &self.element(id)?.attrs;
            let mut rect = attrs.rect;
            // The heights still have the shares of the table before.
            let total = table.settle_heights();
            rect.height *= if table.heights.is_empty() { new_rows as f64 / rows as f64 } else { total };
            operations.push(Operation::SetElementAttrs { element: id, attrs: ElementAttrs { rect, ..attrs.clone() } });
        }
        let after = match selection {
            Selection::Text { to, .. } => Selection::caret(caret_in(&table, to.clone())),
            _ => selection.clone(),
        };
        operations.push(Operation::SetKind { element: id, kind: ElementKind::Table(table) });
        self.commit(transaction(name, operations), after)
    }

    /// Adds an empty row before row `at` (after the last when `at` is the number of rows).
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], [`EditError::Unfit`] when no table is selected, or
    /// [`EditError::OutOfTable`] when `at` is past the end.
    pub fn insert_row(&mut self, selection: &Selection, at: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Insert row", |table| {
            table.fills = shift(&table.fills, Line::RowAdded(at));
            if let Some(like) = table.heights.get(at.min(table.heights.len().saturating_sub(1))).copied() {
                table.heights.insert(at.min(table.heights.len()), like);
            }
            table.table.insert_row(at)
        })
    }

    /// Adds an empty column before column `at`.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`].
    pub fn insert_column(&mut self, selection: &Selection, at: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Insert column", |table| {
            table.fills = shift(&table.fills, Line::ColumnAdded(at));
            table.table.insert_column(at)
        })
    }

    /// Removes a row. A table keeps at least one.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] for the last row left.
    pub fn remove_row(&mut self, selection: &Selection, row: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Delete row", |table| {
            table.fills = shift(&table.fills, Line::RowRemoved(row));
            if row < table.heights.len() {
                table.heights.remove(row);
            }
            table.table.rows.len() > 1 && table.table.remove_row(row)
        })
    }

    /// Removes a column. A table keeps at least one.
    ///
    /// # Errors
    ///
    /// As [`Editor::remove_row`].
    pub fn remove_column(&mut self, selection: &Selection, column: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Delete column", |table| {
            table.fills = shift(&table.fills, Line::ColumnRemoved(column));
            table.table.columns.len() > 1 && table.table.remove_column(column)
        })
    }

    /// Merges cells into one.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when the cells are not all
    /// in the table or are a single cell.
    pub fn merge_cells(&mut self, selection: &Selection, merge: Merge) -> Result<Change, EditError> {
        self.edit_table(selection, "Merge cells", |table| table.table.merge(merge))
    }

    /// Undoes the merge that covers a cell.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when the cell is not
    /// merged.
    pub fn unmerge_cells(&mut self, selection: &Selection, row: usize, column: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Split cells", |table| table.table.unmerge(row, column))
    }

    /// Sets the alignment and the width of a column.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when there is no such
    /// column.
    pub fn set_column(&mut self, selection: &Selection, column: usize, to: Column) -> Result<Change, EditError> {
        self.edit_table(selection, "Format column", |table| match table.table.columns.get_mut(column) {
            Some(found) => {
                *found = to;
                true
            }
            None => false,
        })
    }

    /// Gives a row a share of the height of the table, from 0 to 1; the others keep their proportions in what is
    /// left. `None` makes all the rows as high as one another again.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when there is no such row.
    pub fn set_row_height(
        &mut self,
        selection: &Selection,
        row: usize,
        share: Option<f64>,
    ) -> Result<Change, EditError> {
        self.edit_table(selection, "Change row height", |table| {
            let rows = table.table.rows.len();
            if row >= rows {
                return false;
            }
            let Some(share) = share.filter(|share| share.is_finite() && rows > 1) else {
                table.heights.clear();
                return true;
            };
            if table.heights.is_empty() {
                table.heights = vec![1.0 / rows as f64; rows];
            }
            let share = share.clamp(0.01, 0.99);
            let others = 1.0 - table.heights[row];
            for (rank, height) in table.heights.iter_mut().enumerate() {
                *height = if rank == row {
                    share
                } else if others > 0.0 {
                    *height * (1.0 - share) / others
                } else {
                    (1.0 - share) / (rows - 1) as f64
                };
            }
            table.settle_heights();
            true
        })
    }

    /// Sets how many rows at the top are header rows.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when the table has fewer
    /// rows.
    pub fn set_header_rows(&mut self, selection: &Selection, rows: usize) -> Result<Change, EditError> {
        self.edit_table(selection, "Change header rows", |table| {
            let fits = rows <= table.table.rows.len();
            if fits {
                table.table.header_rows = rows;
            }
            fits
        })
    }

    /// Gives a cell a color of its own, or takes it away with `None`.
    ///
    /// # Errors
    ///
    /// As [`Editor::insert_row`], and [`EditError::OutOfTable`] when there is no such
    /// cell.
    pub fn fill_cell(
        &mut self,
        selection: &Selection,
        row: usize,
        column: usize,
        color: Option<Paint>,
    ) -> Result<Change, EditError> {
        self.edit_table(selection, "Change cell color", |table| {
            if table.table.cell(row, column).is_none() {
                return false;
            }
            table.fills.retain(|fill| (fill.row, fill.column) != (row, column));
            if let Some(color) = color {
                table.fills.push(CellFill { row, column, color });
                // Kept in the order of the cells, so that the same colors compare equal.
                table.fills.sort_by_key(|fill| (fill.row, fill.column));
            }
            true
        })
    }
}
