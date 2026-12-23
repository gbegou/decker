//! Tables under any series of changes: the grid stays full, the merged cells stay on the cells
//! they were on, and no word goes that was not in the row or column taken out.
//!
//! A plain model says what is right: one number for each cell, the same for the cells of one
//! merge. It is slower and longer than the code under test, and shares nothing with it.

use decker_doc::{Merge, Table};
use decker_text::Text;
use proptest::prelude::*;

/// A change to a table; the numbers are taken modulo what the table has.
#[derive(Debug, Clone, Copy)]
enum Change {
    InsertRow(usize),
    InsertColumn(usize),
    RemoveRow(usize),
    RemoveColumn(usize),
    Merge(usize, usize, usize, usize),
    Unmerge(usize, usize),
}

/// Any change.
fn change() -> impl Strategy<Value = Change> {
    prop_oneof![
        (0..9usize).prop_map(Change::InsertRow),
        (0..9usize).prop_map(Change::InsertColumn),
        (0..9usize).prop_map(Change::RemoveRow),
        (0..9usize).prop_map(Change::RemoveColumn),
        (0..9usize, 0..9usize, 1..4usize, 1..4usize).prop_map(|(a, b, c, d)| Change::Merge(a, b, c, d)),
        (0..9usize, 0..9usize).prop_map(|(a, b)| Change::Unmerge(a, b)),
    ]
}

/// The model: for each cell, its words and the group it is in (alone in it when not merged).
#[derive(Debug, Clone, PartialEq)]
struct Model {
    cells: Vec<Vec<(String, usize)>>,
    next: usize,
}

impl Model {
    /// A number no group has.
    fn fresh(&mut self) -> usize {
        self.next += 1;
        self.next
    }

    /// A line added before `at` in a grid read row by row: a new cell joins the group that is
    /// on both sides of it.
    fn insert(&mut self, at: usize) {
        let width = self.cells[0].len();
        let row = (0..width)
            .map(|column| {
                let above = at.checked_sub(1).map(|row| self.cells[row][column].1);
                let below = self.cells.get(at).map(|row| row[column].1);
                match (above, below) {
                    (Some(one), Some(other)) if one == other => (String::new(), one),
                    _ => (String::new(), self.fresh()),
                }
            })
            .collect();
        self.cells.insert(at, row);
    }

    /// The grid with its rows as columns.
    fn turned(mut self) -> Model {
        let width = self.cells[0].len();
        self.cells = (0..width).map(|column| self.cells.iter().map(|row| row[column].clone()).collect()).collect();
        self
    }

    /// Takes every cell of the groups with a cell in the square out of them.
    fn part(&mut self, row: usize, column: usize, rows: usize, columns: usize) {
        let met: Vec<usize> = self.cells[row..row + rows]
            .iter()
            .flat_map(|row| row[column..column + columns].iter().map(|cell| cell.1))
            .collect();
        for at in 0..self.cells.len() {
            for across in 0..self.cells[at].len() {
                if met.contains(&self.cells[at][across].1) {
                    self.cells[at][across].1 = self.fresh();
                }
            }
        }
    }
}

/// Makes the change on both, and says nothing when it does not apply.
fn make(change: Change, table: &mut Table, model: &mut Model) {
    let (rows, columns) = (table.rows.len(), table.columns.len());
    match change {
        Change::InsertRow(at) => {
            assert!(table.insert_row(at % (rows + 1)));
            model.insert(at % (rows + 1));
        }
        Change::InsertColumn(at) => {
            assert!(table.insert_column(at % (columns + 1)));
            *model = model.clone().turned();
            model.insert(at % (columns + 1));
            *model = model.clone().turned();
        }
        Change::RemoveRow(at) if rows > 1 => {
            assert!(table.remove_row(at % rows));
            model.cells.remove(at % rows);
        }
        Change::RemoveColumn(at) if columns > 1 => {
            assert!(table.remove_column(at % columns));
            model.cells.iter_mut().for_each(|row| drop(row.remove(at % columns)));
        }
        Change::Merge(row, column, down, across) => {
            let (row, column) = (row % rows, column % columns);
            let fits = row + down <= rows && column + across <= columns && down * across > 1;
            assert_eq!(table.merge(Merge { row, column, rows: down, columns: across }), fits);
            if fits {
                model.part(row, column, down, across);
                let group = model.fresh();
                let square = model.cells[row..row + down].iter_mut().flat_map(|row| &mut row[column..column + across]);
                square.for_each(|cell| cell.1 = group);
            }
        }
        Change::Unmerge(row, column) => {
            let (row, column) = (row % rows, column % columns);
            table.unmerge(row, column);
            model.part(row, column, 1, 1);
        }
        Change::RemoveRow(_) | Change::RemoveColumn(_) => {}
    }
}

/// The place of the first cell of the group of each cell, with its words: what can be compared.
fn seen(model: &Model) -> Vec<Vec<(String, (usize, usize))>> {
    let first = |group: usize| {
        let mut places = model.cells.iter().enumerate().flat_map(|(at, row)| {
            row.iter().enumerate().filter(move |(_, cell)| cell.1 == group).map(move |(across, _)| (at, across))
        });
        places.next().expect("the cell itself")
    };
    model.cells.iter().map(|row| row.iter().map(|cell| (cell.0.clone(), first(cell.1))).collect()).collect()
}

/// The same, read from the table.
fn shown(table: &Table) -> Vec<Vec<(String, (usize, usize))>> {
    let first = |row: usize, column: usize| {
        let over = |one: &&Merge| {
            (one.row..one.row + one.rows).contains(&row) && (one.column..one.column + one.columns).contains(&column)
        };
        let mut covering = table.merges.iter().filter(over);
        let place = covering.next().map_or((row, column), |one| (one.row, one.column));
        assert!(covering.next().is_none(), "two merges on one cell: {:?}", table.merges);
        place
    };
    let cells = |(at, row): (usize, &Vec<Text>)| {
        assert_eq!(row.len(), table.columns.len(), "the grid is full");
        row.iter().enumerate().map(|(across, text)| (text.to_plain(), first(at, across))).collect()
    };
    table.rows.iter().enumerate().map(cells).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn whatever_is_done_to_a_table_each_word_stays_in_its_cell_and_each_merge_on_its_cells(
        changes in proptest::collection::vec(change(), 1..12)
    ) {
        let mut table = Table::new(4, 4);
        let mut model = Model { cells: Vec::new(), next: 0 };
        for (at, row) in table.rows.iter_mut().enumerate() {
            let mut line = Vec::new();
            for (across, cell) in row.iter_mut().enumerate() {
                *cell = Text::plain(&format!("{at}{across}"));
                line.push((format!("{at}{across}"), model.fresh()));
            }
            model.cells.push(line);
        }
        for change in changes {
            make(change, &mut table, &mut model);
            prop_assert_eq!(shown(&table), seen(&model), "after {:?}", change);
        }
        prop_assert!(table.header_rows <= table.rows.len());
    }
}
