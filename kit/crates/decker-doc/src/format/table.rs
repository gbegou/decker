//! Tables, written and read.
//!
//! A table is a "pipe table": one line a row, cells between `|`. The line of dashes under
//! the first row gives the alignment of each column. The caption follows after an empty
//! line, with what else the table has:
//!
//! ```text
//! | Run | Depth |
//! |-----|------:|
//! | 1   | 0.4   |
//!
//! : The runs. {#tab:runs widths="30% 70%"}
//! ```
//!
//! | Attribute | Meaning |
//! |---|---|
//! | `widths="30% -"` | the width of each column, `-` for one as wide as its content |
//! | `header=2` | how many rows are header rows, when not one |
//! | `spans="0,1,2,2"` | merged cells: row, column, rows and columns covered, from 0 |
//! | `revised-rows="3 4"` | rows that a tracked change adds or removes, from 0 |
//! | `revised-columns="1"` | columns, likewise |
//!
//! Markdown wants a first row above the dashes. A table with no header row is written
//! with an empty one, which is not a row of the table.

use decker_text::markdown::{self, Attrs};
use decker_text::Text;

use crate::block::{BlockAttrs, BlockKind};
use crate::table::{Align, Column, Merge, Table};

use super::blocks::{Draft, Reader};
use super::syntax::{caption_line, read_caption, read_common, read_percent, write_common, write_percent};

/// Writes a table.
pub(super) fn write(table: &Table, block: &BlockAttrs) -> Vec<String> {
    let mut rows: Vec<Vec<String>> = table.rows.iter().map(|row| row.iter().map(write_cell).collect()).collect();
    let first_is_empty = table.rows.first().is_some_and(|row| row.iter().all(Text::is_empty));
    // Whether the number of header rows has to be said: it is read as one when the first
    // row has something in it, and as none when an empty row was put above the dashes.
    let said = table.header_rows > 1 || (table.header_rows == 1 && first_is_empty);
    if table.header_rows == 0 {
        rows.insert(0, vec![String::new(); table.columns.len()]);
    }
    let dashes = table.columns.iter().map(|column| write_align(column.align).to_string()).collect();
    rows.insert(1.min(rows.len()), dashes);
    let mut lines: Vec<String> = rows.iter().map(|cells| format!("| {} |", cells.join(" | "))).collect();
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    if table.columns.iter().any(|column| column.width.is_some()) {
        let widths: Vec<String> =
            table.columns.iter().map(|column| column.width.map_or("-".into(), write_percent)).collect();
        attrs.pair("widths", &widths.join(" "));
    }
    if said {
        attrs.pair("header", &table.header_rows.to_string());
    }
    if !table.merges.is_empty() {
        let spans: Vec<String> =
            table.merges.iter().map(|m| format!("{},{},{},{}", m.row, m.column, m.rows, m.columns)).collect();
        attrs.pair("spans", &spans.join(" "));
    }
    for (name, revised) in [("revised-rows", &table.revised_rows), ("revised-columns", &table.revised_columns)] {
        if !revised.is_empty() {
            attrs.pair(name, &revised.iter().map(usize::to_string).collect::<Vec<_>>().join(" "));
        }
    }
    if let Some(caption) = caption_line(&table.caption, &attrs) {
        lines.extend([String::new(), caption]);
    }
    lines
}

/// Writes the text of a cell. A `|` is the end of a cell wherever it stands, in a formula
/// too, so each one takes a backslash, which [`split_row`] takes off again.
fn write_cell(text: &Text) -> String {
    markdown::write_on_one_line(text).replace('|', "\\|")
}

/// The dashes of a column, with a colon on the side its content is aligned to.
fn write_align(align: Align) -> &'static str {
    match align {
        Align::Left => "---",
        Align::Center => ":-:",
        Align::Right => "--:",
    }
}

/// Cuts a row into its cells, at each `|` that has no backslash before it, and takes off
/// each remaining `|` the backslash [`write_cell`] gave it.
fn split_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut previous = ' ';
    for c in line.chars() {
        // `cells` always has a last element: it starts with one.
        let Some(cell) = cells.last_mut() else { break };
        match (previous, c) {
            ('\\', '|') => {
                cell.pop();
                cell.push('|');
            }
            (_, '|') => cells.push(String::new()),
            _ => cell.push(c),
        }
        previous = c;
    }
    // Markdown written elsewhere may leave the last `|` out: only nothing after it is no cell.
    if cells.last().is_some_and(|cell| cell.trim().is_empty()) {
        cells.pop();
    }
    cells
}

/// Whether a line is the line of dashes of a table.
fn is_dashes(line: &str) -> bool {
    let line = line.trim();
    line.starts_with('|') && line.contains('-') && line.chars().all(|c| "|-: ".contains(c))
}

/// Whether a table starts at line `at`: a row, then the line of dashes.
pub(super) fn starts(lines: &[&str], at: usize) -> bool {
    lines[at].trim_start().starts_with('|') && lines.get(at + 1).is_some_and(|line| is_dashes(line))
}

/// Reads the table that starts at line `at`, and gives the line after it.
pub(super) fn read(reader: &Reader, lines: &[&str], at: usize, drafts: &mut Vec<Draft>) -> usize {
    let count = lines[at..].iter().take_while(|line| line.trim_start().starts_with('|')).count();
    let mut columns: Vec<Column> = split_row(lines[at + 1]).iter().map(|dashes| read_align(dashes)).collect();
    columns.truncate(Table::width(count, columns.len()));
    let sources = lines[at..at + count].iter().enumerate().filter(|(row, _)| *row != 1);
    let mut rows: Vec<Vec<Text>> = sources.map(|(_, line)| read_row(reader, line, columns.len())).collect();
    let mut block = BlockAttrs::default();
    let (caption, attrs, next) = read_caption(lines, at + count).unwrap_or(("", Attrs::default(), at + count));
    read_common(&attrs, &["header", "widths", "spans", "revised-rows", "revised-columns"], &mut block);
    // An empty first row stands for "no header", unless the number of header rows is said.
    let header = attrs.get("header").and_then(|said| said.parse().ok());
    let header_rows = header.unwrap_or_else(|| {
        let empty = rows.first().is_some_and(|row| row.iter().all(Text::is_empty));
        if empty {
            rows.remove(0);
        }
        usize::from(!empty)
    });
    let widths = attrs.get("widths").unwrap_or_default().split_whitespace().map(read_percent);
    columns.iter_mut().zip(widths).for_each(|(column, width)| column.width = width);
    let merges = attrs.get("spans").unwrap_or_default().split_whitespace().filter_map(read_merge).collect();
    let ranks = |name: &str| {
        attrs.get(name).unwrap_or_default().split_whitespace().filter_map(|rank| rank.parse().ok()).collect()
    };
    let (revised_rows, revised_columns) = (ranks("revised-rows"), ranks("revised-columns"));
    let caption = reader.text(caption);
    let table = Table { columns, rows, header_rows, merges, revised_rows, revised_columns, caption };
    drafts.push((block, BlockKind::Table(table.settled())));
    next
}

/// Reads a row: one text per column, whatever the number of cells written.
fn read_row(reader: &Reader, line: &str, columns: usize) -> Vec<Text> {
    let mut cells: Vec<Text> = split_row(line).iter().map(|cell| reader.text(cell)).collect();
    cells.resize(columns, Text::new());
    cells
}

/// Reads the alignment of a column from its dashes.
fn read_align(dashes: &str) -> Column {
    let dashes = dashes.trim();
    let align = match (dashes.starts_with(':'), dashes.ends_with(':')) {
        (true, true) => Align::Center,
        (false, true) => Align::Right,
        _ => Align::Left,
    };
    Column { align, width: None }
}

/// Reads a merge, `row,column,rows,columns`.
fn read_merge(text: &str) -> Option<Merge> {
    let numbers: Vec<usize> = text.split(',').map(str::parse).collect::<Result<_, _>>().ok()?;
    match numbers.as_slice() {
        [row, column, rows, columns] => Some(Merge { row: *row, column: *column, rows: *rows, columns: *columns }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_cut_at_the_bars_without_a_backslash() {
        assert_eq!(split_row("| a | b |"), [" a ", " b "]);
        assert_eq!(split_row(r"| $\|x\|$ | a\\| b |"), [r" $|x|$ ", r" a\| b "]);
        assert_eq!(split_row("|  |"), ["  "]);
    }
}
