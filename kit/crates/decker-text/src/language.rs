//! What the language of a text changes in how it is printed, letter by letter: the spaces French
//! puts inside its punctuation, and the sign that marks the decimals of a number.
//!
//! A person types an ordinary space before `;` and after `«`. Printed as it is, that space can be
//! the end of a line, which leaves the sign alone on the next one. The document keeps the space
//! that was typed; whoever prints it asks here for the space to print.
//!
//! The apostrophes are here too: `'` is typed for them as for a quotation, and only what is around it tells which it is.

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

/// The sign that an apostrophe is printed with, in every language.
const APOSTROPHE: char = '’';

/// The words that Dutch cuts to one letter after an apostrophe: 's avonds, 't huis, 'n man, 'k weet.
const CUT_IN_DUTCH: [char; 5] = ['s', 't', 'n', 'k', 'm'];

/// A text where each `'` that is an apostrophe is the sign ’. The others are left: they open and close quotations.
///
/// Typst guesses from what is before a mark only. It takes the one of `'90` for the start of a quotation, and then
/// that of `l'arte` for its end. What comes after is looked at here:
///
/// - between two letters (`l'eau`), or a digit and a letter (`the 80's`), it is in a word;
/// - before a digit (`'90`), something was left out. But `'1984'`, with a mark right after the word, is a title;
/// - in Dutch, before a letter alone (`'s avonds`), too.
///
/// One character stands for another, so that a place in the text stays the same place. `before` and `after` are
/// the characters around the text, which may be only a part of a sentence; `tag` is its language.
///
/// ```
/// use decker_text::language::apostrophes;
///
/// let printed = |text: &'static str, tag: &str| apostrophes(text, None, None, tag).into_owned();
/// assert_eq!(printed("Gli anni '90 e l'arte", "it"), "Gli anni ’90 e l’arte");
/// assert_eq!(printed("'1984' and 'a dog'", "en"), "'1984' and 'a dog'");
/// assert_eq!(printed("'s avonds", "nl"), "’s avonds");
/// ```
pub fn apostrophes<'t>(text: &'t str, before: Option<char>, after: Option<char>, tag: &str) -> Cow<'t, str> {
    if !text.contains('\'') {
        return Cow::Borrowed(text);
    }
    let is_dutch = matches!(code(tag).as_str(), "nl" | "af" | "fy");
    // The character after the text is put at the end, so that `at + 1` can be looked at for the last mark too.
    let letters: Vec<char> = text.chars().chain(after).collect();
    let printed = text.chars().enumerate().map(|(at, letter)| {
        let last = if at == 0 { before } else { Some(letters[at - 1]) };
        let is_apostrophe = letter == '\'' && is_apostrophe(last, &letters[at + 1..], is_dutch);
        if is_apostrophe {
            APOSTROPHE
        } else {
            letter
        }
    });
    Cow::Owned(printed.collect())
}

/// Whether a `'` is an apostrophe: see [`apostrophes`]. `last` is the character before it, `rest` all that follow.
fn is_apostrophe(last: Option<char>, rest: &[char], is_dutch: bool) -> bool {
    let Some(next) = rest.first().copied() else { return false };
    match last.filter(|last| last.is_alphanumeric()) {
        // Inside a word: `l'eau`, `80's`, `R'2`. Between two digits it is a sign of measure: 5'30.
        Some(last) => next.is_alphabetic() || last.is_alphabetic() && next.is_numeric(),
        // At the start of a word.
        None => {
            let length = rest.iter().take_while(|letter| letter.is_alphanumeric()).count();
            let (end, beyond) = (rest.get(length).copied(), rest.get(length + 1).copied());
            // `'1984'`, where the second mark is not in a word itself, as it is in `'90's`.
            let is_quoted = end == Some('\'') && !beyond.is_some_and(char::is_alphanumeric);
            let is_year = next.is_numeric() && !is_quoted;
            let is_cut = length == 1 && CUT_IN_DUTCH.contains(&next) && !end.is_some_and(ends_a_quotation);
            is_year || is_dutch && is_cut
        }
    }
}

/// Whether this, after a letter alone, tells a quotation (`'s'`) or the end of a sentence, and not a Dutch word cut
/// short (`'s avonds`).
fn ends_a_quotation(letter: char) -> bool {
    matches!(letter, '\'' | '"' | '.' | ',' | ';' | ':' | '!' | '?' | ')')
}

/// The other way, for a file that decker wrote: the apostrophes [`apostrophes`] chose are typed straight again.
///
/// ```
/// use decker_text::language::typed_apostrophes;
///
/// assert_eq!(typed_apostrophes("’90, l’arte, ‘so’", "it"), "'90, l'arte, ‘so’");
/// ```
pub fn typed_apostrophes(text: &str, tag: &str) -> String {
    let straight = text.replace(APOSTROPHE, "'");
    // Those that are no apostrophes keep the sign they had.
    let chosen = apostrophes(&straight, None, None, tag);
    let pairs = text.chars().zip(straight.chars()).zip(chosen.chars());
    pairs.map(|((had, typed), chosen)| if had == APOSTROPHE && chosen == APOSTROPHE { typed } else { had }).collect()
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
    fn an_apostrophe_is_known_from_what_is_around_it() {
        for tag in ["en", "fr", "de", "it", "es", "nl", "pt", ""] {
            let printed = |text: &str| apostrophes(text, None, None, tag).into_owned();
            assert_eq!(printed("the '90s, l'eau and 80's"), "the ’90s, l’eau and 80’s", "{tag}");
            assert_eq!(printed("('90) '90"), "(’90) ’90", "{tag}");
            // Quotations and measures are left to whoever prints them.
            for left in ["'a b' and '1984', 'x'", "5' 30, 5'30", "the boys' tank", "'"] {
                assert_eq!(printed(left), left, "{tag}");
            }
        }
        assert_eq!(apostrophes("'s avonds, 't huis, 's'", None, None, "nl"), "’s avonds, ’t huis, 's'");
        // The word in bold, or the mark alone, sees what is beside it.
        assert_eq!(apostrophes("'", Some('l'), Some('e'), "fr"), "’");
        assert_eq!(apostrophes("'", Some(' '), Some('9'), "fr"), "’");
    }

    #[test]
    fn a_text_cut_in_pieces_is_printed_as_the_whole() {
        assert_eq!(french_spaces(" mot", Some('«'), None), "\u{202f}mot");
        assert_eq!(french_spaces("mot ", None, Some('?')), "mot\u{202f}");
    }
}
