//! Walking through a document: where the caret goes next.
//!
//! The arrow keys move the caret by one place, by a word, to the ends of a text. Inside
//! a text that is arithmetic on an offset; at its end the caret must find the text that
//! follows in reading order: the next paragraph, the next cell of a table, a caption.
//! Some blocks have no text at all (an equation, a page break): the walk stops *on*
//! them instead, so that they can be selected and deleted from the keyboard.
//!
//! Moves that depend on how the text is laid out (up, down, the ends of a line) are not
//! here: they need the pages, and are in `decker-typeset`.

use decker_text::{Text, ATOM};

use crate::block::{BlockId, BlockKind, Part};
use crate::document::{Document, Position};

/// A place the walk can stop at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// A place in a text: a caret.
    At(Position),
    /// A block that has no text, as a whole.
    On(BlockId),
}

impl Stop {
    /// The block the stop is in.
    pub fn block(&self) -> BlockId {
        match self {
            Stop::At(position) => position.block,
            Stop::On(block) => *block,
        }
    }
}

/// One of the things a document is walked through, in reading order: a text, or a block
/// without text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// A text of a block.
    Text(BlockId, Part),
    /// A block without text.
    Block(BlockId),
}

/// What a character is, for moving by words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A letter, a digit, an underscore.
    Word,
    /// A space.
    Space,
    /// Punctuation, and anything that is not characters (a formula, a citation): each
    /// stands as a word of its own.
    Other,
}

/// The class of a character of a plain text.
fn class(character: char) -> Class {
    if character.is_whitespace() {
        Class::Space
    } else if character.is_alphanumeric() || character == '_' || character == '\'' || character == '’' {
        Class::Word
    } else {
        Class::Other
    }
}

/// Where a move by one word from `offset` ends in a text, forwards or backwards: past
/// the spaces, then past the word.
///
/// ```
/// use decker_doc::word_boundary;
/// use decker_text::Text;
///
/// let text = Text::plain("deep water, cold");
/// assert_eq!(word_boundary(&text, 0, true), 4);
/// assert_eq!(word_boundary(&text, 4, true), 10);
/// assert_eq!(word_boundary(&text, 10, true), 11, "the comma is a word of its own");
/// assert_eq!(word_boundary(&text, 16, false), 12);
/// ```
pub fn word_boundary(text: &Text, offset: usize, forward: bool) -> usize {
    // One character per place: an offset in this list is an offset in the text.
    let places: Vec<char> = text.to_plain().chars().collect();
    let mut at = offset.min(places.len());
    // The character the move would step over next, if any.
    let next =
        |at: usize| if forward { places.get(at) } else { at.checked_sub(1).and_then(|before| places.get(before)) };
    let step = |at: usize| if forward { at + 1 } else { at - 1 };
    while next(at).is_some_and(|character| class(*character) == Class::Space) {
        at = step(at);
    }
    match next(at).map(|character| (*character, class(*character))) {
        Some((_, Class::Word)) => {
            while next(at).is_some_and(|character| class(*character) == Class::Word) {
                at = step(at);
            }
        }
        // One sign of punctuation, one atom.
        Some((character, _)) if character == ATOM || class(character) == Class::Other => at = step(at),
        _ => {}
    }
    at
}

/// Whether a sign says what a number is of: `12 %`, `90°`.
fn is_unit_sign(character: char) -> bool {
    matches!(character, '%' | '‰' | '°')
}

/// Where the number that starts at `start` ends: its digits, with a point or a comma between two of
/// them, its power of ten (`1e-3`), the letters written against it (`5mm`) and the sign after it,
/// against it or after a space.
fn number_end(places: &[char], start: usize) -> usize {
    let is_digit = |at: usize| places.get(at).is_some_and(char::is_ascii_digit);
    let is_sign = |at: usize| places.get(at).is_some_and(|sign| matches!(sign, '-' | '+' | '−'));
    let mut end = start;
    while is_digit(end) || (matches!(places.get(end), Some('.' | ',')) && is_digit(end + 1)) {
        end += 1;
    }
    if matches!(places.get(end), Some('e' | 'E')) {
        let power = end + 1 + usize::from(is_sign(end + 1));
        if is_digit(power) {
            end = power;
        }
    }
    let written = places[end..].iter().take_while(|character| class(**character) == Class::Word).count();
    end += written;
    let sign =
        end + usize::from(written == 0 && matches!(places.get(end), Some(' ' | '\u{a0}' | '\u{202f}' | '\u{2009}')));
    if !places.get(sign).copied().is_some_and(is_unit_sign) {
        return end;
    }
    // The letter of a degree goes with it: `20 °C`.
    let degree = places[sign] == '°' && places.get(sign + 1).is_some_and(|letter| letter.is_alphabetic());
    sign + 1 + usize::from(degree)
}

/// The number an offset is in or touches: `0.8`, `0,8`, `1e-3`, `−5`, `12 %`. `None` when there is
/// none, and in a name that has digits (`v1.2`).
fn number_around(places: &[char], offset: usize) -> Option<(usize, usize)> {
    let mut at = 0;
    // One place further than the offset: it can be on the sign.
    while at <= offset + 1 && at < places.len() {
        let after_word = at > 0 && class(places[at - 1]) == Class::Word;
        if !places[at].is_ascii_digit() || after_word {
            at += 1;
            continue;
        }
        let end = number_end(places, at);
        // The sign is that of the number when nothing is written against it: not in `3-5`.
        let signed = at.checked_sub(1).filter(|sign| matches!(places[*sign], '-' | '+' | '−')).filter(|sign| {
            let before = sign.checked_sub(1).map(|before| places[before]);
            before.is_none_or(|before| before.is_whitespace() || matches!(before, '(' | '[' | '=' | '<' | '>' | '±'))
        });
        let start = signed.unwrap_or(at);
        if (start..=end).contains(&offset) {
            return Some((start, end));
        }
        at = end.max(at + 1);
    }
    None
}

/// The word around an offset of a text, as a range of offsets: what a double click
/// selects. A number is one word, with its decimal mark and the sign of its unit. Next to an atom and no word (a formula, a citation), it is the atom. On a
/// space or between two signs, the range is empty.
///
/// ```
/// use decker_doc::word_around;
/// use decker_text::Text;
///
/// let text = Text::plain("a Courant number of 0.8, 12 % less");
/// assert_eq!(word_around(&text, 20), (20, 23));
/// assert_eq!(word_around(&text, 25), (25, 29));
/// assert_eq!(word_around(&text, 3), (2, 9));
/// ```
pub fn word_around(text: &Text, offset: usize) -> (usize, usize) {
    let places: Vec<char> = text.to_plain().chars().collect();
    let offset = offset.min(places.len());
    if let Some(number) = number_around(&places, offset) {
        return number;
    }
    let is_word = |at: usize| places.get(at).is_some_and(|character| class(*character) == Class::Word);
    let (mut start, mut end) = (offset, offset);
    while start > 0 && is_word(start - 1) {
        start -= 1;
    }
    while is_word(end) {
        end += 1;
    }
    if start == end {
        // No word here: the atom the offset touches, the one after it first.
        if places.get(offset) == Some(&ATOM) {
            return (offset, offset + 1);
        }
        if offset > 0 && places.get(offset - 1) == Some(&ATOM) {
            return (offset - 1, offset);
        }
    }
    (start, end)
}

impl Document {
    /// What the document is walked through, in reading order. Notes are not listed:
    /// the caret enters one by a click, and stays in it.
    fn steps(&self) -> Vec<Step> {
        let mut steps = Vec::new();
        for block in self.blocks() {
            // A listing without a caption has nowhere to write on the pages: its code is changed in a panel.
            let mut parts = block.kind.parts();
            if matches!(&block.kind, BlockKind::Code(code) if code.caption.is_empty()) {
                parts.clear();
            }
            if parts.is_empty() {
                steps.push(Step::Block(block.id));
            }
            steps.extend(parts.into_iter().map(|part| Step::Text(block.id, part)));
        }
        steps
    }

    /// The length of a text, 0 when there is no such text.
    fn length(&self, block: BlockId, part: &Part) -> usize {
        self.text(block, part).map_or(0, Text::len)
    }

    /// The stop at the start (`at_start`) or the end of a step.
    fn enter(&self, step: &Step, at_start: bool) -> Stop {
        match step {
            Step::Block(block) => Stop::On(*block),
            Step::Text(block, part) => {
                let offset = if at_start { 0 } else { self.length(*block, part) };
                Stop::At(Position { block: *block, part: part.clone(), offset })
            }
        }
    }

    /// The stop after (`forward`) or before the step a stop is in; `None` at the end of
    /// the document, or when the stop is in a note or in nothing the document has.
    fn neighbour(&self, from: &Stop, forward: bool) -> Option<Stop> {
        let steps = self.steps();
        let here = steps.iter().position(|step| match (step, from) {
            (Step::Text(block, part), Stop::At(position)) => *block == position.block && *part == position.part,
            (Step::Block(block), Stop::On(on)) => block == on,
            // From a caption whose last letter was just erased.
            (Step::Block(block), Stop::At(position)) => *block == position.block,
            _ => false,
        })?;
        let next = if forward { here.checked_add(1)? } else { here.checked_sub(1)? };
        // Coming from before, the caret lands at the start; from after, at the end.
        steps.get(next).map(|step| self.enter(step, forward))
    }

    /// The first stop of the document: where the caret is when a document opens. `None`
    /// for a document without blocks.
    pub fn first_stop(&self) -> Option<Stop> {
        self.steps().first().map(|step| self.enter(step, true))
    }

    /// The last stop of the document. In a table it is the end of the last cell: its caption
    /// comes after the cells in the walk, but stands above them on the page.
    pub fn last_stop(&self) -> Option<Stop> {
        let steps = self.steps();
        let last = steps.last()?;
        let Step::Text(table, Part::Caption) = last else { return Some(self.enter(last, false)) };
        let in_cell = |step: &&Step| matches!(step, Step::Text(block, Part::Cell { .. }) if block == table);
        Some(self.enter(steps.iter().rev().find(in_cell).unwrap_or(last), false))
    }

    /// One place further (`forward`) or back: the next character or atom, or, at the
    /// end of a text, the start of what follows. `None` when there is nowhere to go.
    ///
    /// ```
    /// use decker_doc::{BlockKind, Document, Equation, Paragraph, Position, Stop};
    /// use decker_text::Text;
    ///
    /// let mut document = Document::new();
    /// let first = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("ab") }));
    /// let formula = document.push(BlockKind::Equation(Equation::default()));
    ///
    /// let end = Stop::At(Position::body(first, 2));
    /// assert_eq!(document.step(&Stop::At(Position::body(first, 1)), true), Some(end.clone()));
    /// // After the end of the paragraph comes the equation, as a whole.
    /// assert_eq!(document.step(&end, true), Some(Stop::On(formula)));
    /// assert_eq!(document.step(&Stop::On(formula), true), None);
    /// ```
    pub fn step(&self, from: &Stop, forward: bool) -> Option<Stop> {
        if let Stop::At(position) = from {
            let length = self.length(position.block, &position.part);
            let offset = position.offset.min(length);
            if forward && offset < length {
                return Some(Stop::At(Position { offset: offset + 1, ..position.clone() }));
            }
            if !forward && offset > 0 {
                return Some(Stop::At(Position { offset: offset - 1, ..position.clone() }));
            }
        }
        self.neighbour(from, forward)
    }

    /// One word further or back. At the end of a text, as [`Document::step`].
    pub fn step_word(&self, from: &Stop, forward: bool) -> Option<Stop> {
        if let Stop::At(position) = from {
            if let Some(text) = self.text(position.block, &position.part) {
                let offset = word_boundary(text, position.offset, forward);
                if offset != position.offset.min(text.len()) {
                    return Some(Stop::At(Position { offset, ..position.clone() }));
                }
            }
        }
        self.neighbour(from, forward)
    }

    /// The start (`start`) or the end of the text a position is in.
    pub fn text_edge(&self, position: &Position, start: bool) -> Position {
        let offset = if start { 0 } else { self.length(position.block, &position.part) };
        Position { offset, ..position.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::read;
    use decker_text::{CharStyle, Inline};
    use std::collections::BTreeSet;

    /// A document from its text.
    fn document(text: &str) -> Document {
        read(text, &BTreeSet::new()).expect("a document")
    }

    /// Every stop of a document, walking one way from one end.
    fn walk(document: &Document, forward: bool, by_word: bool) -> Vec<Stop> {
        let mut stops = Vec::new();
        let mut at = if forward { document.first_stop() } else { document.last_stop() };
        while let Some(stop) = at {
            stops.push(stop.clone());
            at = if by_word { document.step_word(&stop, forward) } else { document.step(&stop, forward) };
        }
        stops
    }

    #[test]
    fn the_end_of_a_document_that_ends_with_a_table_is_its_last_cell() {
        let document = document("Waves.\n\n| a | b |\n|---|---|\n| c | deep |\n\n: A table.\n");
        let Some(Stop::At(end)) = document.last_stop() else { panic!("a place in a text") };
        assert_eq!((end.part, end.offset), (Part::Cell { row: 1, column: 1 }, 4));
    }

    #[test]
    fn walking_back_meets_the_same_stops_as_walking_forward() {
        let text = "# Waves\n\nDeep $c$ water.\n\n$$\nc = 1\n$$\n\n| a | b |\n|---|---|\n| c | d |\n\n: A table.\n\n\\newpage\n";
        let document = document(text);
        let forward = walk(&document, true, false);
        let mut back = walk(&document, false, false);
        back.reverse();
        assert_eq!(forward, back);
        let on: Vec<&Stop> = forward.iter().filter(|stop| matches!(stop, Stop::On(_))).collect();
        assert_eq!(on.len(), 2, "the equation and the page break");
    }

    #[test]
    fn the_cells_of_a_table_are_walked_row_by_row_then_its_caption() {
        let document = document("| a | b |\n|---|---|\n| c | d |\n\n: T\n");
        let parts: Vec<Part> = walk(&document, true, true)
            .into_iter()
            .filter_map(|stop| match stop {
                Stop::At(position) if position.offset == 0 => Some(position.part),
                _ => None,
            })
            .collect();
        let cell = |row, column| Part::Cell { row, column };
        assert_eq!(parts, [cell(0, 0), cell(0, 1), cell(1, 0), cell(1, 1), Part::Caption]);
    }

    #[test]
    fn a_formula_in_a_line_is_stepped_over_as_one_word() {
        let document = document("Speed $c = 1$ here.\n");
        let offsets: Vec<usize> = walk(&document, true, true)
            .into_iter()
            .filter_map(|stop| match stop {
                Stop::At(position) => Some(position.offset),
                Stop::On(_) => None,
            })
            .collect();
        assert_eq!(offsets, [0, 5, 7, 12, 13]);
    }

    #[test]
    fn a_double_click_selects_the_word_under_it() {
        let text = Text::plain("deep water's edge");
        assert_eq!(word_around(&text, 7), (5, 12));
        assert_eq!(word_around(&text, 4), (0, 4), "just after a word");
        assert_eq!(word_around(&Text::plain("a  b"), 2), (2, 2), "between two spaces");
        assert_eq!(
            (word_around(&Text::new(), 0), word_around(&Text::plain(" a"), 0)),
            ((0, 0), (0, 0)),
            "at the start"
        );
        // A formula between two spaces is taken whole, from either side.
        let formula = Text::from_inlines(vec![
            Inline::run("a ", CharStyle::default()),
            Inline::math("x"),
            Inline::run(" b", CharStyle::default()),
        ]);
        assert_eq!(word_around(&formula, 2), (2, 3));
        assert_eq!(word_around(&formula, 3), (2, 3));
    }

    #[test]
    fn a_double_click_selects_a_number_with_its_mark_and_the_sign_of_its_unit() {
        // Each number is written between two words: a click on any of its characters takes it whole.
        for number in
            ["0.8", "0,8", "1e-3", "1.5e+6", "12 %", "12\u{202f}%", "90°", "20 °C", "−5", "1,234.5", "5mm", "7"]
        {
            let text = Text::plain(&format!("of {number} or"));
            let end = 3 + number.chars().count();
            for offset in 3..=end {
                assert_eq!(word_around(&text, offset), (3, end), "{number} at {offset}");
            }
        }
        // The end of a sentence, a range and a name with digits are not parts of a number.
        assert_eq!(word_around(&Text::plain("in 2001."), 4), (3, 7));
        assert_eq!(word_around(&Text::plain("3-5"), 3), (2, 3));
        assert_eq!(word_around(&Text::plain("roe2001a"), 5), (0, 8));
        assert_eq!(word_around(&Text::plain("deep 5"), 2), (0, 4));
    }

    #[test]
    fn the_caret_does_not_walk_out_of_a_note() {
        let document = document("Water.^[A note.]\n");
        let block = document.blocks()[0].id;
        let note = Part::Note { of: Box::new(Part::Body), at: 6 };
        let end = Stop::At(Position { block, part: note.clone(), offset: 7 });
        assert_eq!(document.step(&end, true), None);
        let start = document.text_edge(&Position { block, part: note, offset: 3 }, true);
        assert_eq!(start.offset, 0);
    }
}
