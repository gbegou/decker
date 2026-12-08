//! Lists: their items, and the lines that continue an item, indented as decker reads
//! them.
//!
//! Pandoc nests an item, or continues one, by indenting it to where the text of the item
//! above starts: two spaces after `- `, three after `1. `. decker nests by four spaces a
//! level, whatever the sign. So the column where the text of each open item starts in
//! the source is kept, and each line inside a list is indented again by its level.
//!
//! ```text
//! * one                 - one
//!   + inner       →         - inner
//! #. first              1. first
//! #. second             2. second
//! ```

use super::blocks::{indent_of, Pass};

/// The spaces of one level of nesting in decker's file.
const STEP: usize = 4;

/// The sign of a list item at the start of a line.
pub(super) struct Marker<'a> {
    /// The spaces before the sign.
    indent: usize,
    /// The number written, for a numbered item; `Some(None)` for `#.`, which numbers
    /// itself.
    number: Option<Option<u32>>,
    /// The column where the text of the item starts.
    content: usize,
    /// What follows the sign on the line.
    rest: &'a str,
}

/// The lists open at the line being read.
#[derive(Default)]
pub(super) struct Lists {
    /// For each open item, from the outermost: the column where its text starts in the
    /// source.
    open: Vec<usize>,
    /// For each level, the number of the last numbered item met there.
    numbers: Vec<u32>,
}

/// Reads the sign of a list item: `-`, `*` or `+`; a number and `.` or `)`; `#.`; or a
/// number in parentheses, `(1)`. It is followed by a space or the end of the line.
pub(super) fn list_marker(line: &str) -> Option<Marker<'_>> {
    let text = line.trim_start();
    let indent = indent_of(line);
    let (number, length) = sign(text)?;
    let after = &text[length..];
    if !after.is_empty() && !after.starts_with(' ') {
        return None;
    }
    let spaces = after.len() - after.trim_start().len();
    // Five spaces or more after the sign start code inside the item: its text starts
    // one space after the sign.
    let content = indent + length + if spaces == 0 || spaces >= 5 { 1 } else { spaces };
    Some(Marker { indent, number, content, rest: after.trim_start() })
}

/// The sign a text starts with, if it is one of a list item: the number it gives (see
/// [`Marker::number`]) and its length.
fn sign(text: &str) -> Option<(Option<Option<u32>>, usize)> {
    if text.starts_with(['-', '*', '+']) {
        return Some((None, 1));
    }
    if text.starts_with("#.") {
        return Some((Some(None), 2));
    }
    // `(1)` is a number with a parenthesis on each side.
    let opening = usize::from(text.starts_with('('));
    let digits = text[opening..].chars().take_while(char::is_ascii_digit).count();
    let after = &text[opening + digits..];
    let closed = if opening == 1 { after.starts_with(')') } else { after.starts_with(['.', ')']) };
    if digits == 0 || digits >= 10 || !closed {
        return None;
    }
    Some((Some(text[opening..opening + digits].parse().ok()), opening + digits + 1))
}

impl Lists {
    /// Where a line that is not an item goes: `Some(spaces)`, the indentation it takes,
    /// when it is inside an item; `None` when no list is open, or when the line closes
    /// them all. `after_blank` says whether the line follows an empty one.
    pub fn place(&mut self, line: &str, after_blank: bool) -> Option<usize> {
        if self.open.is_empty() {
            return None;
        }
        // A line that follows text directly continues the text of the last item.
        if !after_blank {
            return Some(self.open.len() * STEP);
        }
        let indent = indent_of(line);
        // The deepest item whose text the line reaches.
        match self.open.iter().rposition(|content| indent >= *content) {
            Some(level) => {
                let content = self.open[level];
                self.open.truncate(level + 1);
                Some((level + 1) * STEP + indent - content)
            }
            None => {
                self.open.clear();
                self.numbers.clear();
                None
            }
        }
    }

    /// Opens the item of `marker`, closing those it is not inside; gives its level and
    /// the number it is to be written with (0 for an item that is not numbered).
    fn item(&mut self, marker: &Marker) -> (usize, u32) {
        while self.open.last().is_some_and(|content| marker.indent < *content) {
            self.open.pop();
        }
        let level = self.open.len();
        self.open.push(marker.content);
        // The numbers of the lists nested deeper are forgotten.
        self.numbers.resize(level + 1, 0);
        let number = match marker.number {
            None => 0,
            Some(Some(number)) => number,
            Some(None) => self.numbers[level] + 1,
        };
        self.numbers[level] = number;
        (level, number)
    }
}

impl Pass<'_, '_> {
    /// Writes the list item at line `at` as decker writes it, and gives the line after it.
    pub(super) fn list_item(&mut self, at: usize) -> usize {
        let line = self.lines[at];
        let Some(marker) = list_marker(line) else {
            self.push(at, line.to_string());
            return at + 1;
        };
        let (level, number) = self.lists.item(&marker);
        let sign = if marker.number.is_some() { format!("{number}.") } else { String::from("-") };
        let text = format!("{}{sign} {}", " ".repeat(level * STEP), marker.rest);
        self.push(at, text.trim_end().to_string());
        at + 1
    }
}
