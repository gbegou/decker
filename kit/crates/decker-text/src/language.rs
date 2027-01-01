//! What the language of a text changes in how it is printed, letter by letter: the spaces French
//! puts inside its punctuation, and the sign that marks the decimals of a number.
//!
//! A person types an ordinary space before `;` and after `«`. Printed as it is, that space can be
//! the end of a line, which leaves the sign alone on the next one. The document keeps the space
//! that was typed; whoever prints it asks here for the space to print.

use std::borrow::Cow;

/// A thin space where a line is never cut.
const THIN: char = '\u{202f}';

/// A space as wide as an ordinary one, where a line is never cut.
const UNBROKEN: char = '\u{a0}';

/// The language of a tag, in small letters: `fr` for `fr-CA`.
fn code(tag: &str) -> String {
    tag.split(['-', '_']).next().unwrap_or_default().to_lowercase()
}

/// Whether a tag names French, of any country.
///
/// ```
/// assert!(decker_text::language::is_french("fr-CA") && !decker_text::language::is_french("en"));
/// ```
pub fn is_french(tag: &str) -> bool {
    code(tag) == "fr"
}

/// The languages that write one half as `0,5`, by their codes. The others write `0.5`.
const WITH_COMMA: [&str; 32] = [
    "be", "bg", "bs", "ca", "cs", "da", "de", "el", "es", "et", "eu", "fi", "fr", "gl", "hr", "hu", "id", "is", "it",
    "lt", "lv", "nb", "nl", "nn", "no", "pl", "pt", "ro", "ru", "sv", "tr", "uk",
];

/// The countries that write `0.5` though they share their language with others that write `0,5`.
const WITH_POINT: [&str; 13] = [
    "de-ch", "de-li", "it-ch", "es-mx", "es-us", "es-pr", "es-do", "es-gt", "es-hn", "es-ni", "es-pa", "es-pe", "es-sv",
];

/// Whether a language marks the decimals of a number with a comma.
///
/// ```
/// use decker_text::language::has_decimal_comma;
///
/// assert!(has_decimal_comma("fr") && has_decimal_comma("de-AT"));
/// assert!(!has_decimal_comma("en-GB") && !has_decimal_comma("de-CH"));
/// ```
pub fn has_decimal_comma(tag: &str) -> bool {
    let whole = tag.replace('_', "-").to_lowercase();
    WITH_COMMA.contains(&code(tag).as_str()) && !WITH_POINT.contains(&whole.as_str())
}

/// A French text with the spaces to print beside its punctuation: a thin one before `;`, `!` and
/// `?` and inside « », an ordinary one before `:`, and no line is cut at any of them.
///
/// Only the spaces that were typed are changed, each for one other character, so that a place in
/// the text stays the same place. `before` and `after` are the characters around the text, which
/// may be only a part of a sentence (the words in bold).
///
/// ```
/// use decker_text::language::french_spaces;
///
/// assert_eq!(french_spaces("« oui » : non ?", None, None), "«\u{202f}oui\u{202f}»\u{a0}: non\u{202f}?");
/// assert_eq!(french_spaces("oui ", None, Some('»')), "oui\u{202f}");
/// ```
pub fn french_spaces(text: &str, before: Option<char>, after: Option<char>) -> Cow<'_, str> {
    if !text.contains(' ') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut last = before;
    // `peekable` lets one look at the next character without taking it.
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let next = letters.peek().copied().or(after);
        out.push(match (letter, last, next) {
            (' ', Some('«' | '‹'), _) | (' ', _, Some(';' | '!' | '?' | '»' | '›')) => THIN,
            (' ', _, Some(':')) => UNBROKEN,
            _ => letter,
        });
        last = Some(letter);
    }
    Cow::Owned(out)
}

/// A text with ordinary spaces where [`french_spaces`] put others: what is read back from a file
/// decker wrote. In French it prints the same.
///
/// ```
/// use decker_text::language::ordinary_spaces;
///
/// assert_eq!(ordinary_spaces("«\u{202f}oui\u{202f}»\u{a0}: 10\u{a0}m"), "« oui » : 10\u{a0}m");
/// // What keeps the place of the space of "la" in "l’équation" goes too.
/// assert_eq!(ordinary_spaces("l’\u{2060}"), "l’");
/// ```
pub fn ordinary_spaces(text: &str) -> String {
    let mut out = text.replace(&format!("{UNBROKEN}:"), " :").replace("’\u{2060}", "’");
    for sign in ['«', '‹'] {
        out = out.replace(&format!("{sign}{THIN}"), &format!("{sign} "));
    }
    for sign in [';', '!', '?', '»', '›'] {
        out = out.replace(&format!("{THIN}{sign}"), &format!(" {sign}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_spaces_beside_french_punctuation_change() {
        let printed = |text: &str| french_spaces(text, None, None).replace(THIN, "_").replace(UNBROKEN, "~");
        assert_eq!(printed("un « mot » ; puis : oui ! non ?"), "un «_mot_»_; puis~: oui_! non_?");
        assert_eq!(printed("trois mots, sans signe."), "trois mots, sans signe.");
        // No space is added where none was typed, nor changed where the person chose one.
        assert_eq!(printed("«mot»; 10:30"), "«mot»; 10:30");
        assert_eq!(printed("mot\u{a0}!"), "mot~!");
    }

    #[test]
    fn a_text_cut_in_pieces_is_printed_as_the_whole() {
        assert_eq!(french_spaces(" mot", Some('«'), None), "\u{202f}mot");
        assert_eq!(french_spaces("mot ", None, Some('?')), "mot\u{202f}");
    }
}
