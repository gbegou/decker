//! The Typst being written: a formula is a list of [`Item`]s (a letter, a symbol, a call
//! with its scripts…), joined with the spaces Typst needs, and the small tests on a piece
//! of Typst that the conversion needs: is it one unit that a script can follow, does it
//! need parentheses to be a fraction's numerator?
//!
//! Spaces matter in Typst math source more than in LaTeX: `ab` is one name (and an
//! unknown one) where `a b` is two letters, and `sin(x)` calls `sin` where `sin (x)`
//! does not. So the items are kept apart until the end, and [`join`] decides between
//! them.

/// What an item is, for the spaces around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A letter, a number, a name, a call, a text: spaces on both sides.
    Atom,
    /// `(`, `[`, `{`: no space after.
    Opening,
    /// `)`, `]`, `}`: no space before.
    Closing,
    /// `,` and `;`: no space before.
    Punctuation,
    /// `.`: no space before, unless after a letter (`alpha.` would read as a modifier).
    Period,
    /// A line break, `\`, which ends its line.
    LineBreak,
}

/// One piece of the formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    /// The Typst.
    pub(super) text: String,
    /// What it is, for the spaces.
    pub(super) kind: Kind,
    /// The Typst to use instead when a script is attached to it, if it is not
    /// [`text`](Item::text): a fraction `a/b` takes scripts as `frac(a, b)`.
    pub(super) base: Option<String>,
}

impl Item {
    /// An item of a kind.
    pub(super) fn new(text: impl Into<String>, kind: Kind) -> Item {
        Item { text: text.into(), kind, base: None }
    }

    /// An atom: a letter, a name, a call.
    pub(super) fn atom(text: impl Into<String>) -> Item {
        Item::new(text, Kind::Atom)
    }

    /// Attaches a script (`^2`, `_(i+1)`, already written with its sign) to the item.
    pub(super) fn attach(&mut self, script: &str) {
        if let Some(base) = self.base.take() {
            self.text = base;
        }
        if self.text.is_empty() {
            // A script with nothing before it (`{}^{14}C`) needs something to hang on.
            self.text = "\"\"".into();
        } else if self.kind == Kind::Closing {
            // `(a + b)^2`: Typst puts the script on the whole pair, as tall as it is.
            self.text.push_str(script);
            return;
        } else if !is_attachable(&self.text) {
            // `attach` with its base alone is the base, as one unit a script can follow.
            self.text = format!("attach({})", argument(&self.text));
        }
        self.text.push_str(script);
        self.kind = Kind::Atom;
    }
}

/// The items written one after the other, with a space where Typst needs one or where
/// it reads better.
pub(super) fn join(items: &[Item]) -> String {
    let mut out = String::new();
    let mut previous: Option<&Item> = None;
    for item in items.iter().filter(|item| !item.text.is_empty()) {
        if previous.is_some_and(|previous| needs_space(previous, item)) {
            out.push(' ');
        }
        out.push_str(&item.text);
        if item.kind == Kind::LineBreak {
            out.push('\n');
        }
        previous = Some(item);
    }
    out
}

/// Whether a space goes between two items.
fn needs_space(previous: &Item, next: &Item) -> bool {
    match (previous.kind, next.kind) {
        (Kind::LineBreak | Kind::Opening, _) | (_, Kind::Closing | Kind::Punctuation) => false,
        // Typst draws a space of the source beside a bar or a text, and LaTeX never does:
        // `|x|`, not `| x |`; `upright("Out")(x)`.
        _ if touches(previous, next) => false,
        (_, Kind::Period) => previous.text.ends_with(|c: char| c.is_ascii_alphabetic()),
        // `f(x)` and `)(`, but `sin (x)`: a name before a parenthesis would be called.
        (Kind::Closing, Kind::Opening) => previous.text.len() > 1,
        (_, Kind::Opening) => !is_one_character(previous.text.trim_end_matches('\'')),
        // `2x` and `2x^2`, but `x y` and `2 alpha`.
        _ => !(is_number(&previous.text) && starts_with_one_letter(&next.text)),
    }
}

/// Whether two items are written without a space because one is a bar, or a text before a
/// parenthesis. A bar keeps its space beside a sign (`= |x|`), where Typst draws none, and
/// where the two would be read as another sign (`||`, `|->`).
fn touches(previous: &Item, next: &Item) -> bool {
    let (before, after) = (previous.text.as_str(), next.text.as_str());
    let bar = |text: &str| matches!(text, "|" | "||");
    // A bar, or two, with a script or not.
    let closing = |text: &str| {
        let rest = text.trim_start_matches('|');
        rest.len() < text.len() && (rest.is_empty() || rest.starts_with(['^', '_', '\'']))
    };
    if next.kind == Kind::Opening && (before.ends_with('"') || before.ends_with("\")")) {
        return true;
    }
    let thing = |c: char| c.is_alphanumeric() || matches!(c, '(' | ')' | '\'' | '"');
    (bar(before) && (after == "-" || after.starts_with(thing))) || (closing(after) && before.ends_with(thing))
}

/// Whether the text is one letter or one digit.
fn is_one_character(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(char::is_alphanumeric) && characters.next().is_none()
}

/// Whether the text is a number: digits, with a decimal point between digits.
pub(super) fn is_number(text: &str) -> bool {
    let mut parts = text.split('.');
    let digits =
        |part: Option<&str>| part.is_some_and(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    digits(parts.next()) && parts.next().is_none_or(|part| digits(Some(part))) && parts.next().is_none()
}

/// Whether the text starts with one ASCII letter, not followed by another letter or a
/// digit (which would make a name).
fn starts_with_one_letter(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && characters.next().is_none_or(|c| !c.is_ascii_alphanumeric() && c != '.')
}

/// Whether the text is one unit that a script can follow without parentheses: a
/// character, a number, a name (`alpha`, `arrow.r`), a shorthand, a text in quotes, or a
/// call (`hat(x)`). A parenthesized group is not one: Typst drops the parentheses of a
/// script.
pub(super) fn is_single(text: &str) -> bool {
    !text.starts_with('(') && unit_end(text, 0) == Some(text.len())
}

/// Whether a script can be attached to the text as it is: one unit, perhaps with primes
/// and scripts already.
pub(super) fn is_attachable(text: &str) -> bool {
    let Some(mut at) = unit_end(text, 0) else { return false };
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with('\'') {
            at += 1;
        } else if rest.starts_with(['^', '_']) {
            match unit_end(text, at + 1) {
                Some(end) => at = end,
                None => return false,
            }
        } else {
            return false;
        }
    }
    true
}

/// Whether the text can be the numerator or the denominator of `a/b` as it is: one unit
/// with its scripts, but not a group in parentheses, which Typst would drop.
pub(super) fn is_operand(text: &str) -> bool {
    !text.starts_with('(') && is_attachable(text)
}

/// Where the unit starting at `start` ends; `None` when none starts there.
fn unit_end(text: &str, start: usize) -> Option<usize> {
    let rest = text.get(start..)?;
    let first = rest.chars().next()?;
    let end = if first == '"' {
        string_end(rest)?
    } else if first == '(' {
        group_end(rest)?
    } else if first.is_ascii_digit() {
        let length = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let number = rest[..length].trim_end_matches('.');
        number.len()
    } else if first.is_ascii_alphabetic() {
        let name = rest.find(|c: char| !c.is_ascii_alphabetic() && c != '.').unwrap_or(rest.len());
        let name = rest[..name].trim_end_matches('.').len();
        // A name of two letters or more followed by a parenthesis is a call.
        match rest[name..].starts_with('(') && name > 1 {
            true => name + group_end(&rest[name..])?,
            false => name,
        }
    } else if first == '\\' {
        // An escaped character: `\#`.
        1 + rest[1..].chars().next()?.len_utf8()
    } else if "()[]{},;&#$^_/'".contains(first) || first.is_whitespace() {
        return None;
    } else {
        // A symbol, or a shorthand of symbols (`->`, `<=`).
        rest.find(|c: char| c.is_alphanumeric() || c.is_whitespace() || "()[]{},;&\"#$^_'\\".contains(c))
            .unwrap_or(rest.len())
    };
    Some(start + end)
}

/// The length of the text in quotes at the start of `text`, quotes included.
fn string_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(index + 1),
            _ => {}
        }
    }
    None
}

/// The length of the group in parentheses at the start of `text`, both included.
fn group_end(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut chars = text.char_indices();
    while let Some((index, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => {
                let end = string_end(&text[index..])?;
                // Skips the text in quotes, its closing quote included.
                while chars.next().is_some_and(|(at, _)| at < index + end - 1) {}
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return (c == ')').then_some(index + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// A text in quotes, as Typst writes it.
pub(super) fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Typst to be put in the parentheses of a call (`frac(…)`) or of a group (`x^(…)`):
/// its unmatched delimiters escaped, so that they close nothing outside, and its commas
/// and semicolons at the top level written as texts, so that they separate no
/// arguments.
pub(super) fn argument(text: &str) -> String {
    let text = escape_unmatched(text);
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    let mut chars = text.chars();
    let mut string = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(chars.next());
                continue;
            }
            '"' => string = !string,
            '(' | '[' | '{' if !string => depth += 1,
            ')' | ']' | '}' if !string => depth = depth.saturating_sub(1),
            ',' | ';' if !string && depth == 0 => {
                out.push('"');
                out.push(c);
                out.push('"');
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// Typst with its unmatched brackets escaped: a half-open interval `(0, 1]` is two
/// characters, not a group Typst would pair, and a lone `)` closes no call. A bracket
/// after a name (`f(x)`, `sqrt(x)`) opens a call, closed only by its own `)`.
pub(super) fn escape_unmatched(typst: &str) -> String {
    let chars: Vec<char> = typst.chars().collect();
    let mut escaped = vec![false; chars.len()];
    // The open brackets: their index, and whether they open a call.
    let mut open: Vec<(usize, bool)> = Vec::new();
    let mut string = false;
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        match c {
            '\\' => index += 1,
            '"' => string = !string,
            _ if string => {}
            '(' | '[' | '{' => {
                let call = c == '(' && index > 0 && (chars[index - 1].is_alphanumeric() || chars[index - 1] == '.');
                open.push((index, call));
            }
            ')' | ']' | '}' => {
                let pair = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                match open.last().copied() {
                    Some((at, _)) if chars[at] == pair => {
                        open.pop();
                    }
                    Some((at, false)) => {
                        escaped[at] = true;
                        escaped[index] = true;
                        open.pop();
                    }
                    _ => escaped[index] = true,
                }
            }
            _ => {}
        }
        index += 1;
    }
    for (at, _) in open {
        escaped[at] = true;
    }
    let mut out = String::with_capacity(typst.len() + 4);
    for (c, escape) in chars.into_iter().zip(escaped) {
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
