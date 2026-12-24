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

impl Reader {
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
        if properties.and_then(|properties| child(properties, "nor")).is_some() {
            return format!("\"{}\"", quote(&characters));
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
            at += 1;
            join(&mut out, &self.symbol(character));
        }
        out
    }

    /// A character that is neither a letter nor a digit.
    fn symbol(&self, character: char) -> String {
        let piece = match character {
            ' ' => " ",
            '\u{2009}' | '\u{200a}' => " thin ",
            '\u{205f}' => " med ",
            '\u{2004}' => " thick ",
            '\u{2003}' => " quad ",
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
    if symbol || "ϵϕϑϱϖϰ".contains(character) {
        return vec![character];
    }
    std::iter::once(character).nfkc().collect()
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
    let last = out.chars().last();
    let first = piece.chars().next();
    let ends_word = last.is_some_and(|c| c.is_alphanumeric() || c == '"' || c == ')' || c == '.');
    let starts_word = first.is_some_and(|c| c.is_alphanumeric() || c == '"');
    let digits = last.is_some_and(|c| c.is_ascii_digit()) && first.is_some_and(|c| c.is_ascii_digit());
    if ends_word && starts_word && !digits {
        out.push(' ');
    }
    out.push_str(piece);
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
    // A script on nothing (`s$^{-1}$` in Word): on an empty text.
    let base = if base.is_empty() { "\"\"" } else { base };
    let quoted =
        base.len() > 1 && base.starts_with('"') && base.ends_with('"') && !base[1..base.len() - 1].contains('"');
    let simple = base.chars().count() == 1 || base.chars().all(char::is_alphanumeric) || simple_call(base) || quoted;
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
        out.push_str(&format!(", b: {}", bottom.trim()));
    }
    if !top.trim().is_empty() {
        out.push_str(&format!(", t: {}", top.trim()));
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

/// A piece of Typst, or an empty text (`""`) when there is none: a function needs an
/// argument.
pub(super) fn or_empty(text: &str) -> String {
    if text.trim().is_empty() {
        String::from("\"\"")
    } else {
        text.trim().to_string()
    }
}

/// The content of a cell of a matrix, with the commas and semicolons that would end the
/// cell quoted.
pub(super) fn protect(cell: &str) -> String {
    let mut out = String::new();
    let (mut depth, mut quoted) = (0usize, false);
    for character in cell.chars() {
        match character {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth = depth.saturating_sub(1),
            ',' | ';' if !quoted && depth == 0 => {
                out.push_str(&format!("\"{character}\""));
                continue;
            }
            _ => {}
        }
        out.push(character);
    }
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
