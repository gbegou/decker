//! Citation keys made by a pattern.
//!
//! A person who keeps a library wants its keys alike. The pattern says how, in the words of
//! JabRef: `[auth][year]`, `[auth:lower][year][veryshorttitle:lower]`. What is between brackets
//! is replaced, the rest stays. A key taken already gets a letter (`knuth1984a`).

use super::source::BibSource;
use super::{plain, BibEntry};

/// The pattern used until the person says another: `knuth1984`.
pub const KEY_PATTERN: &str = "[auth:lower][year]";

/// The names a pattern may use, for the window that explains them.
pub const KEY_PARTS: [&str; 6] = ["auth", "authors", "year", "shortyear", "veryshorttitle", "shorttitle"];

/// The words of a title that say nothing of it.
const SMALL_WORDS: [&str; 24] = [
    "a", "an", "the", "on", "of", "in", "for", "and", "to", "at", "by", "with", "from", "le", "la", "les", "un", "une",
    "des", "du", "de", "sur", "et", "der",
];

/// The letters and digits of a text that a key can hold: accents are taken off.
fn ascii(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    plain(text).nfd().filter(char::is_ascii_alphanumeric).collect()
}

/// The first `count` words of the title that say something, each starting with a capital.
fn title_words(entry: &BibEntry, count: usize) -> String {
    let title = plain(entry.get("title").unwrap_or(""));
    let words = title.split(|c: char| c.is_whitespace() || "-–—:/".contains(c)).map(ascii);
    let telling = words.filter(|word| !word.is_empty() && !SMALL_WORDS.contains(&word.to_lowercase().as_str()));
    telling
        .take(count)
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_ascii_uppercase().to_string() + letters.as_str()).unwrap_or_default()
        })
        .collect()
}

/// What one name of a pattern stands for; `None` for a name that is not known.
fn part(entry: &BibEntry, name: &str) -> Option<String> {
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
        "veryshorttitle" => title_words(entry, 1),
        "shorttitle" => title_words(entry, 3),
        _ => return None,
    })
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
    let mut key = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('[') {
        key.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']').map(|at| at + open) else { break };
        let mut words = rest[open + 1..close].split(':');
        let filled = part(entry, words.next().unwrap_or("").trim()).unwrap_or_default();
        key.push_str(&words.fold(filled, |text, change| match change.trim() {
            "lower" => text.to_lowercase(),
            "upper" => text.to_uppercase(),
            _ => text,
        }));
        rest = &rest[close + 1..];
    }
    if !rest.contains('[') {
        key.push_str(rest);
    }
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
    let names: Vec<&str> =
        pattern.split('[').skip(1).filter_map(|one| one.split_once(']')).map(|(name, _)| name).collect();
    let known = |name: &&str| KEY_PARTS.contains(&name.split(':').next().unwrap_or("").trim());
    let balanced = pattern.matches('[').count() == names.len() && pattern.matches(']').count() == names.len();
    balanced && !names.is_empty() && names.iter().all(known)
}

impl BibSource {
    /// The key a pattern gives an entry of this file, free among the others: the one it has
    /// when it fits already, letter included.
    #[must_use]
    pub fn key_for(&self, pattern: &str, entry: &BibEntry, itself: Option<&str>) -> String {
        let base = key_by(pattern, entry);
        // `knuth1984a` is what the pattern gave when `knuth1984` was taken.
        let lettered = |key: &&str| {
            key.strip_prefix(base.as_str()).is_some_and(|rest| {
                rest.is_empty() || (rest.len() == 1 && rest.bytes().all(|byte| byte.is_ascii_lowercase()))
            })
        };
        match itself.filter(lettered) {
            Some(key) => key.to_string(),
            None => self.free_key(&base),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_checked_before_it_is_kept() {
        for good in ["[auth][year]", "[auth:lower]_[shorttitle]", "x[year]"] {
            assert!(is_key_pattern(good), "{good}");
        }
        for bad in ["", "key", "[auth", "[auth]]", "[nothing]", "[]"] {
            assert!(!is_key_pattern(bad), "{bad}");
        }
    }

    #[test]
    fn a_key_that_fits_stays_and_a_taken_one_gets_a_letter() {
        let source = BibSource::parse(
            "@misc{roe2001, author = {Roe, A}, year = 2001}\n@misc{roe2001a, author = {Roe, B}, year = 2001}\n\
             @misc{old, author = {Roe, C}, year = 2001}\n",
        );
        let key = |itself: &str| source.key_for(KEY_PATTERN, source.entry(itself).expect("there"), Some(itself));
        assert_eq!(
            (key("roe2001"), key("roe2001a"), key("old")),
            ("roe2001".into(), "roe2001a".into(), "roe2001b".into())
        );
    }

    #[test]
    fn an_entry_without_anything_still_gets_a_key() {
        assert_eq!(key_by("[auth][year]", &BibEntry::default()), "entry");
        assert_eq!(key_by("[auth", &BibEntry::default()), "entry");
    }
}
