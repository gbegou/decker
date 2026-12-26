//! Citation keys made by a pattern.
//!
//! A person who keeps a library wants its keys alike. The pattern says how, in the words of
//! JabRef: `[auth][year]`, `[auth:lower][year][veryshorttitle:lower]`. What is between brackets
//! is replaced, the rest stays.
//!
//! Two entries can get the same key. The usual way out is a letter, and it is a poor one: in a paper
//! that cites `roe1981b` alone, the `b` answers a question nobody asked. So the newcomer gets a word
//! of its title, `roe1981riemann`, which means the same in every document ([`KeyRule`]); the letter
//! stays for whoever prefers it. The entry that was there never changes its key by itself.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::source::BibSource;
use super::{plain, BibEntry};

/// The pattern used until the person says another: `roe1981approximate`. With a word of the title in it,
/// two entries hardly ever get the same key.
pub const KEY_PATTERN: &str = "[auth:lower][year][veryshorttitle:lower]";

/// The patterns offered ready made, the default first.
pub const KEY_PATTERNS: [&str; 4] =
    [KEY_PATTERN, "[auth:lower][year]", "[auth][year][shorttitle]", "[auth:lower]_[veryshorttitle:lower]_[year]"];

/// The names a pattern may use, for the window that explains them.
pub const KEY_PARTS: [&str; 6] = ["auth", "authors", "year", "shortyear", "veryshorttitle", "shorttitle"];

/// The words of a title that say nothing of it.
const SMALL_WORDS: [&str; 24] = [
    "a", "an", "the", "on", "of", "in", "for", "and", "to", "at", "by", "with", "from", "le", "la", "les", "un", "une",
    "des", "du", "de", "sur", "et", "der",
];

/// The letters and digits of a BibTeX text that a key can hold: accents are taken off.
fn ascii(text: &str) -> String {
    spelled(&plain(text))
}

/// The letters and digits of a text in the letters of ASCII: "Müller" is "Muller", "Groß" is "Gross".
pub(super) fn spelled(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    // The letters that are not one of ASCII with an accent: "Sørensen" is not "Srensen".
    let spelled = text.chars().fold(String::new(), |mut spelled, letter| {
        match letter {
            'ß' => spelled.push_str("ss"),
            'æ' => spelled.push_str("ae"),
            'Æ' => spelled.push_str("Ae"),
            'œ' => spelled.push_str("oe"),
            'Œ' => spelled.push_str("Oe"),
            'ø' => spelled.push('o'),
            'Ø' => spelled.push('O'),
            'ł' => spelled.push('l'),
            'Ł' => spelled.push('L'),
            'đ' | 'ð' => spelled.push('d'),
            'Đ' | 'Ð' => spelled.push('D'),
            'ı' => spelled.push('i'),
            'þ' => spelled.push_str("th"),
            'Þ' => spelled.push_str("Th"),
            other => spelled.push(other),
        }
        spelled
    });
    spelled.nfd().filter(char::is_ascii_alphanumeric).collect()
}

/// The words of the title that say something, in letters and digits, each starting with a capital.
fn title_words(entry: &BibEntry) -> Vec<String> {
    let title = plain(entry.get("title").unwrap_or(""));
    let words = title.split(|c: char| c.is_whitespace() || "-–—:/".contains(c)).map(ascii);
    let telling = words.filter(|word| !word.is_empty() && !SMALL_WORDS.contains(&word.to_lowercase().as_str()));
    telling
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_ascii_uppercase().to_string() + letters.as_str()).unwrap_or_default()
        })
        .collect()
}

/// What one name of a pattern stands for; `None` for a name that is not known.
pub(super) fn value_of(entry: &BibEntry, name: &str) -> Option<String> {
    let year = entry.year();
    Some(match name {
        "auth" => ascii(&entry.first_author()),
        "authors" => {
            let authors = entry.authors();
            let named: String = authors.iter().take(3).map(|name| ascii(name)).collect();
            if authors.len() > 3 {
                named + "EtAl"
            } else {
                named
            }
        }
        "year" => year,
        "shortyear" => year.chars().skip(year.len().saturating_sub(2)).collect(),
        "veryshorttitle" => title_words(entry).into_iter().take(1).collect(),
        "shorttitle" => title_words(entry).into_iter().take(3).collect(),
        _ => return None,
    })
}

/// A pattern with each of its brackets replaced by what `value` gives for the name in it and the
/// changes that follow the name (`title:lower`).
pub(super) fn filled(pattern: &str, value: impl Fn(&str, &[&str]) -> String) -> String {
    let mut text = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('[') {
        text.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']').map(|at| at + open) else { return text };
        let words: Vec<&str> = rest[open + 1..close].split(':').map(str::trim).collect();
        text.push_str(&value(words[0], &words[1..]));
        rest = &rest[close + 1..];
    }
    text + rest
}

/// The names in the brackets of a pattern; `None` when a bracket is not closed, or closes nothing.
pub(super) fn names_in(pattern: &str) -> Option<Vec<&str>> {
    let names: Vec<&str> =
        pattern.split('[').skip(1).filter_map(|one| one.split_once(']')).map(|(name, _)| name).collect();
    let balanced = pattern.matches('[').count() == names.len() && pattern.matches(']').count() == names.len();
    balanced.then(|| names.iter().map(|name| name.split(':').next().unwrap_or("").trim()).collect())
}

/// The key a pattern gives an entry: what it cannot fill is left out, and a pattern that gives
/// nothing gives `entry`.
///
/// ```
/// use decker_science::bib::{key_by, BibEntry};
///
/// let mut entry = BibEntry::default();
/// entry.set("author", "M{\\\"u}ller, Anna and Roe, Bo");
/// entry.set("title", "On the internal tide");
/// entry.set("year", "2019");
/// assert_eq!(key_by("[auth:lower][year]", &entry), "muller2019");
/// assert_eq!(key_by("[authors]:[shortyear]-[shorttitle]", &entry), "MullerRoe:19-InternalTide");
/// ```
#[must_use]
pub fn key_by(pattern: &str, entry: &BibEntry) -> String {
    let key = filled(pattern, |name, changes| {
        let value = value_of(entry, name).unwrap_or_default();
        changes.iter().fold(value, |text, change| match *change {
            "lower" => text.to_lowercase(),
            "upper" => text.to_uppercase(),
            _ => text,
        })
    });
    let key: String = key.chars().filter(|c| super::rules::is_usable_key(&c.to_string())).collect();
    if key.chars().any(char::is_alphanumeric) {
        key
    } else {
        "entry".to_string()
    }
}

/// Whether a pattern can be used: its brackets close, its names are known, and it says
/// something of the entry.
#[must_use]
pub fn is_key_pattern(pattern: &str) -> bool {
    names_in(pattern).is_some_and(|names| !names.is_empty() && names.iter().all(|name| KEY_PARTS.contains(name)))
}

/// What is put after a key that another entry has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum KeyClash {
    /// A word of the title: `roe1981riemann`. It says which work is meant wherever it is read.
    #[default]
    TitleWord,
    /// A letter: `roe1981a`.
    Letter,
}

/// How citation keys are made: every key decker makes, it makes by one of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct KeyRule {
    /// The pattern, such as `[auth:lower][year][veryshorttitle:lower]`.
    pub pattern: String,
    /// What tells two entries apart that the pattern gives the same key.
    pub clash: KeyClash,
}

impl Default for KeyRule {
    fn default() -> KeyRule {
        KeyRule { pattern: KEY_PATTERN.to_string(), clash: KeyClash::default() }
    }
}

impl KeyRule {
    /// The key the pattern gives an entry, whether another has it or not.
    #[must_use]
    pub fn key_of(&self, entry: &BibEntry) -> String {
        key_by(&self.pattern, entry)
    }

    /// A key for `entry` that is not `taken`: `base` when it is free, else `base` and a word of its
    /// title that is not in it yet, the first that gives a free key. A letter follows only when the
    /// title has no such word, or when the person prefers letters.
    ///
    /// ```
    /// use decker_science::bib::{BibEntry, KeyRule};
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("title", "On Riemann solvers");
    /// let key = |taken: &[&str]| KeyRule::default().free_key("roe1981", &entry, |key| taken.contains(&key));
    /// assert_eq!(key(&[]), "roe1981");
    /// assert_eq!(key(&["roe1981"]), "roe1981riemann");
    /// assert_eq!(key(&["roe1981", "roe1981riemann"]), "roe1981solvers");
    /// assert_eq!(key(&["roe1981", "roe1981riemann", "roe1981solvers"]), "roe1981a");
    /// ```
    #[must_use]
    pub fn free_key(&self, base: &str, entry: &BibEntry, taken: impl Fn(&str) -> bool) -> String {
        if !taken(base) {
            return base.to_string();
        }
        let words = if self.clash == KeyClash::TitleWord { self.with_words(base, entry) } else { Vec::new() };
        let letters = ('a'..='z').map(|letter| format!("{base}{letter}"));
        // Twenty-six letters are not always enough: numbers have no end.
        let numbers = (2u64..).map(|rank| format!("{base}-{rank}"));
        words.into_iter().chain(letters).chain(numbers).find(|key| !taken(key)).unwrap_or_default()
    }

    /// `base` followed by each telling word of the title of `entry` that it does not hold yet.
    fn with_words(&self, base: &str, entry: &BibEntry) -> Vec<String> {
        let there = base.to_lowercase();
        // A word of one letter would read as the letter of the other way.
        let telling = title_words(entry).into_iter().filter(|word| word.len() > 1);
        telling
            .filter(|word| !there.contains(&word.to_lowercase()))
            .map(|word| format!("{base}{}", self.cased(word)))
            .collect()
    }

    /// A word in the capitals of the pattern: those it gives the title, else those of its other parts.
    fn cased(&self, word: String) -> String {
        let parts: Vec<&str> = self.pattern.split('[').skip(1).filter_map(|part| part.split(']').next()).collect();
        let titled = parts.iter().find(|part| part.contains("title"));
        let says = |change: &str| {
            titled.map_or_else(|| parts.iter().any(|part| part.contains(change)), |part| part.contains(change))
        };
        if says(":lower") {
            word.to_lowercase()
        } else if says(":upper") {
            word.to_uppercase()
        } else {
            word
        }
    }
}

impl BibSource {
    /// A key like `base` for an entry, that no entry of this file has.
    #[must_use]
    pub fn free_key(&self, rule: &KeyRule, base: &str, entry: &BibEntry) -> String {
        rule.free_key(base, entry, |key| self.entry(key).is_some())
    }

    /// The key a rule gives an entry of this file, free among the others: the one it has when it
    /// fits already, with what told it apart.
    #[must_use]
    pub fn key_for(&self, rule: &KeyRule, entry: &BibEntry, itself: Option<&str>) -> String {
        let base = rule.key_of(entry);
        // `roe1981riemann` is what the rule gave when `roe1981` was taken. It stays when `roe1981` is
        // free again: a key that is cited does not change without a reason.
        let fits = |key: &&str| match rule.clash {
            KeyClash::TitleWord => rule.with_words(&base, entry).iter().any(|one| one == key),
            KeyClash::Letter => key
                .strip_prefix(base.as_str())
                .is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|byte| byte.is_ascii_lowercase())),
        };
        match itself.filter(fits) {
            Some(key) => key.to_string(),
            // Its own key is free for it.
            None => rule.free_key(&base, entry, |key| Some(key) != itself && self.entry(key).is_some()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_checked_before_it_is_kept() {
        assert!(KEY_PATTERNS.iter().all(|pattern| is_key_pattern(pattern)));
        for good in ["[auth][year]", "[auth:lower]_[shorttitle]", "x[year]"] {
            assert!(is_key_pattern(good), "{good}");
        }
        for bad in ["", "key", "[auth", "[auth]]", "[nothing]", "[]"] {
            assert!(!is_key_pattern(bad), "{bad}");
        }
    }

    /// A file with entries of Roe, 1981: the key and the title of each.
    fn roes(entries: &[(&str, &str)]) -> BibSource {
        let texts = entries
            .iter()
            .map(|(key, title)| format!("@misc{{{key}, author = {{Roe, P. L.}}, year = 1981, title = {{{title}}}}}\n"));
        BibSource::parse(&texts.collect::<String>())
    }

    /// The key a rule gives an entry of a file.
    fn made(source: &BibSource, pattern: &str, key: &str) -> String {
        let rule = KeyRule { pattern: pattern.into(), clash: KeyClash::TitleWord };
        source.key_for(&rule, source.entry(key).expect("there"), Some(key))
    }

    #[test]
    fn a_key_that_is_taken_gets_a_word_of_the_title_in_the_capitals_of_the_pattern() {
        let source = roes(&[
            ("roe1981", "Approximate solvers"),
            ("Roe1981", "Approximate solvers"),
            ("ROE1981", "Approximate solvers"),
            ("x", "The {R}iemann problem"),
        ]);
        assert_eq!(made(&source, "[auth:lower][year]", "x"), "roe1981riemann");
        assert_eq!(made(&source, "[auth][year]", "x"), "Roe1981Riemann");
        assert_eq!(made(&source, "[auth:upper][year]", "x"), "ROE1981RIEMANN");
    }

    #[test]
    fn with_the_default_pattern_the_next_word_tells_two_papers_apart() {
        let source = roes(&[("roe1981approximate", "Approximate solvers"), ("x", "Approximate Riemann solvers")]);
        assert_eq!(made(&source, KEY_PATTERN, "x"), "roe1981approximateriemann");
    }

    #[test]
    fn a_letter_comes_only_when_the_title_has_no_word_left() {
        let source = roes(&[("roe1981", "One"), ("roe1981waves", "Two"), ("x", "On waves"), ("y", "")]);
        assert_eq!(made(&source, "[auth:lower][year]", "x"), "roe1981a");
        assert_eq!(made(&source, "[auth:lower][year]", "y"), "roe1981a");
        let full: Vec<(String, &str)> = ('a'..='z').map(|letter| (format!("roe1981{letter}"), "")).collect();
        let full: Vec<(&str, &str)> =
            full.iter().map(|(key, title)| (key.as_str(), *title)).chain([("roe1981", ""), ("x", "")]).collect();
        assert_eq!(made(&roes(&full), "[auth:lower][year]", "x"), "roe1981-2");
    }

    #[test]
    fn a_key_told_apart_stays_when_it_is_made_again() {
        let source = roes(&[("roe1981riemann", "On Riemann solvers"), ("roe1981a", "On waves")]);
        assert_eq!(made(&source, "[auth:lower][year]", "roe1981riemann"), "roe1981riemann");
        // A letter is what the person did not want: the key is made again.
        assert_eq!(made(&source, "[auth:lower][year]", "roe1981a"), "roe1981");
    }

    #[test]
    fn a_key_that_fits_stays_and_a_taken_one_gets_a_letter_for_who_prefers_it() {
        let source = BibSource::parse(
            "@misc{roe2001, author = {Roe, A}, year = 2001}\n@misc{roe2001a, author = {Roe, B}, year = 2001}\n\
             @misc{old, author = {Roe, C}, year = 2001}\n",
        );
        let rule = KeyRule { pattern: "[auth:lower][year]".into(), clash: KeyClash::Letter };
        let key = |itself: &str| source.key_for(&rule, source.entry(itself).expect("there"), Some(itself));
        assert_eq!(
            (key("roe2001"), key("roe2001a"), key("old")),
            ("roe2001".into(), "roe2001a".into(), "roe2001b".into())
        );
    }

    #[test]
    fn letters_that_are_not_an_ascii_one_with_an_accent_are_spelled() {
        let mut entry = BibEntry::default();
        entry.set("author", "Sørensen, Åse");
        entry.set("title", "{\\L}ódź und die Straße");
        assert_eq!(key_by("[auth:lower]-[shorttitle]", &entry), "sorensen-LodzUndDie");
    }

    #[test]
    fn an_entry_without_anything_still_gets_a_key() {
        assert_eq!(key_by("[auth][year]", &BibEntry::default()), "entry");
        assert_eq!(key_by("[auth", &BibEntry::default()), "entry");
    }
}
