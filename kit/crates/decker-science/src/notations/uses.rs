//! Where a formula uses the name of a notation.
//!
//! A formula is Typst math: `velocity * t`, or `norm(x)`. A name is used when it stands
//! alone as a word, not inside a longer one, not inside a string, and not as the field of
//! something else (`point.velocity`). A name with a prefix (`blq.thickness`) is used as
//! written.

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
    let bytes = source.as_bytes();
    let mut words = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'"' {
            at = end_of_string(bytes, at);
        } else if byte == b'\\' {
            at += 2;
        } else if byte.is_ascii_alphabetic() {
            let end = end_of_letters(bytes, at);
            // A word after a dot is the field of what comes before.
            let field = at > 0 && bytes[at - 1] == b'.';
            if !field {
                push_word(source, bytes, at, end, &mut words);
            }
            at = end;
        } else {
            at += 1;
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

/// The end of the run of ASCII letters that starts at `at`.
fn end_of_letters(bytes: &[u8], at: usize) -> usize {
    let mut end = at;
    while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
        end += 1;
    }
    end
}

/// Adds the word `start..end`, and the word with a prefix it begins when a dot and
/// letters follow. A word touching a digit (`x2`) or a letter beyond ASCII is not a name.
fn push_word(source: &str, bytes: &[u8], start: usize, end: usize, words: &mut Vec<FormulaWord>) {
    let touching = |index: usize| bytes.get(index).is_some_and(|b| b.is_ascii_digit() || *b >= 0x80 || *b == b'_');
    if (start > 0 && touching(start - 1)) || touching(end) {
        return;
    }
    if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_alphabetic) {
        let long_end = end_of_letters(bytes, end + 1);
        words.push(FormulaWord { start, end: long_end, text: source[start..long_end].to_string() });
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
