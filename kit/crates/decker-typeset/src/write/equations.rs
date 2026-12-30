//! Displayed formulas, alone or in a row: one under the other, their `=` in one column.
//!
//! Each equation of a row is printed by a call of its own, so that a mistake in one costs only that
//! one. The template lines them up: each says how wide it is on both sides of its `=`, and all look
//! at the widest (`row-equation` in `decker.typ`).

use decker_doc::{panel_letter, row_length, Block, Equation};

use super::{math, Writer};
use crate::source::{Call, Content, Value};

/// The row an equation stands in, and its place there.
pub(super) struct Row {
    /// What the equations of the row have in common: the number of the first block.
    name: String,
    /// How many equations it has.
    length: usize,
    /// The rank of the equation written now.
    rank: usize,
    /// The rank of its letter, when it has one.
    letter: Option<usize>,
}

impl Writer<'_> {
    /// The row the first of these blocks starts; `None` for an equation alone and for any other block. An equation
    /// alone may have the letter of a row that a part counted apart cuts.
    pub(super) fn row_of(&self, blocks: &[Block]) -> Option<Row> {
        let first = blocks.first()?;
        let length = row_length(blocks);
        let name = first.id.0.to_string();
        (length > 1 || self.numbers.ranks.contains_key(&first.id)).then_some(Row {
            name,
            length,
            rank: 0,
            letter: None,
        })
    }

    /// Writes the equations of a row, the first of `blocks`, and gives how many there are.
    pub(super) fn write_row(&mut self, row: Row, blocks: &[Block], out: &mut Content) -> usize {
        let length = row.length;
        for (rank, block) in blocks[..length].iter().enumerate() {
            let letter = self.numbers.ranks.get(&block.id).copied();
            self.row = Some(Row { name: row.name.clone(), length, rank, letter });
            self.write_block(block, &[], out);
            out.paragraph_break();
        }
        self.row = None;
        length
    }

    /// A displayed formula; one Typst cannot read is shown as its source. `printed` is the formula as it is
    /// written for Typst.
    pub(super) fn equation(&mut self, block: &Block, equation: &Equation, printed: &str, out: &mut Content) {
        if !math::is_sound(&equation.source) {
            out.value(Call::new("decker.broken-math").arg(equation.source.as_str()));
            return;
        }
        let held = self.held_number(block);
        let row = self.row.take();
        if row.is_none() && equation.numbered && equation.alt.is_empty() && held.is_none() {
            out.math(printed, true);
            return;
        }
        let mut formula = Content::new();
        formula.math(printed, true);
        let mut call = Call::new("decker.equation");
        if let Some(row) = row {
            call = self.in_row(&row, block);
        }
        if !equation.numbered {
            call = call.named("numbered", false);
        }
        if let Some(number) = held {
            call = call.named("number", number);
        }
        if !equation.alt.is_empty() {
            call = call.named("alt", equation.alt.as_str());
        }
        out.value(call.arg(formula));
    }

    /// The call that prints an equation of a row, without its formula.
    fn in_row(&mut self, row: &Row, block: &Block) -> Call {
        let mut call = Call::new("decker.row-equation").arg(row.name.as_str());
        if row.rank > 0 {
            call = call.named("first", false);
        }
        if row.rank + 1 < row.length {
            call = call.named("last", false);
        }
        if let Some(rank) = row.letter {
            call = call.named("letter", panel_letter(rank)).named("again", rank > 0);
        }
        // The label goes on the formula itself, which is inside what the call prints.
        if let Some(label) = block.attrs.label.as_ref().filter(|label| self.takes_label(block, label)) {
            call = call.named("name", Value::Label(label.clone()));
        }
        call
    }
}

#[cfg(test)]
mod tests {
    use typst::layout::{Frame, FrameItem};

    use crate::{typeset, Engine, Files, Options};

    /// Equations of a row have their `=` in one column, and one number with a letter each when asked.
    #[test]
    fn equations_in_a_row_are_lined_up_on_their_equal_sign() {
        let source = "$$ a = b $$ {#eq:a .lettered}\n\n$$ x + y + z = c $$ {#eq:b .aligned}\n\n$$ e = f + g + h + i $$ {#eq:c}\n\n\
                  Sum @eq:a, @eq:b, then @eq:c.\n";
        let document = decker_doc::format::read(source, &std::collections::BTreeSet::new()).unwrap();
        let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        let mut places = Vec::new();
        letters(&done.compiled.document.pages[0].frame, 0.0, &mut places);
        let equals: Vec<f64> = places.iter().filter(|(_, text)| text == "=").map(|(x, _)| *x).collect();
        assert_eq!(equals.len(), 3, "{places:?}");
        assert!((equals[0] - equals[1]).abs() < 0.01, "{equals:?}");
        assert!((equals[0] - equals[2]).abs() > 5.0, "the third stands alone: {equals:?}");
        let all: String = places.iter().map(|(_, text)| text.as_str()).collect();
        let all = all.replace('\u{a0}', " ");
        for number in ["(1a)", "(1b)", "(2)", "Equation (1a)", "Equation (1b)"] {
            assert!(all.contains(number), "{number} in {all}");
        }
    }

    /// Each letter of a page with how far it is from the left.
    fn letters(frame: &Frame, left: f64, found: &mut Vec<(f64, String)>) {
        for (at, item) in frame.items() {
            let mut x = left + at.x.to_pt();
            match item {
                FrameItem::Group(group) => letters(&group.frame, x, found),
                FrameItem::Text(text) => {
                    for glyph in &text.glyphs {
                        found.push((x, text.text[glyph.range()].to_string()));
                        x += glyph.x_advance.at(text.size).to_pt();
                    }
                }
                _ => {}
            }
        }
    }
}
