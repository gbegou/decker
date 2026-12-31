//! Tables: their cells, and which are long enough to go on from one page to the next.
//!
//! A table is kept whole when a page can hold it. Its height has to be guessed from its letters
//! before it is typeset, since Typst is told of the choice in the source.

use std::collections::BTreeSet;

use decker_doc::{Align, Block, BlockId, BlockKind, Column, Document, Part, Table};
use decker_layout::ResolvedLayout;

use decker_text::language::has_decimal_comma;
use decker_text::InlineKind;

use super::Writer;
use crate::geometry::is_empty_column;
use crate::source::{Call, Content, Value};

/// How far the text of a cell is from its left and right edges, in the size of the text, as `template/decker.typ`
/// sets it.
pub(crate) const INSET_ACROSS: f64 = 0.7;
/// How far the text of a cell is from its top and bottom edges, in the size of the text.
pub(crate) const INSET_ALONG: f64 = 0.45;

/// How wide a column is while nothing is written in it, in the size of the text.
const EMPTY_COLUMN: f64 = 6.0;

/// How wide a column with nothing in it is, in points: a table just made has cells to write in. All of them
/// fit in the page.
pub(crate) fn empty_column_width(table: &Table, layout: &ResolvedLayout) -> f64 {
    let even = layout.page.column_width / table.columns.len().max(1) as f64;
    (EMPTY_COLUMN * layout.text.size).min(even)
}

impl Writer<'_> {
    /// The call that prints a table: its cells in reading order, each with how far it
    /// spreads, and what is said of its columns.
    pub(super) fn table(&mut self, block: &Block, table: &Table) -> Call {
        let mut cells = Vec::new();
        for (row, texts) in table.rows.iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                // A cell under a merged one is not printed.
                if table.is_covered(row, column) {
                    continue;
                }
                let (rows, columns) = table.merge_at(row, column).map_or((1, 1), |merge| (merge.rows, merge.columns));
                let number = self.text_number(block.id, Part::Cell { row, column });
                cells.push(Value::dict([
                    ("row", row.into()),
                    ("colspan", columns.into()),
                    ("rowspan", rows.into()),
                    ("body", Value::Content(self.text_or_anchor(text, number))),
                ]));
            }
        }
        let aligns = table.columns.iter().map(|column| {
            Value::name(match column.align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            })
        });
        // Widths are given for all columns or for none: a column without one takes what
        // its content needs, and one with nothing in it has room to write.
        let chosen = table.columns.iter().any(|column| column.width.is_some());
        let empty = |column: usize| is_empty_column(table, column);
        let widths: Vec<Value> = if chosen || (0..table.columns.len()).any(empty) {
            let width = |(rank, column): (usize, &Column)| match column.width {
                Some(share) => Value::Percent(share * 100.0),
                None if empty(rank) => Value::Pt(empty_column_width(table, &self.layout)),
                None => Value::Auto,
            };
            table.columns.iter().enumerate().map(width).collect()
        } else {
            Vec::new()
        };
        // Widths someone chose are kept. The others are worked out when the table may be too wide.
        let words = if !chosen && may_be_wide(table, block.attrs.wide, &self.layout) {
            (0..table.columns.len()).map(|column| Value::Array(self.longest_words((block.id, table), column))).collect()
        } else {
            Vec::new()
        };
        let number = self.text_number(block.id, Part::Caption);
        let caption = self.text(&table.caption, number);
        let call = super::blocks::floating(Call::new("decker.table-block"), self.place_of(block))
            .arg(cells)
            .named("columns", table.columns.len().max(1))
            .named("aligns", Value::Array(aligns.collect()))
            .named("widths", widths)
            .named("header", table.header_rows)
            .named("captioned", !caption.is_empty() || block.attrs.label.is_some())
            .named("caption", if caption.is_empty() { Value::None } else { Value::Content(caption) })
            .named("wide", block.attrs.wide)
            .named("one-column", block.attrs.wide && self.layout.page.columns < 2)
            .named("grid-lines", self.layout.table_grid)
            .named("long", is_long(table, block.attrs.wide, &self.layout));
        if words.is_empty() {
            call
        } else {
            call.named("words", words)
        }
    }

    /// The longest words of a column, and its formulas: what the column must be wide enough for.
    fn longest_words(&self, (block, table): (BlockId, &Table), column: usize) -> Vec<Value> {
        let cells = (0..table.rows.len()).filter(|row| {
            !table.is_covered(*row, column) && table.merge_at(*row, column).is_none_or(|merge| merge.columns == 1)
        });
        let (mut words, mut found) = (BTreeSet::new(), Vec::new());
        for (row, text) in cells.filter_map(|row| Some((row, table.rows[row].get(column)?))) {
            // A title is never cut inside a word.
            let is_title = row < table.header_rows;
            let least = |word: &str| if is_title { word.to_string() } else { cut_once(word) };
            let plain: Vec<char> = text.to_plain().chars().collect();
            words.extend(super::units::units(text).into_iter().map(|unit| plain[unit].iter().collect::<String>()));
            for inline in text.inlines() {
                match &inline.kind {
                    InlineKind::Run(run) => words.extend(run.text.split([' ', '\n']).map(least)),
                    InlineKind::Math(formula) if super::math::is_sound(&formula.source) => {
                        let comma = has_decimal_comma(&self.language);
                        let printed = super::math::printed(&formula.source, comma, &self.options.values_in(block));
                        if self.options.refusal(&formula.source, &printed).is_none() {
                            let mut content = Content::new();
                            content.math(&printed, false);
                            found.push(Value::Content(content));
                        }
                    }
                    _ => {}
                }
            }
        }
        // Three are enough: which is the widest depends on its letters, but not by much.
        let mut words: Vec<String> = words.into_iter().collect();
        words.sort_by_key(|word| std::cmp::Reverse(word.chars().count()));
        found.extend(words.iter().take(3).map(|word| Value::string(word)));
        found
    }
}

/// The longest word that is not cut at the end of a line in a table that has no room (`whole-words` in
/// the template knows it too).
const UNCUT: usize = 12;

/// What must stand on one line of a word: all of it, or, for a long one with letters only, which can be
/// cut, its first half.
fn cut_once(word: &str) -> String {
    let letters = word.chars().count();
    if letters > UNCUT && word.chars().all(char::is_alphabetic) {
        word.chars().take(letters.div_ceil(2)).chain(['-']).collect()
    } else {
        word.to_string()
    }
}

/// Whether a table may be wider than the text, by its letters, taken for wider than most are: Typst
/// measures only those.
fn may_be_wide(table: &Table, wide: bool, layout: &ResolvedLayout) -> bool {
    let page = &layout.page;
    let room = if wide && page.columns > 1 { page.text_width } else { page.column_width };
    let letters = |column: usize| {
        let lines = table.rows.iter().filter_map(|row| row.get(column)).map(|text| text.to_plain().chars().count());
        lines.max().unwrap_or(0) as f64
    };
    let width = (0..table.columns.len()).map(|column| (0.7 * letters(column) + 1.4) * layout.text.size).sum::<f64>();
    width > room
}

/// The part of the page above which a table or a listing goes on the next page. A shorter one is
/// moved there whole: one row alone at the top of a page is hard to read.
const LONG: f64 = 0.5;

/// Whether so many points are much of the height a page has for its text.
pub(super) fn is_much(height: f64, layout: &ResolvedLayout) -> bool {
    let page = &layout.page;
    height > LONG * (page.height - page.top - page.bottom)
}

/// Whether a figure or a table spans the columns of a page: there is one, and there are columns.
pub(super) fn has_spanning(document: &Document, layout: &ResolvedLayout) -> bool {
    let floats = |block: &Block| matches!(block.kind, BlockKind::Figure(_) | BlockKind::Table(_));
    layout.page.columns > 1 && document.blocks().iter().any(|block| block.attrs.wide && floats(block))
}

/// Whether a table is to go on the next page, `wide` being whether it spans the columns. Its
/// height is guessed from its letters, on the high side: a table kept whole that is higher than a
/// page would be printed over its foot.
///
/// A table that spans two columns or more is long only when no page can hold it: cut, it would have
/// to stand in one of them.
pub fn is_long(table: &Table, wide: bool, layout: &ResolvedLayout) -> bool {
    let (size, page) = (layout.text.size, &layout.page);
    let spans = wide && page.columns > 1;
    let width = if spans { page.text_width } else { page.column_width };
    let even = 1.0 / table.columns.len().max(1) as f64;
    let lines_of = |column: usize, text: &str| {
        let share = table.columns.get(column).and_then(|column| column.width).unwrap_or(even);
        let room = (width * share - 1.4 * size).max(size);
        let letters = |line: &str| line.chars().count() as f64 * 0.55 * size;
        text.split('\n').map(|line| (letters(line) / room).ceil().max(1.0)).sum::<f64>()
    };
    let rows = table.rows.iter().map(|texts| {
        let lines = texts.iter().enumerate().map(|(column, text)| lines_of(column, &text.to_plain()));
        lines.fold(1.0, f64::max) * (1.0 + layout.text.leading) * size + 0.9 * size
    });
    let height = rows.sum();
    if spans {
        height > page.height - page.top - page.bottom
    } else {
        is_much(height, layout)
    }
}
