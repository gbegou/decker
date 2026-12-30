//! The pass over the texts: the inline Markdown of pandoc rewritten as decker reads it.
//!
//! The text is read character by character. Code in backticks is copied as it is; the
//! formulas go to `math.rs`; the rest is rewritten where pandoc and decker differ:
//!
//! - `_italic_` and `__bold__` are written with stars (decker reads only stars), when the
//!   underscores are not inside a word (`snake_case` stays);
//! - a note `[^id]` is replaced by `^[its text]`, a link `[text][id]` or `[id]` by
//!   `[text](target)`, from what the pass over the blocks took out;
//! - `<https://…>` is a link; `<em>`, `<strong>`, `<sup>`, `<sub>`, `<br>` are their
//!   Markdown; other HTML is kept as text, and reported;
//! - `\ref{x}` and `\eqref{x}` are cross-references, `\cite{x}` and its kin citations;
//!   another TeX command is kept as text, and reported;
//! - a line ended by two spaces ends with a backslash, decker's line break;
//! - a `$` that opens no formula takes a backslash, as decker would read it as one.

use std::collections::BTreeMap;

use decker_text::markdown::surely_cited;

use super::Importer;

/// The deepest notes are read inside one another.
const NOTE_DEPTH: usize = 4;

/// A text being rewritten.
pub(super) struct Scan {
    /// Its characters.
    pub chars: Vec<char>,
    /// Where the reading is.
    pub at: usize,
    /// What is written so far.
    pub out: String,
    /// The number of the line of the source the text starts on.
    first: usize,
    /// What is to be written when the reading comes to a place, and where it goes on
    /// after: the closing sign of an emphasis, the end of a link. They are found when the
    /// opening sign is read.
    ahead: BTreeMap<usize, (String, usize)>,
}

impl Scan {
    /// The number in the source of the line the reading is on.
    pub fn line(&self) -> usize {
        self.first + self.chars[..self.at.min(self.chars.len())].iter().filter(|c| **c == '\n').count()
    }

    /// The character at a place, if there is one.
    pub fn get(&self, at: usize) -> Option<char> {
        self.chars.get(at).copied()
    }

    /// The characters from `from` to `to`, as a string.
    pub fn slice(&self, from: usize, to: usize) -> String {
        self.chars[from.min(to)..to.min(self.chars.len())].iter().collect()
    }

    /// Whether the characters at `at` are those of `text`.
    pub fn starts_with(&self, at: usize, text: &str) -> bool {
        text.chars().enumerate().all(|(offset, c)| self.get(at + offset) == Some(c))
    }

    /// The place of the first `text` from `from`, if any.
    pub fn find(&self, from: usize, text: &str) -> Option<usize> {
        (from..self.chars.len()).find(|at| self.starts_with(*at, text))
    }

    /// Writes characters as they are and goes on at `next`.
    fn copy(&mut self, text: &str, next: usize) {
        self.out.push_str(text);
        self.at = next;
    }

    /// The end of the code in backticks that starts at `at`, if it is closed.
    fn code_end(&self, at: usize) -> Option<usize> {
        let ticks = self.run(at, '`');
        let mut close = at + ticks;
        while close < self.chars.len() {
            if self.chars[close] == '`' {
                let length = self.run(close, '`');
                if length == ticks {
                    return Some(close + ticks);
                }
                close += length;
            } else {
                close += 1;
            }
        }
        None
    }

    /// How many times `sign` is repeated from `at`.
    fn run(&self, at: usize, sign: char) -> usize {
        self.chars[at.min(self.chars.len())..].iter().take_while(|c| **c == sign).count()
    }
}

/// A cross-reference as the pandoc export writes those decker says otherwise, and the place after it: the
/// number alone, `[-@fig:tank]`, and a link to what pandoc-crossref does not number,
/// `[Theorem 1](#thm:stokes)`. `closed` is the bracket that ends `inner`.
fn crossref(scan: &Scan, inner: &str, closed: usize) -> Option<(String, usize)> {
    if let Some(label) = inner.strip_prefix("-@") {
        let known = ["fig:", "tbl:", "tab:", "lst:", "eq:", "sec:"].iter().any(|start| label.starts_with(start));
        return (known && !label.contains([',', ';', ' '])).then(|| (inner.to_string(), closed + 1));
    }
    if scan.get(closed + 1) != Some('(') || scan.get(closed + 2) != Some('#') {
        return None;
    }
    let end = scan.find(closed, ")")?;
    let label = scan.slice(closed + 3, end);
    let words: Vec<&str> = inner.split_whitespace().collect();
    let number = words.last()?;
    // "1", "2.1", "A.3", "B".
    let is_number = |part: &str| {
        let letter = part.len() == 1 && part.chars().all(|c| c.is_ascii_uppercase());
        letter || (!part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    };
    if !label.contains(':') || label.contains(' ') || words.len() > 2 || !number.split('.').all(is_number) {
        return None;
    }
    let alone = if words.len() == 1 { "-" } else { "" };
    Some((format!("{alone}@{label}"), end + 1))
}

impl Importer<'_> {
    /// Rewrites a text of pandoc Markdown (several lines, with no empty line among them),
    /// whose first line is line `number` of the source.
    pub(super) fn inline(&mut self, source: &str, number: usize) -> String {
        let mut scan =
            Scan { chars: source.chars().collect(), at: 0, out: String::new(), first: number, ahead: BTreeMap::new() };
        while scan.at < scan.chars.len() {
            if let Some((text, next)) = scan.ahead.remove(&scan.at) {
                scan.copy(&text, next);
                continue;
            }
            self.step(&mut scan);
        }
        scan.out
    }

    /// Reads what starts at the place of the reading.
    fn step(&mut self, scan: &mut Scan) {
        let at = scan.at;
        match scan.chars[at] {
            '\\' => self.backslash(scan),
            '`' => match scan.code_end(at) {
                Some(end) => scan.copy(&scan.slice(at, end), end),
                None => scan.copy(&"`".repeat(scan.run(at, '`')), at + scan.run(at, '`')),
            },
            '$' => self.dollar(scan),
            '_' => underscores(scan),
            '[' => self.bracket(scan),
            '<' => self.angle(scan),
            '\n' if scan.out.ends_with("  ") => {
                // Two spaces at the end of a line: a line break.
                let kept = scan.out.trim_end_matches(' ').len();
                scan.out.truncate(kept);
                scan.copy("\\\n", at + 1);
            }
            c => scan.copy(&c.to_string(), at + 1),
        }
    }

    /// A backslash: a formula (`\(`, `\[`), a TeX command, or a character it makes
    /// ordinary, which is kept with it.
    fn backslash(&mut self, scan: &mut Scan) {
        let at = scan.at;
        match scan.get(at + 1) {
            Some('(') => self.delimited(scan, "\\)", false),
            Some('[') => self.delimited(scan, "\\]", true),
            Some(c) if c.is_ascii_alphabetic() => self.command(scan),
            Some(c) => scan.copy(&format!("\\{c}"), at + 2),
            None => scan.copy("\\", at + 1),
        }
    }

    /// A TeX command in the text: a formula environment, a reference, a citation, or one
    /// that is kept as text.
    fn command(&mut self, scan: &mut Scan) {
        let at = scan.at;
        let length = scan.chars[at + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
        let name = scan.slice(at + 1, at + 1 + length);
        let after = at + 1 + length;
        let argument = (scan.get(after) == Some('{')).then(|| scan.find(after, "}")).flatten();
        let keys = argument.map(|close| scan.slice(after + 1, close));
        let next = argument.map_or(after, |close| close + 1);
        let keys: Vec<String> = keys
            .unwrap_or_default()
            .split(',')
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
            .collect();
        let cited = |keys: &[String]| keys.iter().map(|key| format!("@{key}")).collect::<Vec<_>>();
        // A key such as `eq:0` would be read as a label.
        let entries = |keys: &[String]| keys.iter().map(|key| surely_cited(format!("@{key}"), key)).collect::<Vec<_>>();
        match name.as_str() {
            "begin" if self.environment(scan, keys.first().map_or("", String::as_str)) => {}
            "eqref" if keys.len() == 1 => scan.copy(&format!("[@{}]{{.parens}}", keys[0]), next),
            "ref" | "eqref" | "autoref" | "cref" | "Cref" if !keys.is_empty() => {
                scan.copy(&cited(&keys).join(", "), next);
            }
            "cite" | "citep" | "parencite" | "autocite" if !keys.is_empty() => {
                let written = format!("[{}]", cited(&keys).join("; "));
                scan.copy(&if keys.len() == 1 { surely_cited(written, &keys[0]) } else { written }, next);
            }
            "citet" | "textcite" if !keys.is_empty() => scan.copy(&entries(&keys).join(", "), next),
            _ => {
                let message = format!("The TeX command \\{name} is kept as text.");
                self.report_once(&format!("command {name}"), "pandoc.tex-command", scan.line(), message);
                scan.copy(&format!("\\{name}"), after);
            }
        }
    }

    /// An opening bracket: a note written apart (`[^id]`), a link whose target is written
    /// apart (`[text][id]`, `[id]`), or a bracket decker reads as pandoc does.
    fn bracket(&mut self, scan: &mut Scan) {
        let at = scan.at;
        if scan.get(at + 1) == Some('^') {
            if let Some(close) = scan.find(at, "]") {
                let id = scan.slice(at + 2, close);
                self.note(scan, &id, close + 1);
                return;
            }
        }
        let Some(close) = closing_bracket(scan, at) else {
            scan.copy("[", at + 1);
            return;
        };
        let inner = scan.slice(at + 1, close);
        if let Some((reference, next)) = crossref(scan, &inner, close) {
            return scan.copy(&reference, next);
        }
        let (id, end) = match scan.get(close + 1) {
            Some('(' | '{') => (None, close + 1),
            Some('[') => match closing_bracket(scan, close + 1) {
                Some(end) => {
                    let id = scan.slice(close + 2, end);
                    (Some(if id.is_empty() { inner.clone() } else { id }), end + 1)
                }
                None => (None, close + 1),
            },
            _ if !inner.starts_with('@') && !inner.starts_with("-@") => (Some(inner.clone()), close + 1),
            _ => (None, close + 1),
        };
        match id.and_then(|id| self.links.get(&id.to_lowercase())) {
            Some(target) => {
                scan.ahead.insert(close, (format!("]({target})"), end));
                scan.copy("[", at + 1);
            }
            None => scan.copy("[", at + 1),
        }
    }

    /// The note `[^id]`, replaced by its text; `next` is the place after it.
    fn note(&mut self, scan: &mut Scan, id: &str, next: usize) {
        let found = self.notes.get(id).map(|note| (note.text.clone(), note.number));
        match found {
            Some((text, number)) if self.depth < NOTE_DEPTH => {
                self.depth += 1;
                let rewritten = self.inline(&text, number);
                self.depth -= 1;
                scan.copy(&format!("^[{}]", rewritten.replace('\n', " ")), next);
            }
            _ => {
                let message = format!("The footnote [^{id}] has no text: the mark was kept as text.");
                self.report_once(&format!("note {id}"), "pandoc.note", scan.line(), message);
                scan.copy(&scan.slice(scan.at, next), next);
            }
        }
    }

    /// An opening angle bracket: a comment, a link, HTML, or the character.
    fn angle(&mut self, scan: &mut Scan) {
        let at = scan.at;
        if scan.starts_with(at, "<!--") {
            let end = scan.find(at, "-->").map_or(scan.chars.len(), |end| end + 3);
            self.mention("comment", "pandoc.comment", scan.line(), "HTML comments were left out.".into());
            scan.at = end;
            return;
        }
        let Some(close) = scan.find(at, ">") else { return scan.copy("<", at + 1) };
        let inside = scan.slice(at + 1, close);
        if inside.contains(char::is_whitespace) && !inside.starts_with(char::is_alphabetic) {
            return scan.copy("<", at + 1);
        }
        let schemes = ["http://", "https://", "ftp://", "mailto:"];
        if schemes.iter().any(|scheme| inside.starts_with(scheme)) && !inside.contains(' ') {
            return scan.copy(&format!("[{inside}]({inside})"), close + 1);
        }
        if inside.contains('@') && !inside.contains(' ') && !inside.starts_with('@') {
            return scan.copy(&format!("[{inside}](mailto:{inside})"), close + 1);
        }
        let name: String = inside.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect();
        if name.is_empty() {
            return scan.copy("<", at + 1);
        }
        let markdown = match name.to_lowercase().as_str() {
            "br" => "<br>",
            "em" | "i" => "*",
            "strong" | "b" => "**",
            "sup" => "^",
            "sub" => "~",
            _ => {
                let message = format!("The HTML tag <{name}> is kept as text: decker does not read HTML.");
                self.report_once(&format!("html {name}"), "pandoc.html", scan.line(), message);
                return scan.copy("<", at + 1);
            }
        };
        scan.copy(markdown, close + 1);
    }
}

/// Underscores: an emphasis when they open one that closes further on, written with
/// stars; otherwise the characters.
fn underscores(scan: &mut Scan) {
    let at = scan.at;
    let count = scan.run(at, '_');
    let after = at + count;
    let inside_word = at > 0 && scan.chars[at - 1].is_alphanumeric();
    let opens = count <= 3 && !inside_word && scan.get(after).is_some_and(|c| !c.is_whitespace());
    let close = if opens { closing_underscores(scan, after, count) } else { None };
    match close {
        Some(close) => {
            let stars = "*".repeat(count);
            scan.ahead.insert(close, (stars.clone(), close + count));
            scan.copy(&stars, after);
        }
        None => scan.copy(&"_".repeat(count), after),
    }
}

/// The place of the underscores that close an emphasis of `count` of them, looked for
/// from `from`: as many, after a character that is not a space, and not followed by a
/// letter or a digit. Code in backticks is stepped over.
fn closing_underscores(scan: &Scan, from: usize, count: usize) -> Option<usize> {
    let mut at = from;
    while at < scan.chars.len() {
        match scan.chars[at] {
            '\\' => at += 2,
            '`' => at = scan.code_end(at).unwrap_or(at + 1),
            '_' => {
                let length = scan.run(at, '_');
                let after_word = !scan.chars[at - 1].is_whitespace();
                let free = scan.get(at + length).is_none_or(|c| !c.is_alphanumeric());
                if length == count && after_word && free {
                    return Some(at);
                }
                at += length;
            }
            _ => at += 1,
        }
    }
    None
}

/// The bracket that closes the one at `at`: brackets in between count in pairs, those
/// after a backslash or in code do not count, nor do those in the attributes of a span or
/// the address of a link in between (`[a]{author="Ana [Lab"}`).
fn closing_bracket(scan: &Scan, at: usize) -> Option<usize> {
    let mut depth = 0;
    let mut index = at;
    while index < scan.chars.len() {
        match scan.chars[index] {
            '\\' => index += 1,
            '`' => index = scan.code_end(index).map_or(index, |end| end - 1),
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
                index = after_bracket(scan, index + 1).unwrap_or(index);
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// The end of the attributes or the address that starts at `at`, right after a closing bracket; `None` when
/// there is neither, or it is not closed.
fn after_bracket(scan: &Scan, at: usize) -> Option<usize> {
    let opener = scan.get(at)?;
    let is_address = opener == '(';
    if !is_address && opener != '{' {
        return None;
    }
    let (mut depth, mut in_quotes, mut index) = (0, false, at);
    while let Some(c) = scan.get(index) {
        match c {
            '\\' => index += 1,
            '"' if !is_address => in_quotes = !in_quotes,
            '(' if is_address => depth += 1,
            ')' if is_address => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            '}' if !is_address && !in_quotes => return Some(index),
            _ => {}
        }
        index += 1;
    }
    None
}
