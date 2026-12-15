//! What a new document starts with, by the locale of the person's system.
//!
//! The window knows the locale of the system (`fr-CA`, `en_US.UTF-8`) and tells it once, when
//! a document is created. The document then takes a language and a paper from it. Both are
//! stored in the document (its language in the header, its paper as its base layout), so from
//! then on the document is the same on every computer: only a **new** document looks at the
//! locale, an existing one never changes with the system it is opened on.
//!
//! The rules, which are the only place that knows them:
//!
//! - the language is the locale's when decker has the words of it ([`crate::has_words`]), with
//!   its region unless that is the usual region of the language (`fr-FR` is `fr`); a bare `en`
//!   is `en-US`; any other locale gives `en-US`;
//! - the paper is US Letter where that is the paper in use (`Letter`: the United States,
//!   Canada, Mexico and a few countries of the Americas and the Philippines), A4 elsewhere.
//!   A locale with no region is the region of its language when that is clear (`en` is the
//!   United States), A4 otherwise.

use crate::model::DEFAULT_BASE;
use crate::words::has_words;

/// The base layout of US Letter paper.
const LETTER_BASE: &str = "US Letter article";

/// The regions where Letter is the paper in use.
const LETTER_REGIONS: [&str; 12] = ["US", "CA", "MX", "CL", "CO", "CR", "DO", "GT", "PA", "PH", "PR", "VE"];

/// The regions that need not be written after their language: the one the words and the
/// dictionaries mean by the bare language.
const USUAL_REGIONS: [(&str, &str); 5] = [("fr", "FR"), ("de", "DE"), ("es", "ES"), ("it", "IT"), ("pt", "PT")];

/// What a new document starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starting {
    /// The language of the document, as a tag (`fr`, `fr-CA`, `en-US`).
    pub language: String,
    /// The name of the base layout it starts from.
    pub base: &'static str,
}

impl Default for Starting {
    /// What a document starts with when the locale is not known: American English, on A4
    /// paper as the default base layout is.
    fn default() -> Starting {
        Starting { language: String::from("en-US"), base: DEFAULT_BASE }
    }
}

/// What a new document starts with for a locale, written as the systems write it: `fr-CA`,
/// `fr_CA.UTF-8`, `en`, or empty when it is not known.
///
/// ```
/// let canadian = decker_layout::starting_for("fr_CA.UTF-8");
/// assert_eq!((canadian.language.as_str(), canadian.base), ("fr-CA", "US Letter article"));
/// let french = decker_layout::starting_for("fr-FR");
/// assert_eq!((french.language.as_str(), french.base), ("fr", "A4 article"));
/// assert_eq!(decker_layout::starting_for("").language, "en-US");
/// ```
pub fn starting_for(locale: &str) -> Starting {
    let (language, region) = parts(locale);
    if language.is_empty() {
        return Starting::default();
    }
    // A locale with no region means the usual one of English, which is American.
    let region = region.or_else(|| (language == "en").then(|| String::from("US")));
    let letter = region.as_ref().is_some_and(|region| LETTER_REGIONS.contains(&region.as_str()));
    let base = if letter { LETTER_BASE } else { DEFAULT_BASE };
    if !has_words(&language) {
        return Starting { language: String::from("en-US"), base };
    }
    let usual = USUAL_REGIONS.iter().any(|(own, usual)| *own == language && Some(*usual) == region.as_deref());
    let language = match region {
        Some(region) if !usual => format!("{language}-{region}"),
        _ => language,
    };
    Starting { language, base }
}

/// The language and the region of a locale: `fr_CA.UTF-8@euro` is `fr` and `CA`. The region is
/// `None` when the locale has none; both are empty for a text that is no locale.
fn parts(locale: &str) -> (String, Option<String>) {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    let mut pieces = name.split(['-', '_']);
    let language = pieces.next().unwrap_or_default().to_ascii_lowercase();
    if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_lowercase()) {
        return (String::new(), None);
    }
    let region = pieces.find(|piece| piece.len() == 2 && piece.chars().all(|c| c.is_ascii_alphabetic()));
    (language, region.map(str::to_ascii_uppercase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_the_locales_when_decker_has_its_words() {
        let tags = |locale: &str| starting_for(locale).language;
        assert_eq!(tags("fr_FR.UTF-8"), "fr");
        assert_eq!(tags("fr-CA"), "fr-CA");
        assert_eq!(tags("de_AT"), "de-AT");
        assert_eq!(tags("pt-BR"), "pt-BR");
        assert_eq!(tags("pt"), "pt");
        assert_eq!(tags("en"), "en-US");
        assert_eq!(tags("en-GB"), "en-GB");
        // No words for Swedish, no garbage: the default.
        assert_eq!(tags("sv-SE"), "en-US");
        assert_eq!(tags("C"), "en-US");
        assert_eq!(tags("POSIX"), "en-US");
        assert_eq!(tags(""), "en-US");
    }

    #[test]
    fn the_paper_is_letter_where_letter_is_used() {
        let base = |locale: &str| starting_for(locale).base;
        for locale in ["en-US", "en", "fr-CA", "en_CA.UTF-8", "es-MX", "en-PH"] {
            assert_eq!(base(locale), "US Letter article", "{locale}");
        }
        for locale in ["en-GB", "fr-FR", "fr", "de", "es-ES", "pt-BR", "sv-SE", ""] {
            assert_eq!(base(locale), "A4 article", "{locale}");
        }
        // Both bases exist.
        assert!(crate::newest_base(LETTER_BASE).is_some() && crate::newest_base(DEFAULT_BASE).is_some());
    }
}
