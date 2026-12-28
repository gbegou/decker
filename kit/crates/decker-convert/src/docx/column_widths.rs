//! How wide the columns of a table are in a Word file.
//!
//! A column has the width somebody gave it. The others are as wide as their contents, as in the PDF: Word works
//! that out itself (`w:type="auto"`), but other programs trust the numbers of the file, so these are guessed
//! from the letters, a little on the wide side.

use decker_doc::Table;
use decker_text::{InlineKind, Text};

/// The room at the left and the right of the text of a cell, together, in points.
pub(super) const CELL_MARGINS: f64 = 10.0;

/// The narrowest column, in points: one with nothing in it can still be written in.
const NARROWEST: f64 = 36.0;

/// How much is added to a width guessed: a font may be wider than most.
const SAFETY: f64 = 1.08;

/// The widths of the columns of a table in a room of `room` points, for letters of `size` points.
pub(super) fn column_widths(table: &Table, room: f64, size: f64) -> Vec<f64> {
    let given: Vec<Option<f64>> = table.columns.iter().map(|column| column.width.map(|share| share * room)).collect();
    let taken: f64 = given.iter().flatten().sum();
    let free: Vec<f64> = natural(table, size)
        .into_iter()
        .zip(&given)
        .filter_map(|(width, given)| given.is_none().then_some(width))
        .collect();
    // The narrowest columns keep a room even when those given took it all.
    let left = (room - taken).max(NARROWEST * free.len() as f64);
    let mut fitted = fitted(&free, left).into_iter();
    given.into_iter().map(|given| given.or_else(|| fitted.next()).unwrap_or(NARROWEST)).collect()
}

/// How wide the columns would be without a limit: their longest line, and a share of what spreads over them.
fn natural(table: &Table, size: f64) -> Vec<f64> {
    let width = |text: &Text| longest_line(text) * size * SAFETY + CELL_MARGINS;
    let mut widths = vec![NARROWEST; table.columns.len()];
    for (row, texts) in table.rows.iter().enumerate() {
        for (column, text) in texts.iter().enumerate().take(widths.len()) {
            if !text.is_empty() && table.merge_at(row, column).is_none_or(|merge| merge.columns < 2) {
                widths[column] = widths[column].max(width(text));
            }
        }
    }
    for merge in table.merges.iter().filter(|merge| merge.columns > 1) {
        let Some(under) = widths.get_mut(merge.column..merge.column + merge.columns) else { continue };
        let missing = table.cell(merge.row, merge.column).map_or(0.0, width) - under.iter().sum::<f64>();
        let share = missing.max(0.0) / under.len() as f64;
        under.iter_mut().for_each(|column| *column += share);
    }
    widths
}

/// Widths that fit in a room: the narrow columns keep theirs, the wide ones share what is left, as Typst does.
fn fitted(natural: &[f64], room: f64) -> Vec<f64> {
    if natural.iter().sum::<f64>() <= room {
        return natural.to_vec();
    }
    let mut most = room / natural.len().max(1) as f64;
    // Each turn gives what the narrow ones leave to the others; as many turns as columns are enough.
    for _ in natural {
        let narrow = natural.iter().filter(|width| **width <= most);
        let (count, taken) = narrow.fold((0, 0.0), |(count, taken), width| (count + 1, taken + width));
        most = (room - taken) / (natural.len() - count).max(1) as f64;
    }
    natural.iter().map(|width| width.min(most)).collect()
}

/// The width of the longest line of a text, in the size of its letters.
fn longest_line(text: &Text) -> f64 {
    let (mut longest, mut line) = (0.0_f64, 0.0);
    for inline in text.inlines() {
        line += match &inline.kind {
            InlineKind::Run(run) => {
                let wider = if run.style.bold { 1.08 } else { 1.0 };
                let letter = |sign: char| if run.style.code { 0.6 } else { wider * width_of_letter(sign) };
                run.text.chars().map(letter).sum::<f64>()
            }
            // A sign for each letter of the source is more than most formulas print.
            InlineKind::Math(math) => 0.6 * math.source.chars().filter(|sign| !sign.is_whitespace()).count() as f64,
            InlineKind::Note(_) => 0.5,
            InlineKind::Citation(citation) => 2.0 * citation.items.len() as f64,
            InlineKind::Reference(_) => 5.0,
            InlineKind::Acronym(acronym) => 0.7 * acronym.key.chars().count() as f64,
            InlineKind::IndexMark(_) => 0.0,
            InlineKind::LineBreak => {
                longest = longest.max(line);
                line = 0.0;
                0.0
            }
        };
    }
    longest.max(line)
}

/// The width of a letter in most fonts of text, in their size.
fn width_of_letter(sign: char) -> f64 {
    match sign {
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | ' ' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '(' | ')' => 0.34,
        'm' | 'w' | 'M' | 'W' | '%' | '@' | '—' => 0.88,
        // Those of Chinese, Japanese and Korean, and the signs drawn as wide as them.
        '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{d7ff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' => 1.0,
        '\u{1f000}'.. => 1.2,
        _ if sign.is_uppercase() => 0.7,
        _ => 0.52,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of one row of texts.
    fn row(texts: &[&str]) -> Table {
        let mut table = Table::new(1, texts.len());
        table.rows[0] = texts.iter().map(|text| Text::plain(text)).collect();
        table
    }

    #[test]
    fn columns_are_as_wide_as_what_they_hold() {
        let widths = column_widths(&row(&["Order the second pump", "Ana", "5 January"]), 450.0, 11.0);
        assert!(widths[0] > widths[2] && widths[2] > widths[1], "{widths:?}");
        assert!(widths.iter().sum::<f64>() < 300.0, "{widths:?}");
    }

    #[test]
    fn a_long_text_takes_what_the_others_leave() {
        let widths = column_widths(&row(&[&"long words ".repeat(40), "Ana", "5 January"]), 450.0, 11.0);
        assert!((widths.iter().sum::<f64>() - 450.0).abs() < 0.1, "{widths:?}");
        assert!(widths[1] < 50.0 && widths[2] < 80.0, "{widths:?}");
    }

    #[test]
    fn a_width_that_was_set_is_kept() {
        let mut table = row(&["a", "b"]);
        table.columns[0].width = Some(0.6);
        let widths = column_widths(&table, 400.0, 10.0);
        assert!((widths[0] - 240.0).abs() < 0.1 && widths[1] < 60.0, "{widths:?}");
    }
}
