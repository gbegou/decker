//! Pasting cells over the cells of a table.
//!
//! A spreadsheet puts its cells on the clipboard as text with a tab between the cells
//! of a row and a line for each row, and as an HTML table. When the caret is in a cell
//! of a table, such cells are written over the cells of the table from the caret's
//! cell, and the table grows (rows below, columns to the right) where they do not fit.
//! It is all one step to undo, as any paste is.

use decker_doc::edit::{Command, EditError, Span};
use decker_doc::{BlockId, BlockKind, Part};
use decker_text::Text;

use crate::open::OpenDocument;

/// The cells of tab-separated text: a row for each line, a cell for each field. `None`
/// when the text has no tab, so that it is not a spreadsheet's.
///
/// A field in double quotes (a spreadsheet quotes a cell that holds a line break or a
/// tab) may hold both, and `""` in it is one quote.
pub(super) fn cells_of_text(text: &str) -> Option<Vec<Vec<Text>>> {
    if !text.contains('\t') {
        return None;
    }
    let mut rows: Vec<Vec<Text>> = Vec::new();
    let (mut row, mut field) = (Vec::new(), String::new());
    let mut quoted = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                characters.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            '\t' if !quoted => row.push(Text::plain(&std::mem::take(&mut field))),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(Text::plain(&std::mem::take(&mut field)));
                rows.push(std::mem::take(&mut row));
            }
            other => field.push(other),
        }
    }
    // The last line has no line break after it when the text was cut there.
    if !field.is_empty() || !row.is_empty() {
        row.push(Text::plain(&field));
        rows.push(row);
    }
    Some(rows)
}

impl OpenDocument {
    /// The table, the row and the column of the cell the caret is in.
    pub(super) fn cell_focus(&self) -> Option<(BlockId, usize, usize)> {
        let focus = self.selection.focus()?;
        match focus.part {
            Part::Cell { row, column } => Some((focus.block, row, column)),
            _ => None,
        }
    }

    /// Writes cells over the cells of the table the caret is in, from the caret's cell.
    /// The table is given the rows and columns it lacks first. A cell a merged cell
    /// covers is left alone. Gives whether anything was written.
    pub(super) fn paste_cells(&mut self, rows: Vec<Vec<Text>>) -> Result<bool, EditError> {
        let Some((block, row, column)) = self.cell_focus() else { return Ok(false) };
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        if width == 0 {
            return Ok(false);
        }
        let (have_rows, have_columns) = self.table_size(block);
        // Both are appended after the last, one command each.
        for at in have_rows..row + rows.len() {
            self.command(Command::InsertRow { block, at })?;
        }
        for at in have_columns..column + width {
            self.command(Command::InsertColumn { block, at })?;
        }
        for (down, cells) in rows.into_iter().enumerate() {
            for (across, text) in cells.into_iter().enumerate() {
                self.write_cell(block, row + down, column + across, text)?;
            }
        }
        Ok(true)
    }

    /// How many rows and columns the table of a block has.
    fn table_size(&self, block: BlockId) -> (usize, usize) {
        match self.document.block(block).map(|block| &block.kind) {
            Some(BlockKind::Table(table)) => (table.rows.len(), table.columns.len()),
            _ => (0, 0),
        }
    }

    /// Puts a text in a cell, in place of what it held.
    fn write_cell(&mut self, block: BlockId, row: usize, column: usize, text: Text) -> Result<(), EditError> {
        let covered = match self.document.block(block).map(|block| &block.kind) {
            Some(BlockKind::Table(table)) => table.is_covered(row, column),
            _ => true,
        };
        let part = Part::Cell { row, column };
        let held = self.document.text(block, &part).map_or(0, Text::len);
        if covered || (held == 0 && text.is_empty()) {
            return Ok(());
        }
        self.command(Command::Replace { span: Span { block, part, start: 0, end: held }, text })?;
        Ok(())
    }
}
