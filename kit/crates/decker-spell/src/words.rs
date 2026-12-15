//! Cutting a text into the words to check.
//!
//! Only rules that depend on the characters alone are here: which stretches are not words
//! of the language (web addresses, `@references`, names with digits, acronyms, single
//! letters). What the text means (a formula, code, a passage with no language) is the
//! caller's: it hands over the text with such places replaced by a character that is not a
//! letter, for instance a space.

use std::ops::Range;

/// The words of `text` that are worth checking, as ranges of characters (not bytes), in
/// the order of the text.
///
/// A word is a run of letters with apostrophes inside (`l'eau`, `tank's`); each side of a
/// hyphen is a word of its own. Left out: web addresses, `@names` and the address of a
/// `[label](address)` link, words stuck to digits or to `_`, `\`, `/` or `@` (names, units,
/// codes, file names), words in capitals (acronyms), words with a capital inside that do
/// not start with one (`iPhone`), and single letters.
///
/// ```
/// let text = "The tank's DNS at https://x.org and 2D waves";
/// let words = decker_spell::words(text);
/// let found: Vec<String> = words.iter().map(|r| text.chars().skip(r.start).take(r.len()).collect()).collect();
/// assert_eq!(found, ["The", "tank's", "at", "and", "waves"]);
/// ```
pub fn words(text: &str) -> Vec<Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        at = match chars[at] {
            '@' => skip_while(&chars, at + 1, |c| c.is_alphanumeric() || ":-_./".contains(c)),
            ']' if chars.get(at + 1) == Some(&'(') => skip_while(&chars, at, |c| c != ')' && !c.is_whitespace()),
            _ if starts_address(&chars, at) => skip_while(&chars, at, |c| !c.is_whitespace()),
            c if c.is_alphabetic() => read_word(&chars, at, &mut found),
            _ => at + 1,
        };
    }
    found
}

/// The first place at or after `from` where `keep` stops holding.
fn skip_while(chars: &[char], from: usize, keep: impl Fn(char) -> bool) -> usize {
    // A closure (`keep`) is a small function written in place, here the test to apply to
    // each character; `impl Fn(char) -> bool` accepts any closure of that shape.
    let mut at = from;
    while at < chars.len() && keep(chars[at]) {
        at += 1;
    }
    at
}

/// Whether a web address starts at `at`.
fn starts_address(chars: &[char], at: usize) -> bool {
    let rest: String = chars[at..chars.len().min(at + 8)].iter().collect();
    rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with("www.")
}

/// Reads the word that starts at `start`, adds it to `found` if it is to be checked, and
/// gives the place after what was read.
fn read_word(chars: &[char], start: usize, found: &mut Vec<Range<usize>>) -> usize {
    let apostrophe = |c: char| c == '\'' || c == '\u{2019}';
    let mut end = start;
    while end < chars.len()
        && (chars[end].is_alphabetic()
            || (apostrophe(chars[end]) && end > start && chars.get(end + 1).is_some_and(|c| c.is_alphabetic())))
    {
        end += 1;
    }
    // Stuck to digits, `@`, `_`, `\` or `/`: a name, a unit, a code. A dotted run
    // (`e.g`, `file.txt`) is skipped whole.
    let stuck = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_digit() || "@_\\/".contains(*c));
    let before = start.checked_sub(1).and_then(|at| chars.get(at));
    let after = chars.get(end);
    let dotted = after == Some(&'.') && chars.get(end + 1).is_some_and(|c| c.is_alphanumeric());
    if stuck(before) || stuck(after) || dotted {
        return skip_while(chars, end, |c| c.is_alphanumeric() || "._-@/\\".contains(c));
    }
    if is_worth_checking(&chars[start..end]) {
        found.push(start..end);
    }
    end
}

/// Whether a word is to be checked: two letters or more, not all capitals, and not
/// a capital inside a word that does not start with one (`iPhone`, `pH`).
fn is_worth_checking(word: &[char]) -> bool {
    let letters = word.iter().filter(|c| c.is_alphabetic()).count();
    let capitals = word.iter().filter(|c| c.is_uppercase()).count();
    let starts_with_capital = word.first().is_some_and(|c| c.is_uppercase());
    letters >= 2 && capitals != letters && (capitals == 0 || starts_with_capital)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words found in a text, as strings.
    fn list(text: &str) -> Vec<String> {
        words(text).iter().map(|range| text.chars().skip(range.start).take(range.len()).collect()).collect()
    }

    #[test]
    fn names_numbers_and_acronyms_are_left_alone() {
        assert_eq!(
            list("The tank's waves, see @fig:tank and https://x.org/a-b."),
            ["The", "tank's", "waves", "see", "and"]
        );
        assert_eq!(
            list("A 2D flow of H2O, e.g. DNS or LaTeX at 3 cm, x_1 and a\\b."),
            ["flow", "of", "or", "LaTeX", "at", "cm", "and"]
        );
        assert_eq!(list("an iPhone"), ["an"]);
    }

    #[test]
    fn a_hyphen_cuts_words_and_an_apostrophe_stays_inside_one() {
        assert_eq!(
            list("well-known l\u{2019}eau d'abord 'quoted'"),
            ["well", "known", "l\u{2019}eau", "d'abord", "quoted"]
        );
    }

    #[test]
    fn the_address_of_a_link_is_skipped() {
        assert_eq!(list("Write [to us](mailto:qwzx@abc.org) now"), ["Write", "to", "us", "now"]);
    }

    #[test]
    fn offsets_count_characters_not_bytes() {
        assert_eq!(words("été vagues"), [0..3, 4..10]);
        assert_eq!(words(""), Vec::<std::ops::Range<usize>>::new());
    }
}
