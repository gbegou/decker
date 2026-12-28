//! Two copies of a table made one: rows and columns first, then each cell as a text.
//!
//! A row they added is one whose cells are all inserted by them, and one they removed has them all struck. The table
//! lists both (`Table::revised_rows`): when nothing is left of one after a decision, the row goes (see
//! `edit/review.rs`). So does a column. A blank row they filled is not in the list, and stays.

use decker_text::Text;

use super::order::{merged as in_order, Ordered, Rules, Sequences, Slot};
use super::pairs::common;
use super::{fields, words, By, Tally};
use crate::diff::{align, words::likeness, Step};
use crate::table::{Merge, Table};

/// A row or a column of the merged table.
#[derive(Clone, Copy)]
struct Line {
    /// Where it is in each copy.
    slot: Slot,
    /// Whether they removed it.
    is_struck: bool,
    /// Whether it is theirs alone: they added it, or changed one that we removed.
    is_theirs: bool,
}

/// The merged table; `None` when no rule can tell what it is, since both changed which cells are merged. The second
/// value is whether they put its rows or its columns in another order.
pub(super) fn merged(
    by: &By,
    (base, ours, theirs): (&Table, &Table, &Table),
    tally: &mut Tally,
) -> Option<(Table, bool)> {
    let (own_columns, their_columns) = (columns(base, ours), columns(base, theirs));
    let (own_rows, their_rows) = (rows(base, ours, &own_columns), rows(base, theirs, &their_columns));
    let head = |table: &Table, column: usize| table.cell(0, column).map(Text::to_plain).unwrap_or_default();
    let named = |one: String, other: String| !one.is_empty() && one == other;
    let anything = |_: usize, _: Option<usize>| true;
    let across = in_order(
        &sequences(&own_columns, &their_columns, ours.columns.len(), theirs.columns.len()),
        &Rules { is_same: &|own, their| named(head(ours, own), head(theirs, their)), belongs: &anything },
    );
    let first = |table: &Table, row: usize| table.cell(row, 0).map(Text::to_plain).unwrap_or_default();
    let down = in_order(
        &sequences(&own_rows, &their_rows, ours.rows.len(), theirs.rows.len()),
        &Rules { is_same: &|own, their| named(first(ours, own), first(theirs, their)), belongs: &anything },
    );
    tally.choices += across.clashes.len() + down.clashes.len();
    let is_reordered = [&across, &down].iter().any(|ordered| ordered.slots.iter().any(|slot| slot.moved));

    let tables = (base, ours, theirs);
    let columns = lines(&across, tally, |table, line| {
        let table = pick(tables, table);
        (column_of(table, line), noted(table.rows.iter().map(|row| &row[line])))
    });
    let rows = lines(&down, tally, |table, line| {
        let row = &pick(tables, table).rows[line];
        (row.iter().map(Text::to_plain).collect(), noted(row.iter()))
    });
    let mut clash = false;
    let mut table = Table {
        rows: rows
            .iter()
            .map(|row| columns.iter().map(|column| cell(by, tables, *row, *column, tally)).collect())
            .collect(),
        columns: columns.iter().map(|column| look(tables, column.slot, &mut clash)).collect(),
        header_rows: header_rows(tables, &rows),
        merges: merges(tables, &rows, &columns)?,
        revised_rows: revised(&rows, (&ours.revised_rows, &theirs.revised_rows)),
        revised_columns: revised(&columns, (&ours.revised_columns, &theirs.revised_columns)),
        caption: words::merged(by, &base.caption, &ours.caption, &theirs.caption, tally),
    };
    tally.choices += usize::from(clash);
    table.header_rows = table.header_rows.min(table.rows.len());
    Some((table, is_reordered))
}

/// One of the three copies.
#[derive(Clone, Copy)]
enum Whose {
    /// The one both started from.
    Base,
    /// Our own.
    Ours,
    /// The one received.
    Theirs,
}

/// The table of a copy.
fn pick<'a>((base, ours, theirs): (&'a Table, &'a Table, &'a Table), whose: Whose) -> &'a Table {
    match whose {
        Whose::Base => base,
        Whose::Ours => ours,
        Whose::Theirs => theirs,
    }
}

/// The ranks of the rows, or of the columns, of the two copies.
fn sequences<'a>(
    in_ours: &'a [Option<usize>],
    in_theirs: &'a [Option<usize>],
    ours: usize,
    theirs: usize,
) -> Sequences<'a> {
    Sequences { in_ours, in_theirs, ours, theirs }
}

/// The texts of a column.
fn column_of(table: &Table, column: usize) -> Vec<String> {
    table.rows.iter().map(|row| row[column].to_plain()).collect()
}

/// The comments on some cells.
fn noted<'a>(cells: impl Iterator<Item = &'a Text>) -> Vec<u64> {
    cells.flat_map(Text::comment_ids).collect()
}

/// The lines of the merged table, with what became of each. One that we removed and they left alone is not there; one
/// that they changed or commented comes back, for a decision. `held` gives the texts of a line and its comments.
fn lines(ordered: &Ordered, tally: &mut Tally, held: impl Fn(Whose, usize) -> (Vec<String>, Vec<u64>)) -> Vec<Line> {
    let mut lines = Vec::new();
    for slot in &ordered.slots {
        let changed = |whose: Whose, at: usize| {
            let (texts, comments) = slot.base.map(|base| held(Whose::Base, base)).unwrap_or_default();
            let now = held(whose, at);
            // A text that is there and was not: a column the other added or removed changes nothing here.
            now.0.iter().any(|text| !text.is_empty() && !texts.contains(text))
                || now.1.iter().any(|id| !comments.contains(id))
        };
        let (is_struck, is_theirs, is_choice) = match (slot.base, slot.ours, slot.theirs) {
            (Some(_), Some(own), None) => (true, false, changed(Whose::Ours, own)),
            (Some(_), None, Some(their)) if changed(Whose::Theirs, their) => (false, true, true),
            (Some(_), None, _) => continue,
            (None, None, _) => (false, true, false),
            _ => (false, false, false),
        };
        tally.choices += usize::from(is_choice);
        lines.push(Line { slot: *slot, is_struck, is_theirs });
    }
    lines
}

/// A cell of the merged table.
fn cell(by: &By, (base, ours, theirs): (&Table, &Table, &Table), row: Line, column: Line, tally: &mut Tally) -> Text {
    let at = |table: &'_ Table, row: Option<usize>, column: Option<usize>| table.cell(row?, column?).cloned();
    let own = at(ours, row.slot.ours, column.slot.ours);
    let their = at(theirs, row.slot.theirs, column.slot.theirs);
    match (own, their) {
        (Some(own), _) if row.is_struck || column.is_struck => words::struck(by, &own),
        (Some(own), Some(their)) => {
            let before = at(base, row.slot.base, column.slot.base).unwrap_or_default();
            words::merged(by, &before, &own, &their, tally)
        }
        (Some(own), None) => own,
        (None, Some(their)) if row.is_theirs || column.is_theirs => words::inserted(by, &their),
        _ => Text::new(),
    }
}

/// The ranks of the lines that a tracked change adds or removes: this merge, or one before it in either copy.
fn revised(lines: &[Line], (ours, theirs): (&[usize], &[usize])) -> Vec<usize> {
    let has = |list: &[usize], at: Option<usize>| at.is_some_and(|at| list.contains(&at));
    let is_revised =
        |line: &Line| line.is_struck || line.is_theirs || has(ours, line.slot.ours) || has(theirs, line.slot.theirs);
    (0..lines.len()).filter(|rank| is_revised(&lines[*rank])).collect()
}

/// How a column looks: its alignment and its width, each as whoever changed it left it.
fn look((base, ours, theirs): (&Table, &Table, &Table), slot: Slot, clash: &mut bool) -> crate::table::Column {
    let own = slot.ours.map(|at| ours.columns[at]);
    let their = slot.theirs.map(|at| theirs.columns[at]);
    match (slot.base.map(|at| base.columns[at]), own, their) {
        (Some(base), Some(own), Some(their)) => crate::table::Column {
            align: fields::one(&base.align, &own.align, &their.align, clash),
            width: fields::one(&base.width, &own.width, &their.width, clash),
        },
        (_, own, their) => own.or(their).unwrap_or_default(),
    }
}

/// How many rows of the merged table are header rows.
fn header_rows((base, ours, theirs): (&Table, &Table, &Table), rows: &[Line]) -> usize {
    let is_theirs = theirs.header_rows != base.header_rows && ours.header_rows == base.header_rows;
    let is_header = |line: &&Line| match (line.slot.ours, line.slot.theirs) {
        (own, Some(their)) if is_theirs || own.is_none() => their < theirs.header_rows,
        (Some(own), _) => own < ours.header_rows,
        _ => false,
    };
    rows.iter().take_while(is_header).count()
}

/// The merged cells. Ours follow the rows and the columns they cover; theirs are taken when only they changed them and
/// the grid is the same in both.
fn merges((base, ours, theirs): (&Table, &Table, &Table), rows: &[Line], columns: &[Line]) -> Option<Vec<Merge>> {
    let placed = |table: &Table, whose: fn(&Slot) -> Option<usize>| -> Option<Vec<Merge>> {
        let across = |lines: &[Line], start: usize, count: usize| {
            let mut ranks =
                (start..start + count).map(|at| lines.iter().position(|line| whose(&line.slot) == Some(at)));
            let first = ranks.next()??;
            // The lines a merge covers must still stand side by side.
            ranks.enumerate().all(|(after, rank)| rank == Some(first + after + 1)).then_some(first)
        };
        let place = |merge: &Merge| {
            let (row, column) = (across(rows, merge.row, merge.rows)?, across(columns, merge.column, merge.columns)?);
            Some(Merge { row, column, ..*merge })
        };
        table.merges.iter().map(place).collect()
    };
    if theirs.merges == base.merges || theirs.merges == ours.merges {
        placed(ours, |slot| slot.ours)
    } else if ours.merges == base.merges {
        placed(theirs, |slot| slot.theirs)
    } else {
        None
    }
}

/// For each column of the base, the one of a copy that is the same: by its header, then by what its cells hold, then
/// by its place when as many are left on both sides.
fn columns(base: &Table, copy: &Table) -> Vec<Option<usize>> {
    let texts = |table: &Table| (0..table.columns.len()).map(|at| column_of(table, at)).collect::<Vec<_>>();
    let (old, new) = (texts(base), texts(copy));
    let score = |a: usize, b: usize| {
        let is_named = old[a].first().is_some_and(|head| !head.is_empty() && Some(head) == new[b].first());
        common(&old[a], &new[b]) + if is_named { 1.0 } else { 0.0 }
    };
    let mut found = best(old.len(), new.len(), 0.5, &score);
    let left: Vec<usize> = (0..old.len()).filter(|at| found[*at].is_none()).collect();
    let free: Vec<usize> = (0..new.len()).filter(|at| !found.contains(&Some(*at))).collect();
    if left.len() == free.len() {
        left.into_iter().zip(free).for_each(|(a, b)| found[a] = Some(b));
    }
    found
}

/// For each row of the base, the one of a copy that is the same.
fn rows(base: &Table, copy: &Table, columns: &[Option<usize>]) -> Vec<Option<usize>> {
    // The cells of the columns both have: a column added makes no row a new one.
    let old: Vec<Vec<String>> = base
        .rows
        .iter()
        .map(|row| columns.iter().zip(row).filter(|(to, _)| to.is_some()).map(|(_, cell)| cell.to_plain()).collect())
        .collect();
    let new: Vec<Vec<String>> =
        copy.rows.iter().map(|row| columns.iter().flatten().map(|to| row[*to].to_plain()).collect()).collect();
    let mut found = vec![None; old.len()];
    for step in align(&old, &new, |a, b| a == b) {
        if let Step::Same(a, b) = step {
            found[a] = Some(b);
        }
    }
    let score = |a: usize, b: usize| {
        if found[a].is_some() || found.contains(&Some(b)) {
            return 0.0;
        }
        let same = old[a].iter().zip(&new[b]).filter(|(a, b)| a == b).count();
        // Counts are small: the conversion to a fraction loses nothing that matters.
        #[allow(clippy::cast_precision_loss)]
        let share = same as f64 / old[a].len().max(1) as f64;
        let is_named = old[a].first().is_some_and(|name| !name.is_empty() && Some(name) == new[b].first());
        let whole = |cells: &[String]| Text::plain(&cells.join(" "));
        share.max(if is_named { 0.9 } else { 0.0 }).max(likeness(&whole(&old[a]), &whole(&new[b])))
    };
    let more = best(old.len(), new.len(), 0.5, &score);
    found.iter_mut().zip(more).for_each(|(one, more)| *one = one.or(more));
    by_place(&mut found, new.len());
    found
}

/// Pairs in order the rows left between two that are paired, when there are as many on both sides.
fn by_place(found: &mut [Option<usize>], count: usize) {
    let taken: Vec<usize> = found.iter().flatten().copied().collect();
    let mut start = (0, 0);
    for at in 0..=found.len() {
        let end = found.get(at).copied().unwrap_or(Some(count));
        let Some(to) = end else { continue };
        let left: Vec<usize> = (start.0..at).collect();
        let free: Vec<usize> = (start.1..to.max(start.1)).filter(|at| !taken.contains(at)).collect();
        if left.len() == free.len() {
            left.into_iter().zip(free).for_each(|(a, b)| found[a] = Some(b));
        }
        start = (at + 1, to + 1);
    }
}

/// Pairs what is most alike first, then what is nearest, down to a least score.
fn best(old: usize, new: usize, least: f64, score: &dyn Fn(usize, usize) -> f64) -> Vec<Option<usize>> {
    let all = (0..old).flat_map(|a| (0..new).map(move |b| (a, b)));
    let mut scores: Vec<(f64, usize, usize)> = all.map(|(a, b)| (score(a, b), a, b)).collect();
    scores.retain(|(score, ..)| *score >= least);
    let far = |(_, a, b): &(f64, usize, usize)| (a.abs_diff(*b), *a);
    scores.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| far(a).cmp(&far(b))));
    let mut found = vec![None; old];
    let mut taken = vec![false; new];
    for (_, a, b) in scores {
        if found[a].is_none() && !taken[b] {
            (found[a], taken[b]) = (Some(b), true);
        }
    }
    found
}
