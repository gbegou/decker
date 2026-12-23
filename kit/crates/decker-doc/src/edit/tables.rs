//! Commands on tables: rows, columns, merged cells.
//!
//! Each command copies the table, changes the copy with the functions of
//! `table_edit.rs`, and puts it in the document with one operation; undoing puts the old
//! table back.

use crate::block::{BlockId, BlockKind};
use crate::operation::Operation;
use crate::table::{Column, Merge, Table};

use super::{Change, EditError, Editor};

impl Editor<'_> {
    /// Changes a table with `change`, which says whether it could.
    ///
    /// `impl FnOnce(&mut Table) -> bool` is "any function or closure that takes a table to
    /// change and gives a boolean, and is called once".
    fn edit_table(
        &mut self,
        block: BlockId,
        name: &str,
        change: impl FnOnce(&mut Table) -> bool,
    ) -> Result<Change, EditError> {
        let (_, found) = self.find(block)?;
        let BlockKind::Table(table) = &found.kind else { return Err(EditError::NotATable(block)) };
        let mut table = table.clone();
        if !change(&mut table) {
            return Err(EditError::OutOfTable(block));
        }
        self.commit(name, vec![Operation::SetKind { block, kind: BlockKind::Table(table) }], None)
    }

    /// Adds an empty row before row `at` (after the last when `at` is the number of
    /// rows).
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when `at` is past the end.
    pub fn insert_row(&mut self, block: BlockId, at: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Insert row", |table| table.insert_row(at))
    }

    /// Adds an empty column before column `at`.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when `at` is past the end.
    pub fn insert_column(&mut self, block: BlockId, at: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Insert column", |table| table.insert_column(at))
    }

    /// Removes a row.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when there is no such row.
    pub fn remove_row(&mut self, block: BlockId, row: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Delete row", |table| table.remove_row(row))
    }

    /// Removes a column.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when there is no such
    /// column.
    pub fn remove_column(&mut self, block: BlockId, column: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Delete column", |table| table.remove_column(column))
    }

    /// Merges cells into one.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when the cells are not all
    /// in the table or are a single cell.
    pub fn merge_cells(&mut self, block: BlockId, merge: Merge) -> Result<Change, EditError> {
        self.edit_table(block, "Merge cells", |table| table.merge(merge))
    }

    /// Undoes the merge that covers a cell.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when the cell is not
    /// merged.
    pub fn unmerge_cells(&mut self, block: BlockId, row: usize, column: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Split cells", |table| table.unmerge(row, column))
    }

    /// Sets the alignment and the width of a column.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when there is no such
    /// column.
    pub fn set_column(&mut self, block: BlockId, column: usize, to: Column) -> Result<Change, EditError> {
        self.edit_table(block, "Format column", |table| match table.columns.get_mut(column) {
            Some(found) => {
                *found = to;
                true
            }
            None => false,
        })
    }

    /// Sets how many rows at the top are header rows.
    ///
    /// # Errors
    ///
    /// [`EditError::NotATable`], or [`EditError::OutOfTable`] when the table has fewer
    /// rows.
    pub fn set_header_rows(&mut self, block: BlockId, rows: usize) -> Result<Change, EditError> {
        self.edit_table(block, "Change header rows", |table| {
            let fits = rows <= table.rows.len();
            if fits {
                table.header_rows = rows;
            }
            fits
        })
    }
}
