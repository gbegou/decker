//! Where a formula uses the name of a notation.
//!
//! A formula is Typst math: `velocity * t`, or `norm(x)`. A name is used when it stands
//! alone as a word, not inside a longer one, not inside a string, and not as the field of
//! something else (`point.velocity`). An index or an exponent is not part of the word:
//! `period_0` and `x_period` use `period`. A name with a prefix (`blq.thickness`) is used
//! as written.
//!
//! The words are cut where Typst cuts them (its `is_math_id_start` and
//! `is_math_id_continue`): a name missed here would stay behind when the notation is
//! renamed, and the formula would stop working.

/// A word of a formula that may be the name of a notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaWord {
    /// Where the word starts in the formula, in bytes.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// The word: letters, or two words of letters joined by a dot (`blq.thickness`).
    pub text: String,
}

/// The words of a formula that stand alone: each run of letters, and each two runs joined
/// by a dot (`a.b` gives `a.b` and `a`). Strings and escaped characters are skipped.
///
/// ```
/// use decker_science::notations::formula_words;
///
/// let words: Vec<String> = formula_words("velocity * t + \"speed\" + p.speed").into_iter().map(|w| w.text).collect();
/// assert_eq!(words, ["velocity", "t", "p.speed", "p"]);
/// ```
pub fn formula_words(source: &str) -> Vec<FormulaWord> {
    let mut words = Vec::new();
    let mut at = 0;
    // Where the last word ended: a word after a dot that touches it is its field.
    let mut last_end = None;
    while let Some(first) = source[at..].chars().next() {
        if first == '"' {
            at = end_of_string(source.as_bytes(), at).min(source.len());
        } else if first == '\\' {
            // The backslash and the character it makes ordinary, however long that one is.
            at += 1 + source[at + 1..].chars().next().map_or(0, char::len_utf8);
        } else if first.is_alphabetic() {
            // After `#` the word is code, where `_` and `-` are letters of a name.
            let code = source[..at].ends_with('#');
            let end = end_of_word(source, at, code);
            let field = at > 0 && source[..at].ends_with('.') && last_end == Some(at - 1);
            if !field {
                push_word(source, at, end, code, &mut words);
            }
            at = end;
            last_end = Some(end);
        } else {
            at += first.len_utf8();
        }
    }
    words
}

/// The end of the string that starts at `at` (a double quote): after its closing quote.
fn end_of_string(bytes: &[u8], at: usize) -> usize {
    let mut index = at + 1;
    while index < bytes.len() && bytes[index] != b'"' {
        index += if bytes[index] == b'\\' { 2 } else { 1 };
    }
    index + 1
}

/// The end of the word that starts at `start`: its letters and digits (`x2` is one word,
/// not a use of `x`), and in code its underscores and hyphens too.
fn end_of_word(source: &str, start: usize, code: bool) -> usize {
    let inside = |c: char| c.is_alphanumeric() || (code && (c == '_' || c == '-'));
    source[start..].find(|c: char| !inside(c)).map_or(source.len(), |length| start + length)
}

/// Adds the word `start..end`, and the word with a prefix it begins when a dot and a word
/// follow. A name is made of ASCII letters: a word with anything else in it is not one.
fn push_word(source: &str, start: usize, end: usize, code: bool, words: &mut Vec<FormulaWord>) {
    let is_name = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic());
    if !is_name(&source[start..end]) {
        return;
    }
    if source[end..].starts_with('.') {
        let long_end = end_of_word(source, end + 1, code);
        if is_name(&source[end + 1..long_end]) {
            words.push(FormulaWord { start, end: long_end, text: source[start..long_end].to_string() });
        }
    }
    words.push(FormulaWord { start, end, text: source[start..end].to_string() });
}

/// The formula with each use of the notation `from` written `to`; `None` when it is not
/// used.
///
/// ```
/// use decker_science::notations::rename_in_formula;
///
/// assert_eq!(rename_in_formula("velocity * t", "velocity", "speed").as_deref(), Some("speed * t"));
/// assert_eq!(rename_in_formula("velocity_0^2", "velocity", "speed").as_deref(), Some("speed_0^2"));
/// assert_eq!(rename_in_formula("\"velocity\" + a", "velocity", "speed"), None);
/// ```
pub fn rename_in_formula(source: &str, from: &str, to: &str) -> Option<String> {
    let mut out = String::new();
    let mut last = 0;
    for word in formula_words(source).into_iter().filter(|word| word.text == from) {
        // A word that begins inside the one just replaced is the same use.
        if word.start < last {
            continue;
        }
        out.push_str(&source[last..word.start]);
        out.push_str(to);
        last = word.end;
    }
    if last == 0 {
        return None;
    }
    out.push_str(&source[last..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The formula with `period` renamed to `duration`, itself when nothing uses it.
    fn renamed(source: &str) -> String {
        rename_in_formula(source, "period", "duration").unwrap_or_else(|| source.to_string())
    }

    #[test]
    fn a_name_beside_an_index_an_exponent_or_a_number_is_a_use() {
        for (before, after) in [
            ("period_0", "duration_0"),
            ("x_period^period", "x_duration^duration"),
            ("2period + 1", "2duration + 1"),
            ("sum_(period)...period", "sum_(duration)...duration"),
            ("#period x_#period", "#duration x_#duration"),
            ("period.alt", "duration.alt"),
            ("\\é period", "\\é duration"),
        ] {
            assert_eq!(renamed(before), after);
        }
    }

    #[test]
    fn a_name_inside_something_else_is_not_a_use() {
        for source in [
            "period2",
            "periodé",
            "éperiod",
            "x.period",
            "\"period_0\"",
            "#period_0",
            "#my-period",
            "periods",
            "\"open period",
        ] {
            assert_eq!(renamed(source), source);
        }
    }
}
