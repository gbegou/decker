//! Finding where a block ends: by its indentation, or by the fence that closes it.
//!
//! It is done on lines, before anything in them is read, because a line of code or of a formula can
//! look like any other markup: a `:::` inside code closes nothing. Whoever reads a block asks here
//! first, then reads only the lines that are its own.

/// The spaces a line starts with.
pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A line without its first `spaces` spaces (or without those it has, when fewer).
pub(super) fn strip_indent(line: &str, spaces: usize) -> &str {
    &line[indent_of(line).min(spaces)..]
}

/// Whether a line opens a block that ends with a fence: code, a formula, a `:::` block.
pub(super) fn opens_fence(line: &str) -> bool {
    let start = line.trim_start();
    start.starts_with("```") || start.starts_with(":::") || start.starts_with("$$")
}

/// Whether a line that comes right after a line of text goes on with it, wherever it starts: text,
/// or a formula.
pub(super) fn goes_on(line: &str) -> bool {
    !opens_fence(line) || line.trim_start().starts_with("$$")
}

/// The backticks a line of code fence starts with, 0 when it is not one.
pub(super) fn backticks(line: &str) -> usize {
    let count = line.trim_start().chars().take_while(|c| *c == '`').count();
    if count >= 3 {
        count
    } else {
        0
    }
}

/// Walks over lines, telling for each whether it is inside a block with fences: code,
/// where nothing is markup, a formula on several lines, a `:::` block.
///
/// A struct with a method that is called line after line: a small "state machine".
#[derive(Default)]
pub(super) struct Fences {
    /// The length of the fence that opened the code the lines are in, 0 outside code.
    code: usize,
    /// Whether the lines are in a formula on several lines.
    formula: bool,
    /// How many `:::` blocks are open.
    colons: usize,
}

impl Fences {
    /// Takes the next line. Tells whether it is code or formula (fences included), where
    /// a `:::` is not a fence.
    fn is_verbatim(&mut self, line: &str) -> bool {
        let ticks = backticks(line);
        if self.code > 0 {
            // Code ends at a fence at least as long as the one that opened it, alone on
            // its line.
            if ticks >= self.code && line.trim().chars().all(|c| c == '`') {
                self.code = 0;
            }
            return true;
        }
        let dollars = line.trim_start().starts_with("$$");
        if self.formula {
            self.formula = !dollars;
            return true;
        }
        self.code = ticks;
        // A formula written on one line closes on the line that opens it.
        self.formula = dollars && !line.trim_start()[2..].contains("$$");
        ticks > 0 || dollars
    }

    /// Whether a block with fences is open after the lines taken so far.
    pub fn is_open(&self) -> bool {
        self.code > 0 || self.formula || self.colons > 0
    }

    /// Takes the next line and tells whether it is inside a block with fences, or one of
    /// its fences.
    pub fn is_inside(&mut self, line: &str) -> bool {
        if self.is_verbatim(line) {
            return true;
        }
        if !line.trim_start().starts_with(":::") {
            return self.colons > 0;
        }
        // Colons alone close a block; with attributes after them they open one.
        if line.trim().chars().all(|c| c == ':') {
            self.colons = self.colons.saturating_sub(1);
        } else {
            self.colons += 1;
        }
        true
    }
}

/// The sign of a list item at the start of a line.
pub(super) struct Marker<'a> {
    /// The spaces before the sign.
    pub indent: usize,
    /// The number written, for a numbered item.
    pub number: Option<u32>,
    /// What follows the sign on the line.
    pub rest: &'a str,
    /// The column where its text starts; after the sign and a space when it has none.
    pub text: usize,
}

/// Reads the sign of a list item: `-`, `*` or `+`, or a number and `.` or `)`, followed
/// by a space or the end of the line.
pub(super) fn marker(line: &str) -> Option<Marker<'_>> {
    let text = line.trim_start();
    let indent = line.len() - text.len();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let (number, sign_end) = if digits > 0 && text[digits..].starts_with(['.', ')']) {
        // `.ok()?`: a number too long to be one makes the line ordinary text.
        (Some(text[..digits].parse().ok()?), digits + 1)
    } else if text.starts_with(['-', '*', '+']) {
        (None, 1)
    } else {
        return None;
    };
    let rest = &text[sign_end..];
    // Five spaces and more are one, then a text that starts with spaces: pandoc does so.
    let gap = Some(indent_of(rest)).filter(|gap| (1..=4).contains(gap) && *gap < rest.len()).unwrap_or(1);
    let text = indent + sign_end + gap;
    (rest.is_empty() || rest.starts_with(' ')).then_some(Marker { indent, number, rest, text })
}

/// The end of what continues a list item: of the lines indented by at least `depth`
/// spaces that start at `start`. They end at the first line that is less indented, or
/// that is another list item, empty lines and the inside of blocks with fences apart. A line
/// that goes on with the text of the line before may be less indented; `joined` tells whether
/// the first one does. Empty lines at the end are left out.
pub(super) fn indented_end(lines: &[&str], start: usize, depth: usize, joined: bool) -> usize {
    let mut fences = Fences::default();
    let mut after_text = joined;
    let mut end = start;
    for (at, line) in lines.iter().enumerate().skip(start) {
        let empty = line.trim().is_empty();
        // The line is looked at before it is given to `fences`: one that opens a block
        // less indented is already outside.
        let is_under = indent_of(line) >= depth || (after_text && goes_on(line));
        if !fences.is_open() && !empty && (!is_under || marker(line).is_some()) {
            break;
        }
        fences.is_inside(line);
        after_text = !empty && !fences.is_open() && goes_on(line);
        if !empty {
            end = at + 1;
        }
    }
    end
}

/// The line that closes the `:::` block opened at line `open`: a `:::` alone on its line,
/// once every block opened inside is closed. `None` when the block is never closed.
pub(super) fn closing_colons(lines: &[&str], open: usize) -> Option<usize> {
    let mut fences = Fences::default();
    for (at, line) in lines.iter().enumerate().skip(open) {
        fences.is_inside(line);
        if !fences.is_open() {
            return Some(at);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indented_lines_end_at_the_first_line_less_indented() {
        let lines = ["    a", "", "    b", "", "c"];
        assert_eq!(indented_end(&lines, 0, 4, false), 3);
        assert_eq!(indented_end(&["    a", ""], 0, 4, false), 1);
    }

    #[test]
    fn code_keeps_lines_that_are_not_indented() {
        let lines = ["    ```", "", "x", "    ```", "y"];
        assert_eq!(indented_end(&lines, 0, 4, false), 4);
    }

    #[test]
    fn another_item_ends_what_continues_an_item_unless_inside_a_block() {
        let lines = ["    ::: {.proof}", "    - inside", "    :::", "", "    - nested item"];
        assert_eq!(indented_end(&lines, 0, 4, false), 3);
    }

    #[test]
    fn colons_close_the_block_they_opened() {
        let lines = ["::: {.theorem}", "a", "::: {.contents}", ":::", "```", ":::", "```", ":::", "b"];
        assert_eq!(closing_colons(&lines, 0), Some(7));
        assert_eq!(closing_colons(&["::: {.proof}", "a"], 0), None);
    }
}
