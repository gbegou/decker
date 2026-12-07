//! The formulas of a LaTeX document as Typst math.

use super::text::{occurrences, split_rows, split_top, without};
use super::Reader;
use crate::latex_notations::Scanner;

/// Where the formulas of `text` are: the byte ranges of `$…$`, `\(…\)`,
/// `\[…\]` and of the environments of display formulas.
fn spans(text: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                let rest = &text[i..];
                let close = if rest.starts_with("\\(") {
                    rest.find("\\)")
                } else if rest.starts_with("\\[") {
                    rest.find("\\]")
                } else if let Some(named) = rest.strip_prefix("\\begin{") {
                    let env = named.split('}').next().unwrap_or("");
                    let known = super::EQUATIONS.contains(&env.trim_end_matches('*')) || env == "math";
                    known.then(|| rest.find(&format!("\\end{{{env}}}"))).flatten()
                } else {
                    None
                };
                match close {
                    Some(end) => {
                        out.push((i, i + end));
                        i += end;
                    }
                    None => i += 2,
                }
            }
            b'$' => {
                let double = text[i..].starts_with("$$");
                let open = if double { 2 } else { 1 };
                let mut k = i + open;
                while k < bytes.len() && bytes[k] != b'$' {
                    k += if bytes[k] == b'\\' { 2 } else { 1 };
                }
                out.push((i, k.min(bytes.len())));
                i = k + open;
            }
            _ => i += 1,
        }
    }
    out
}

/// The commands, among those `defined`, that stand for symbols: used in
/// the formulas of `body` and nowhere else, or used by such a command.
pub(super) fn symbols(defined: &[(String, u8, String)], body: &str) -> Vec<String> {
    let spans = spans(body);
    let in_math = |at: usize| spans.iter().any(|(start, end)| at > *start && at < *end);
    let fits = |name: &str, definition: &str| {
        deck_core::notations::valid_name(name)
            && !["\\begin", "\\end", "\\item", "\\section", "\\cite", "\\ref", "\\label"]
                .iter()
                .any(|c| definition.contains(c))
    };
    let mut names: Vec<String> = vec![];
    for (name, _, definition) in defined {
        let mut uses = occurrences(body, name).peekable();
        if fits(name, definition) && uses.peek().is_some() && uses.all(|at| in_math(at - 1)) {
            names.push(name.clone());
        }
    }
    // A command the text does not use, but a symbol does.
    loop {
        let more: Vec<String> = defined
            .iter()
            .filter(|(name, _, definition)| {
                !names.contains(name)
                    && fits(name, definition)
                    && occurrences(body, name).next().is_none()
                    && defined
                        .iter()
                        .any(|(user, _, of)| names.contains(user) && occurrences(of, name).next().is_some())
            })
            .map(|(name, _, _)| name.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        names.extend(more);
    }
    names
}

/// A formula without what does not print or what the converter does not
/// know.
fn clean(latex: &str) -> String {
    let text = without(
        latex,
        &[
            ("label", 1),
            ("tag", 1),
            ("nonumber", 0),
            ("notag", 0),
            ("displaystyle", 0),
            ("textstyle", 0),
            ("scriptstyle", 0),
            ("limits", 0),
            ("nolimits", 0),
            ("allowbreak", 0),
            ("hspace", 1),
            ("vspace", 1),
            ("ensuremath", 0),
            ("hline", 0),
            ("boldmath", 0),
            ("unboldmath", 0),
            ("mathstrut", 0),
        ],
    );
    let mut text = text.replace("\\!", "");
    for (from, to) in [
        ("bm", "boldsymbol"),
        ("mathbfit", "boldsymbol"),
        ("mbox", "text"),
        ("hbox", "text"),
        ("textnormal", "text"),
        ("textup", "text"),
        ("eqref", "text"),
        ("ref", "text"),
        ("dfrac", "frac"),
        ("tfrac", "frac"),
        ("lvert", "vert"),
        ("rvert", "vert"),
        ("ge", "geq"),
        ("le", "leq"),
    ] {
        let mut out = String::new();
        let mut from_at = 0;
        for at in occurrences(&text, from) {
            out.push_str(&text[from_at..at - from.len()]);
            out.push_str(to);
            from_at = at;
        }
        out.push_str(&text[from_at..]);
        text = out;
    }
    text
}

/// Commas and semicolons that would end a cell of `mat(…)` or `cases(…)`,
/// written as text.
fn protect(cell: &str) -> String {
    let mut out = String::new();
    let (mut depth, mut string) = (0usize, false);
    for c in cell.chars() {
        match c {
            '"' => string = !string,
            '(' | '[' | '{' if !string => depth += 1,
            ')' | ']' | '}' if !string => depth = depth.saturating_sub(1),
            ',' | ';' if !string && depth == 0 => {
                out.push_str(&format!("\"{c}\""));
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// What the converter spaces out, written as a hand would: `0 . 3` is a
/// number, a sentence's full stop follows its formula.
fn tidy(typst: &str) -> String {
    let chars: Vec<char> = typst.chars().collect();
    let mut out = String::with_capacity(typst.len());
    let mut string = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        string ^= c == '"';
        let digit = |k: Option<&char>| k.is_some_and(char::is_ascii_digit);
        if !string && c == ' ' && chars.get(i + 1) == Some(&'.') {
            let before = out.chars().last();
            let number = digit(before.as_ref()) && chars.get(i + 2) == Some(&' ') && digit(chars.get(i + 3));
            let end = chars[i + 2..].iter().all(|c| c.is_whitespace())
                || chars.get(i + 2) == Some(&' ') && chars.get(i + 3) == Some(&'\\');
            if number {
                out.push('.');
                i += 3;
                continue;
            }
            if end && before.is_some_and(|b| b.is_alphanumeric() || b == ')') {
                out.push('.');
                i += 2;
                continue;
            }
        }
        if !string && matches!(c, '+' | '=') && chars.get(i + 1) == Some(&'(') && out.ends_with(' ') {
            out.push(c);
            out.push(' ');
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

impl Reader<'_> {
    /// LaTeX math as Typst math. What cannot be converted is shown as
    /// its LaTeX source, and reported.
    pub(super) fn math(&mut self, latex: &str) -> String {
        if latex.trim().is_empty() {
            return String::new();
        }
        // What is written must be Typst that typesets: names Typst or the
        // notations know (the check of the LaTeX export, which reads it back).
        let arguments = |name: &str| self.formulas.arguments(name).map(usize::from);
        let typst = self.math_typst(latex);
        let checked = typst.as_ref().map(|typst| crate::typst_math::convert(typst, &arguments));
        match (typst, checked) {
            (Some(typst), Some(Ok(_))) => typst,
            (_, checked) => {
                let short: String = latex.split_whitespace().collect::<Vec<_>>().join(" ");
                let short: String =
                    if short.chars().count() > 60 { short.chars().take(60).chain(['…']).collect() } else { short };
                // Why, when the converted formula says it.
                let why = match checked {
                    Some(Err(e)) => format!(" ({e})"),
                    _ => String::new(),
                };
                self.warn(format!("a formula is not converted and shows its LaTeX source{why}: {short}"));
                format!("\"{}\"", latex.trim().replace('\\', "\\\\").replace('"', "\\\""))
            }
        }
    }

    fn math_typst(&self, latex: &str) -> Option<String> {
        let mut text = clean(&crate::latex_notations::plain_tex(latex));
        // The environments inside (cases, matrices), innermost first.
        let mut inside: Vec<String> = vec![];
        while let Some(start) = text.rfind("\\begin{") {
            let name_at = start + "\\begin{".len();
            let env = text[name_at..].split('}').next()?.to_string();
            let body_at = name_at + env.len() + 1;
            let close = format!("\\end{{{env}}}");
            let end = text[body_at..].find(&close)? + body_at;
            inside.push(self.math_environment(&env, &text[body_at..end])?);
            text = format!("{}\\text{{QQENV{}Q}}{}", &text[..start], inside.len() - 1, &text[end + close.len()..]);
        }
        let mut typst = if text.contains("\\\\") || split_top(&text, '&').len() > 1 {
            let rows = self.math_rows(&text)?;
            rows.iter().map(|cells| cells.join(" & ")).collect::<Vec<_>>().join(" \\\n")
        } else {
            self.formulas.typst(&text)?
        };
        for _ in 0..=inside.len() {
            for (k, of) in inside.iter().enumerate() {
                typst = typst.replace(&format!("\"QQENV{k}Q\""), of);
            }
        }
        (!typst.contains("QQENV")).then(|| tidy(typst.trim()))
    }

    /// The rows of an alignment, each cut into its cells.
    fn math_rows(&self, text: &str) -> Option<Vec<Vec<String>>> {
        let mut rows = vec![];
        for row in split_rows(text) {
            let cells: Option<Vec<String>> = split_top(&row, '&')
                .iter()
                .map(|cell| if cell.trim().is_empty() { Some(String::new()) } else { self.formulas.typst(cell) })
                .collect();
            rows.push(cells?);
        }
        while rows.last().is_some_and(|row: &Vec<String>| row.iter().all(String::is_empty)) {
            rows.pop();
        }
        Some(rows)
    }

    /// An environment inside a formula, as Typst.
    fn math_environment(&self, env: &str, body: &str) -> Option<String> {
        let base = env.trim_end_matches('*');
        let body = if matches!(base, "array" | "alignedat") {
            let mut s = Scanner { text: body, at: 0 };
            let _ = s.optional();
            let _ = s.group();
            &body[s.at..]
        } else {
            body
        };
        let rows = self.math_rows(body)?;
        let cells = |separator: &str, empty: &str| {
            rows.iter()
                .map(|row| {
                    row.iter()
                        .map(|c| if c.is_empty() { empty.to_string() } else { protect(c) })
                        .collect::<Vec<_>>()
                        .join(separator)
                })
                .collect::<Vec<_>>()
        };
        let matrix = |delimiter: &str| format!("mat({delimiter}{})", cells(", ", "#none").join("; "));
        Some(match base {
            "cases" | "dcases" | "rcases" => format!("cases({})", cells(" & ", "").join(", ")),
            "pmatrix" => matrix(""),
            "bmatrix" => matrix("delim: \"[\", "),
            "Bmatrix" => matrix("delim: \"{\", "),
            "vmatrix" => matrix("delim: \"|\", "),
            "Vmatrix" => matrix("delim: \"||\", "),
            "matrix" | "smallmatrix" | "array" => matrix("delim: #none, "),
            "aligned" | "split" | "gathered" | "alignedat" | "multlined" | "align" | "gather" => {
                rows.iter().map(|cells| cells.join(" & ")).collect::<Vec<_>>().join(" \\\n")
            }
            _ => return None,
        })
    }
}
