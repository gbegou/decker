//! The characters of a run of a formula, and how the pieces of Typst are put together.
//!
//! Word keeps the characters of a formula as they are shown (`sin x`, `𝑥`), with their style beside
//! them; Typst wants them as they are typed (`sin x` with a space, or `s i n`). This file makes
//! the guess: letters run together are a product, unless they are upright or the name of an
//! operator. The helpers at the end (`join`, `script`, `attach`) put pieces together with the
//! spaces and the brackets Typst needs, and no more.

use roxmltree::Node;
use unicode_normalization::UnicodeNormalization;

use super::structures::OPERATORS;
use super::{child, is, value, Reader, WORD};

impl Reader<'_> {
    /// The characters of a math run (`m:r`), as Typst: letters spaced, words of upright
    /// letters quoted, operators by name, in bold or another alphabet when the run says.
    pub(super) fn run(&mut self, node: Node<'_, '_>) -> String {
        let characters: String = node
            .children()
            .filter(|text| is(*text, "t") || text.has_tag_name((WORD, "t")))
            .filter_map(|text| text.text())
            .collect();
        let characters: String = characters.chars().flat_map(plain_letter).collect();
        if characters.is_empty() {
            return String::new();
        }
        let properties = child(node, "rPr");
        let is_text = properties.and_then(|properties| child(properties, "nor")).is_some();
        // A text of one ordinary space parts two texts; wider ones are spaces of the formula.
        let is_wide = |characters: &str| characters.trim().is_empty() && characters != " " && characters != "\u{a0}";
        if is_text && !is_wide(&characters) {
            return format!("\"{}\"", quote(&characters.replace('\u{a0}', " ")));
        }
        let form = value(properties, "sty").unwrap_or("");
        let written = self.characters(&characters, matches!(form, "p" | "b"));
        let written = match form {
            "b" | "bi" => format!("bold({})", or_empty(&written)),
            _ => written,
        };
        match value(properties, "scr") {
            Some("double-struck") => format!("bb({written})"),
            Some("script") => format!("cal({written})"),
            Some("fraktur") => format!("frak({written})"),
            Some("sans-serif") => format!("sans({written})"),
            Some("monospace") => format!("mono({written})"),
            _ => written,
        }
    }

    /// Characters of a run, `upright` when its letters are set upright.
    fn characters(&self, characters: &str, upright: bool) -> String {
        let characters: Vec<char> = characters.chars().collect();
        let mut out = String::new();
        let mut at = 0;
        while at < characters.len() {
            let character = characters[at];
            if character.is_alphabetic() {
                let start = at;
                while at < characters.len() && characters[at].is_alphabetic() {
                    at += 1;
                }
                let word: String = characters[start..at].iter().collect();
                join(&mut out, &letters(&word, upright));
                continue;
            }
            if character.is_ascii_digit() {
                let start = at;
                // A point between digits belongs to the number: `2.5`.
                let in_number = |at: usize| {
                    characters[at].is_ascii_digit()
                        || characters[at] == '.' && characters.get(at + 1).is_some_and(char::is_ascii_digit)
                };
                while at < characters.len() && in_number(at) {
                    at += 1;
                }
                let number: String = characters[start..at].iter().collect();
                join(&mut out, &number);
                continue;
            }
            if width(character) > 0.0 {
                let start = at;
                while at < characters.len() && width(characters[at]) > 0.0 {
                    at += 1;
                }
                out.push_str(&space(&characters[start..at]));
                continue;
            }
            at += 1;
            join(&mut out, &self.symbol(character));
        }
        out
    }

    /// A character that is neither a letter nor a digit.
    fn symbol(&self, character: char) -> String {
        let piece = match character {
            '&' if self.aligning => " & ",
            '"' => "\\\"",
            '\'' | '′' => "'",
            '{' => "\\{",
            '}' => "\\}",
            '−' | '-' => " - ",
            '∗' | '*' => " * ",
            '·' | '⋅' => " dot.c ",
            '×' => " times ",
            '…' => " dots ",
            '⋯' => " dots.c ",
            '\u{2061}' | '\u{2062}' | '\u{2063}' | '\u{200b}' => "",
            '(' | ')' | '[' | ']' | '|' | '!' | '.' => return character.to_string(),
            ',' | ';' | ':' => return format!("{character} "),
            // Characters Typst's math reads as markup, escaped.
            '_' | '^' | '/' | '\\' | '$' | '#' | '&' | '@' => return format!(" \\{character} "),
            // Operators and relations, spaced.
            other => return format!(" {other} "),
        };
        piece.to_string()
    }
}

/// A character of Word's mathematical alphabets (𝑥, 𝐮) as the plain letter (x, u), which NFKC,
/// Unicode's rule for characters that mean the same, gives. It would also turn into plain
/// letters symbols that mean something else in a formula: those are kept (ℓ is not l, ℝ is
/// not R, ϕ is not φ). ℎ is no such symbol: it is the italic h, which Unicode put there.
fn plain_letter(character: char) -> Vec<char> {
    let symbol = matches!(character, '\u{2100}'..='\u{214f}') && character != 'ℎ';
    if symbol || "ϵϕϑϱϖϰ".contains(character) || width(character) > 0.0 {
        return vec![character];
    }
    std::iter::once(character).nfkc().collect()
}

/// How wide a space is, in ems; 0 for what is no space.
fn width(character: char) -> f64 {
    match character {
        ' ' | '\u{a0}' | '\u{2005}' => 0.25,
        '\u{2000}' | '\u{2002}' => 0.5,
        '\u{2001}' | '\u{2003}' => 1.0,
        '\u{2004}' => 0.33,
        '\u{2006}' | '\u{2009}' | '\u{202f}' => 0.17,
        '\u{200a}' => 0.1,
        '\u{205f}' => 0.22,
        _ => 0.0,
    }
}

/// Spaces, as Typst names them. One that was typed between two signs says nothing: Office and Typst put their own.
/// Any other is there to be seen, such as those that part two formulas on a line.
fn space(spaces: &[char]) -> String {
    let name = match spaces {
        [' '] => return String::from(" "),
        ['\u{2009}' | '\u{200a}' | '\u{2006}' | '\u{202f}'] => String::from("thin"),
        ['\u{2004}'] => String::from("thick"),
        _ => {
            let width: f64 = spaces.iter().map(|space| width(*space)).sum();
            // More than a line of them is no wider.
            let ems = (width + 0.25).min(40.0) as usize;
            if ems > 0 {
                vec!["quad"; ems].join(" ")
            } else {
                vec!["med"; (width / 0.22).round().max(1.0) as usize].join(" ")
            }
        }
    };
    format!(" {name} ")
}

/// A word of letters: one letter as it is (upright when the run says), an operator by its
/// name, upright words quoted, and the letters of an italic word spaced, as each is a
/// variable.
fn letters(word: &str, upright: bool) -> String {
    if word.chars().count() == 1 {
        if upright && word.chars().all(|letter| letter.is_ascii_alphabetic()) {
            format!("upright({word})")
        } else {
            word.to_string()
        }
    } else if OPERATORS.contains(&word) {
        word.to_string()
    } else if upright {
        format!("\"{word}\"")
    } else {
        let spaced: Vec<String> = word.chars().map(String::from).collect();
        spaced.join(" ")
    }
}

/// Adds a piece to the Typst written so far, with a space where Typst would otherwise
/// read the two as one name (`x` then `y` is `x y`, not `xy`).
pub(super) fn join(out: &mut String, piece: &str) {
    if piece.is_empty() {
        return;
    }
    // Office puts the accented letters of a word in a run of their own, which it calls no longer upright: they end
    // the word before (`"calibr"`, then `é`).
    let accented = |letter: char| matches!(letter, 'À'..='ɏ') && letter.is_alphabetic();
    let end = piece.find(|letter| !accented(letter)).unwrap_or(piece.len());
    if end > 0 && out.ends_with('"') && !out.ends_with("\\\"") {
        out.insert_str(out.len() - 1, &piece[..end]);
        out.push_str(&piece[end..]);
        return;
    }
    let last = out.chars().last();
    let first = piece.chars().next();
    let ends_word = last.is_some_and(|c| c.is_alphanumeric() || c == '"' || c == ')' || c == '.');
    let starts_word = first.is_some_and(|c| c.is_alphanumeric() || c == '"');
    let digits = last.is_some_and(|c| c.is_ascii_digit()) && first.is_some_and(|c| c.is_ascii_digit());
    // What touches a script goes into it: `R_i(W)` is `R_(i(W))`.
    let grows = first.is_some_and(|c| c.is_alphanumeric() || "\"([.!".contains(c));
    if ends_word && starts_word && !digits || grows && ends_in_a_script(out) {
        out.push(' ');
    }
    out.push_str(piece);
}

/// Whether a formula ends in a subscript or a superscript: `x_i`, `x^(n + 1)`, `x_bold(u)`, `x_"in"`.
fn ends_in_a_script(text: &str) -> bool {
    let mut before = text;
    if let Some(inside) = text.strip_suffix('"') {
        before = inside.rfind('"').map_or("", |start| &inside[..start]);
    } else if text.ends_with(')') {
        let mut depth = 0;
        let open = text.char_indices().rev().find(|(_, character)| {
            depth += match character {
                ')' => 1,
                '(' => -1,
                _ => 0,
            };
            depth == 0
        });
        before = open.map_or("", |(at, _)| &text[..at]);
    }
    let base = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '.');
    let marked = base.strip_suffix(['_', '^']);
    // `\_` is a character, not a script.
    marked.is_some_and(|base| !base.ends_with('\\')) && (base.len() < text.len())
}

/// Where the last thing of a formula starts, after the last space that is in no parentheses.
fn last_piece(text: &str) -> usize {
    let (mut depth, mut quoted, mut escaped, mut last) = (0, false, false, 0);
    for (at, character) in text.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ' ' if depth == 0 => last = at + 1,
            _ => {}
        }
    }
    if depth == 0 && !quoted {
        last
    } else {
        0
    }
}

/// A script, in parentheses when it is more than one thing.
pub(super) fn script(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        String::from("()")
    } else if text.chars().count() == 1 || text.chars().all(|c| c.is_ascii_digit()) || simple_call(text) {
        text.to_string()
    } else {
        format!("({text})")
    }
}

/// Scripts on a base: `x_i^2`, or `attach(a + b, t: 2)` when the base is more than one
/// thing, since Typst would attach the scripts to its last one.
pub(super) fn attach(base: &str, bottom: &str, top: &str) -> String {
    let base = base.trim();
    // Office puts a script after all that is in its base (`a - b`), which is after the last thing in it: Typst would
    // put it lower or higher for the scripts the others have.
    let (before, last) = base.split_at(last_piece(base));
    if !before.is_empty() {
        return format!("{before}{}", attach(last, bottom, top));
    }
    // A script on nothing (`s$^{-1}$` in Word): on an empty text.
    let base = if base.is_empty() { "\"\"" } else { base };
    let quoted =
        base.len() > 1 && base.starts_with('"') && base.ends_with('"') && !base[1..base.len() - 1].contains('"');
    let simple = base.chars().count() == 1
        || base.chars().all(char::is_alphanumeric)
        || simple_call(base)
        || quoted
        || is_fenced(base);
    if simple {
        let mut out = base.to_string();
        if !bottom.trim().is_empty() {
            out.push_str(&format!("_{}", script(bottom)));
        }
        if !top.trim().is_empty() {
            out.push_str(&format!("^{}", script(top)));
        }
        return out;
    }
    let mut out = format!("attach({}", or_empty(base));
    if !bottom.trim().is_empty() {
        out.push_str(&format!(", b: {}", as_argument(bottom)));
    }
    if !top.trim().is_empty() {
        out.push_str(&format!(", t: {}", as_argument(top)));
    }
    out + ")"
}

/// Whether a text is one call or one group: `name(…)` or `(…)`, its last parenthesis
/// closing its first one.
fn simple_call(text: &str) -> bool {
    let Some(open) = text.find('(') else { return false };
    if !text[..open].chars().all(|c| c.is_alphanumeric() || c == '.') || !text.ends_with(')') {
        return false;
    }
    let mut depth = 0;
    for (at, character) in text.char_indices().skip_while(|(at, _)| *at < open) {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return at == text.len() - 1;
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether a text is one group between brackets: `[a + b]`.
fn is_fenced(text: &str) -> bool {
    text.starts_with('[') && text.ends_with(']') && text.matches('[').count() == 1 && last_piece(text) == 0
}

/// A piece of Typst, or an empty text (`""`) when there is none: a function needs an
/// argument.
pub(super) fn or_empty(text: &str) -> String {
    if text.trim().is_empty() {
        String::from("\"\"")
    } else {
        as_argument(text)
    }
}

/// A piece of Typst as an argument of a function: what would end the argument or name it is escaped (`f(x)\, g`).
/// A comma inside parentheses is theirs.
pub(crate) fn as_argument(text: &str) -> String {
    let text = text.trim();
    let mut out = String::with_capacity(text.len());
    // Where the parentheses that are open stand in what is written.
    let mut open: Vec<usize> = Vec::new();
    let (mut quoted, mut escaped) = (false, false);
    for character in text.chars() {
        if escaped || quoted && character != '"' {
            escaped = !escaped && character == '\\';
            out.push(character);
            continue;
        }
        match character {
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            '(' => open.push(out.len()),
            ')' if open.pop().is_none() => out.push('\\'),
            ',' | ';' if open.is_empty() => out.push('\\'),
            _ => {}
        }
        out.push(character);
    }
    for at in open.into_iter().rev() {
        out.insert(at, '\\');
    }
    // `f: x` names an argument.
    let name = out.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-').unwrap_or(0);
    if name > 0 && out[name..].trim_start().starts_with(':') {
        let colon = out.len() - out[name..].trim_start().len();
        out.insert(colon, '\\');
    }
    out
}

/// Puts each cell of a formula of several lines, aligned or not, into something: a function cannot hold more
/// than one.
pub(crate) fn in_each_cell(text: &str, put: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut cell = String::new();
    let flush = |cell: &mut String, out: &mut String, after: &str| {
        if !cell.trim().is_empty() {
            out.push_str(&put(cell.trim()));
        }
        cell.clear();
        out.push_str(after);
    };
    let (mut depth, mut quoted) = (0usize, false);
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth = depth.saturating_sub(1),
            '&' if !quoted && depth == 0 => {
                flush(&mut cell, &mut out, " & ");
                continue;
            }
            '\\' => {
                if !quoted && depth == 0 && characters.peek().is_some_and(|next| next.is_whitespace()) {
                    flush(&mut cell, &mut out, " \\\n");
                    continue;
                }
                cell.push(character);
                cell.extend(characters.next());
                continue;
            }
            _ => {}
        }
        cell.push(character);
    }
    flush(&mut cell, &mut out, "");
    out
}

/// Text made safe inside quotes.
pub(super) fn quote(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The spaces of a formula as a hand would write them: one between pieces, none at the
/// ends. A new line (between lines of a formula) is kept.
pub(super) fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for character in text.trim().chars() {
        if character == ' ' {
            space = true;
            continue;
        }
        if space && !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        space = false;
        out.push(character);
    }
    // A minus that starts a group is a sign: `-x`, `(-x)`.
    let mut out = out.replace("( - ", "(-").replace("(- ", "(-");
    if let Some(rest) = out.strip_prefix("- ") {
        out = format!("-{rest}");
    }
    // An upright d before a variable is the differential: `dif x`.
    out.replace("upright(d) ", "dif ")
}
