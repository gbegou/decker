//! The formulas of the text, TeX in pandoc, written as Typst math.
//!
//! A formula is found as pandoc finds it: `$…$` (the first `$` followed by a character
//! that is not a space, the last after one, and not followed by a digit, so that
//! "$5 and $10" is no formula), `$$…$$`, `\(…\)`, `\[…\]`, and the LaTeX environments
//! of formulas (`\begin{equation}…\end{equation}`). Each is converted by
//! [`to_typst`], with the TeX definitions of the file before it so that its macros are
//! expanded; what the conversion reports is reported with the line of the formula.
//!
//! A displayed formula is a block in decker: it is put on lines of its own, the text
//! around it going on in a paragraph after it. Its label is the one written after it
//! (`$$ … $$ {#eq:x}`, as pandoc-crossref has it) or the `\label` inside it; it is
//! numbered when it has a label or is in a numbering environment, as pandoc-crossref
//! numbers it, unless it says `{.unnumbered}`.

use decker_text::markdown::Attrs;

use crate::math::from_latex::{to_typst, Converted};

use super::blocks::MATH_ENVIRONMENTS;
use super::inline::Scan;
use super::lists::list_marker;
use super::Importer;

impl Importer<'_> {
    /// A dollar: a formula in the line, a displayed one, or a dollar decker must not
    /// take for a formula.
    pub(super) fn dollar(&mut self, scan: &mut Scan) {
        let at = scan.at;
        if scan.get(at + 1) == Some('$') {
            match closing(scan, at + 2, "$$") {
                Some(close) => {
                    let latex = scan.slice(at + 2, close);
                    self.display(scan, &latex, close + 2);
                }
                None => scan.out.push_str("\\$\\$"),
            }
            if scan.at == at {
                scan.at = at + 2;
            }
            return;
        }
        let opens = scan.get(at + 1).is_some_and(|c| !c.is_whitespace());
        let close = if opens { closing_dollar(scan, at + 1) } else { None };
        match close {
            Some(close) => {
                let latex = scan.slice(at + 1, close);
                self.in_line(scan, &latex, close + 1);
            }
            None => {
                scan.out.push_str("\\$");
                scan.at = at + 1;
            }
        }
    }

    /// A formula between `\(` and `\)` (in the line) or `\[` and `\]` (displayed).
    pub(super) fn delimited(&mut self, scan: &mut Scan, end: &str, display: bool) {
        let at = scan.at;
        let Some(close) = closing(scan, at + 2, end) else {
            scan.out.push_str(&scan.slice(at, at + 2));
            scan.at = at + 2;
            return;
        };
        let latex = scan.slice(at + 2, close);
        if display {
            self.display(scan, &latex, close + 2);
        } else {
            self.in_line(scan, &latex, close + 2);
        }
    }

    /// `\begin{name}` at the place of the reading: when `name` is an environment of
    /// formulas, the whole environment is a displayed formula. Whether it was one.
    pub(super) fn environment(&mut self, scan: &mut Scan, name: &str) -> bool {
        if !MATH_ENVIRONMENTS.contains(&name.trim_end_matches('*')) {
            return false;
        }
        let end = format!("\\end{{{name}}}");
        let Some(close) = scan.find(scan.at, &end) else { return false };
        let latex = scan.slice(scan.at, close + end.chars().count());
        self.display(scan, &latex, close + end.chars().count());
        true
    }

    /// Writes a formula in the line, and goes on at `next`.
    fn in_line(&mut self, scan: &mut Scan, latex: &str, next: usize) {
        // In a row of a table, `\|` is a `|` that does not end the cell, in pandoc as in
        // decker: the formula has a `|`, and its Typst has `\|` for each one.
        let in_table = scan.out.rsplit('\n').next().is_some_and(|line| line.trim_start().starts_with('|'));
        let latex = if in_table { latex.replace("\\|", "|") } else { latex.to_string() };
        let converted = self.convert(&latex, scan.line());
        let typst = converted.typst.replace('\n', " ");
        let typst = if in_table { typst.replace('|', "\\|") } else { typst };
        scan.out.push_str(&format!("${typst}$"));
        scan.at = next;
    }

    /// Writes a displayed formula on lines of its own, with its label, and goes on at
    /// `next`: after the attributes that follow it, which are its own.
    fn display(&mut self, scan: &mut Scan, latex: &str, next: usize) {
        let converted = self.convert(latex, scan.line());
        let spaces = scan.chars[next.min(scan.chars.len())..].iter().take_while(|c| **c == ' ').count();
        let mut next = next + spaces;
        let mut attrs = Attrs::default();
        if scan.get(next) == Some('{') {
            if let Some(close) = scan.find(next, "}") {
                attrs = Attrs::parse(&scan.slice(next + 1, close));
                next = close + 1;
            }
        }
        let label = attrs.id.clone().or_else(|| converted.labels.first().cloned());
        let numbered = !(attrs.has("unnumbered") || attrs.has("-")) && (label.is_some() || converted.numbered);
        let mut written = Attrs { id: label, ..Attrs::default() };
        if !numbered {
            written.class("unnumbered");
        }
        // The line the formula is on, as written so far, gives its indentation.
        let line = scan.out.rsplit('\n').next().unwrap_or_default().to_string();
        let lead = line.len() - line.trim_start().len();
        let indent = " ".repeat(if list_marker(&line).is_some() && !line.trim().is_empty() { lead + 4 } else { lead });
        if !line.trim().is_empty() {
            let kept = scan.out.trim_end().len();
            scan.out.truncate(kept);
            scan.out.push_str(&format!("\n\n{indent}"));
        }
        let typst = converted.typst.trim();
        if typst.contains('\n') {
            scan.out.push_str("$$\n");
            for formula_line in typst.lines() {
                scan.out.push_str(&format!("{indent}{formula_line}\n"));
            }
            scan.out.push_str(&format!("{indent}$$ {}", written.write()));
        } else {
            scan.out.push_str(&format!("$$ {typst} $$ {}", written.write()));
        }
        let kept = scan.out.trim_end().trim_end_matches("{}").trim_end().len();
        scan.out.truncate(kept);
        // What follows on the same line is a paragraph of its own.
        let rest = scan.chars[next.min(scan.chars.len())..].iter().take_while(|c| **c == ' ').count();
        if scan.get(next + rest).is_some_and(|c| c != '\n') {
            scan.out.push_str(&format!("\n\n{indent}"));
            next += rest;
        }
        scan.at = next;
    }

    /// Converts a TeX formula to Typst math, with the definitions of the file, and
    /// reports what could not be converted exactly, at line `number`.
    fn convert(&mut self, latex: &str, number: usize) -> Converted {
        let converted = to_typst(&format!("{}{latex}", self.macros));
        for problem in &converted.problems {
            // A command that is not known is said once; another problem at each place.
            let key = match &problem.name {
                Some(name) => format!("math {name}"),
                None => format!("math {number} {}", problem.message),
            };
            self.remark_once(&key, problem.code, number, problem.message.clone());
        }
        converted
    }
}

/// The place of `end` from `from`, a backslash making the character after it ordinary.
fn closing(scan: &Scan, from: usize, end: &str) -> Option<usize> {
    let mut at = from;
    while at < scan.chars.len() {
        if scan.starts_with(at, end) {
            return Some(at);
        }
        at += if scan.chars[at] == '\\' && !end.starts_with('\\') { 2 } else { 1 };
    }
    None
}

/// The dollar that closes a formula in the line opened before `from`: after a character
/// that is not a space nor a backslash, and not followed by a digit.
fn closing_dollar(scan: &Scan, from: usize) -> Option<usize> {
    let mut at = from;
    while at < scan.chars.len() {
        match scan.chars[at] {
            '\\' => at += 1,
            '$' => {
                let after_word = !scan.chars[at - 1].is_whitespace();
                let free = scan.get(at + 1).is_none_or(|c| !c.is_ascii_digit());
                if after_word && free {
                    return Some(at);
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}
