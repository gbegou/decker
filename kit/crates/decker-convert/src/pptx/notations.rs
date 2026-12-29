//! The list of the notations that the slides use, as PowerPoint can have it: a table of three columns,
//! symbol, what it stands for, units. It is the list as it is now: PowerPoint does not follow the
//! formulas.

use decker_doc::{Align, Column, Merge, Table};
use decker_science::notations::{flat_name, units_formula, NotationSet, TextPiece, Translated};
use decker_slides::{shown_notations, ElementKind, Output, Presentation, Rect, SymbolList, TableBox};
use decker_text::{CharStyle, Inline, InlineKind, Math, Text};

use crate::docx::listings::pieces_in;

/// The size of the list when it says none, and the smallest it is made to fit.
const SIZES: [f64; 2] = [18.0, 8.0];

/// The height of a line, in its size, and the space over and under the text of a cell, in points.
const LINE: f64 = 1.2;
/// See [`LINE`].
const AROUND: f64 = 7.2;

/// The shares of the width that the symbols and the units take.
const SIDES: [f64; 2] = [0.18, 0.18];

/// A formula, as a text.
fn formula(source: String) -> Text {
    Text::from_inlines(vec![Inline::new(InlineKind::Math(Math { source }))])
}

/// What builds the rows.
struct Rows<'a> {
    /// The notations.
    set: &'a NotationSet,
    /// The language of the list.
    language: &'a str,
}

impl Rows<'_> {
    /// A text of the notations in the language of the list, as the file writes it.
    fn written(&self, text: &Translated) -> String {
        let found = text.resolve(self.language, self.set.default_language());
        found.map(|rendered| rendered.typst.trim().to_string()).unwrap_or_default()
    }

    /// The same as a text of a slide: its formulas as formulas, and the entries it names as they print.
    fn text(&self, text: &Translated) -> Text {
        let mut out = Text::new();
        for piece in pieces_in(self.set, self.language, &self.written(text)) {
            out.append(match piece {
                TextPiece::Words(words) => Text::plain(&words),
                TextPiece::Formula(source) => formula(source),
            });
        }
        out
    }
}

/// The list as a table for a box of a size; `None` when the slides use no notation.
pub(super) fn table(
    presentation: &Presentation,
    set: Option<&NotationSet>,
    symbols: &SymbolList,
    rect: Rect,
) -> Option<ElementKind> {
    let set = set?;
    let known = |name: &str| set.notations.iter().any(|notation| notation.name == name);
    let used = shown_notations(presentation, Some(Output::Talk), &known);
    let from = Rows { set, language: set.language_at(None, &presentation.meta.language) };
    let (mut rows, mut merges) = (Vec::new(), Vec::new());
    for section in set.list(true) {
        let shown: Vec<_> = section.notations.iter().filter(|notation| used.contains(&notation.name)).collect();
        let title = section.title.as_ref().map(|title| from.written(title)).unwrap_or_default();
        if shown.is_empty() {
            continue;
        }
        if !title.is_empty() {
            merges.push(Merge { row: rows.len(), column: 0, rows: 1, columns: 3 });
            let bold = CharStyle { bold: true, ..CharStyle::default() };
            rows.push(vec![Text::styled(&title, bold), Text::new(), Text::new()]);
        }
        for notation in shown {
            let mut call = flat_name(&notation.name);
            if notation.arguments > 0 {
                call = format!("{call}({})", vec!["dot.c"; usize::from(notation.arguments)].join(", "));
            }
            let units = units_formula(&from.written(&notation.units));
            let units = units.map_or_else(|| from.text(&notation.units), formula);
            rows.push(vec![formula(call), from.text(&notation.description), units]);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let [usual, smallest] = SIZES;
    let fitting = (rect.height / rows.len() as f64 - AROUND) / LINE;
    let size = symbols.size.unwrap_or(usual).min(fitting.max(smallest));
    // As high as its rows need: PowerPoint would spread fewer over the whole box.
    let needed = rows.len() as f64 * (size * LINE + AROUND);
    let left = (rect.height - needed).max(0.0);
    let [symbol, unit] = SIDES;
    let column = |align, width| Column { align, width };
    let columns = vec![column(Align::Left, Some(symbol)), column(Align::Left, None), column(Align::Right, Some(unit))];
    let mut heights = vec![(rect.height - left) / rect.height.max(1.0) / rows.len() as f64; rows.len()];
    if left > 1.0 {
        // The rest of the box is a row with nothing in it, without a line around it.
        merges.push(Merge { row: rows.len(), column: 0, rows: 1, columns: 3 });
        rows.push(vec![Text::new(); 3]);
        heights.push(left / rect.height.max(1.0));
    }
    let table = Table { columns, rows, merges, ..Table::default() };
    Some(ElementKind::Table(TableBox { table, size: Some(size), heights, ..TableBox::default() }))
}
