//! The words decker prints by itself, in the language of the document: "Figure" before
//! the number of a figure, "Contents" above the table of contents.
//!
//! Each language is a file under `words/`, named by its code. To add a language, add its
//! file and one line to [`FILES`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::captions::Separator;

/// The words of a language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    /// What a figure is called before its number.
    pub figure: String,
    /// What a table is called.
    pub table: String,
    /// What a listing of code is called.
    pub listing: String,
    /// What an equation is called.
    pub equation: String,
    /// What a section is called.
    pub section: String,
    /// What a chapter is called.
    pub chapter: String,
    /// What an appendix is called.
    pub appendix: String,
    /// The word before the number of a page, in the sentence: *page 3*.
    pub page: String,
    /// What the editions nobody named are called in the names of files, by their ids; `paper` for an exam by
    /// itself, `slides` for every slide of a presentation.
    pub editions: BTreeMap<String, String>,
    /// How captions are written.
    pub captions: CaptionWords,
    /// How a sentence says its references.
    pub sentence: Sentence,
    /// The words before several numbers, by kind: *Figures*.
    pub plural: BTreeMap<String, String>,
    /// The words cut short: *Fig.* A kind that is not there has none.
    pub short: BTreeMap<String, String>,
    /// The same before several numbers: *Figs.*
    pub short_plural: BTreeMap<String, String>,
    /// The title of the table of contents.
    pub contents: String,
    /// The title of the list of figures.
    pub figures: String,
    /// The title of the list of tables.
    pub tables: String,
    /// The title of the list of listings.
    pub listings: String,
    /// The title of the index.
    pub index: String,
    /// The title of the list of symbols.
    pub symbols: String,
    /// The title of the list of acronyms.
    pub acronyms: String,
    /// The title of the bibliography.
    pub references: String,
    /// The title of the list of picture credits.
    pub credits: String,
    /// The title of the endnotes.
    pub notes: String,
    /// The title of the abstract.
    #[serde(rename = "abstract")]
    pub summary: String,
    /// The word before the keywords.
    pub keywords: String,
    /// What follows the number 1 in the points of a question: *1 point*.
    pub point: String,
    /// What follows the other numbers: *2 points*.
    pub points: String,
    /// Whether the word of 1 is that of all numbers below 2, as in French: *1,5 point*.
    #[serde(default)]
    pub one_below_two: bool,
    /// The word before the last of a list of names: *Ada, Ben **and** Chen*.
    pub and: String,
    /// Whether books in the language push in the first paragraph after a heading as the others.
    #[serde(default)]
    pub indents_first: bool,
    /// The names of the twelve months, as they are written inside a date.
    pub months: Vec<String>,
    /// The title of a new section of slides, until it is typed over.
    pub new_section: String,
    /// What a new entry of the index says, until it is typed over.
    pub new_term: String,
    /// How a date is written: `{day} {month} {year}`.
    pub date: String,
    /// How the first of a month is written when it is not `1` (`1er` in French); empty for
    /// `1`.
    #[serde(default)]
    pub first: String,
    /// The patterns of dates of some regions (`US`), where they differ from [`Words::date`].
    #[serde(default)]
    pub date_by_region: BTreeMap<String, String>,
    /// What a letter prints around its parts.
    pub letter: LetterWords,
    /// What each kind of theorem is called: `theorem`, `lemma`, `proof`…
    pub theorems: BTreeMap<String, String>,
}

/// What a letter prints around its parts, and where they are.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterWords {
    /// What is before the subject, up to its space: *Subject:*.
    pub subject: String,
    /// What is before the list of what comes with the letter: *Enclosures:*.
    pub enclosures: String,
    /// Whether the recipient, the date and the signature are on the right half of the page, as in French.
    #[serde(default)]
    pub at_right: bool,
}

/// How a language writes its captions.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptionWords {
    /// What is between the number and the words when the layout does not say.
    pub separator: Separator,
    /// How a colon is written there, with its spaces.
    #[serde(default = "colon")]
    pub colon: String,
    /// The words of the caption in the examples of the panels: "The tank".
    pub sample: String,
}

/// A colon as most languages write it.
fn colon() -> String {
    String::from(": ")
}

/// How a sentence of a language says its references: with a small letter except where a sentence starts, *la section 2*,
/// and with the article that the word after it asks for, *l’équation (1)*.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sentence {
    /// Whether the word has a small letter inside a sentence.
    pub lower: bool,
    /// The words that end with a full stop inside a sentence, without it: *cf*.
    pub abbreviations: Vec<String>,
    /// The words that lose their last vowel before another: *la*.
    #[serde(default)]
    pub elided: Vec<String>,
    /// The words after which a word that starts with a vowel takes the article: *de*.
    #[serde(default)]
    pub takes_article: Vec<String>,
    /// That article: *l’*.
    #[serde(default)]
    pub article: String,
    /// What joins the two ends of a range: *Figures 1**–**3*.
    pub range: String,
    /// What is before the number of a page: *Figure 1** on page **12*.
    pub on_page: String,
}

impl Words {
    /// A date written in the language: `15 December 2026`. `region` is that of the document's
    /// tag (`US`, or empty for none). `month` counts from 1; one out of range is written as
    /// its number.
    ///
    /// ```
    /// assert_eq!(decker_layout::words("fr").date("", 2026, 12, 15), "15 décembre 2026");
    /// assert_eq!(decker_layout::words("en").date("US", 2026, 12, 15), "December 15, 2026");
    /// assert_eq!(decker_layout::words("fr").date("", 2026, 1, 1), "1er janvier 2026");
    /// ```
    pub fn date(&self, region: &str, year: i32, month: u32, day: u32) -> String {
        let pattern = self.date_by_region.get(region).unwrap_or(&self.date);
        let name = usize::try_from(month).ok().and_then(|month| self.months.get(month.checked_sub(1)?));
        let day = if day == 1 && !self.first.is_empty() { self.first.clone() } else { day.to_string() };
        pattern
            .replace("{day}", &day)
            .replace("{month}", &name.cloned().unwrap_or_else(|| month.to_string()))
            .replace("{year}", &year.to_string())
    }

    /// The points of a question, in words: `2 points`. `comma` says that decimals follow a comma.
    ///
    /// ```
    /// assert_eq!(decker_layout::words("en").count_of_points(1.5, false), "1.5\u{a0}points");
    /// assert_eq!(decker_layout::words("fr").count_of_points(1.5, true), "1,5\u{a0}point");
    /// ```
    pub fn count_of_points(&self, points: f64, comma: bool) -> String {
        let is_one = (points - 1.0).abs() < 1e-9 || self.one_below_two && points < 2.0;
        let number = points.to_string();
        let number = if comma { number.replace('.', ",") } else { number };
        format!("{number}\u{a0}{}", if is_one { &self.point } else { &self.points })
    }

    /// What a kind is called, by its key: `figure`, `lemma`.
    pub fn of_kind(&self, key: &str) -> String {
        match key {
            "figure" => self.figure.clone(),
            "table" => self.table.clone(),
            "listing" => self.listing.clone(),
            "equation" => self.equation.clone(),
            "section" => self.section.clone(),
            "chapter" => self.chapter.clone(),
            "appendix" => self.appendix.clone(),
            theorem => self.theorem(theorem),
        }
    }

    /// What a kind of theorem is called. A kind the language has no word for (one the
    /// author made up) is called by its own name, with a capital.
    pub fn theorem(&self, kind: &str) -> String {
        if let Some(word) = self.theorems.get(kind) {
            return word.clone();
        }
        let mut letters = kind.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => String::new(),
        }
    }
}

/// The languages decker has words for: the code of each and its file. English is first
/// and stands in for the languages that are not here.
///
/// `include_str!` puts the content of a file in the program when it is compiled: nothing
/// is read from the disk when decker runs.
const FILES: [(&str, &str); 6] = [
    ("en", include_str!("../words/en.toml")),
    ("fr", include_str!("../words/fr.toml")),
    ("de", include_str!("../words/de.toml")),
    ("es", include_str!("../words/es.toml")),
    ("it", include_str!("../words/it.toml")),
    ("pt", include_str!("../words/pt.toml")),
];

/// The words of every language, read once.
///
/// A `OnceLock` holds a value that is worked out the first time it is asked for, then
/// kept for as long as the program runs.
fn all() -> &'static Vec<(&'static str, Words)> {
    static ALL: OnceLock<Vec<(&'static str, Words)>> = OnceLock::new();
    ALL.get_or_init(|| {
        // A file that cannot be read is left out; a test makes sure none is.
        FILES.iter().filter_map(|(code, file)| Some((*code, toml::from_str(file).ok()?))).collect()
    })
}

/// A date written in the language of a tag (`fr`, `en-US`), with the region's pattern when
/// the language has one: what a "Today" button writes in the title block.
///
/// ```
/// assert_eq!(decker_layout::date("en-GB", 2026, 12, 15), "15 December 2026");
/// assert_eq!(decker_layout::date("en-US", 2026, 12, 15), "December 15, 2026");
/// ```
pub fn date(language: &str, year: i32, month: u32, day: u32) -> String {
    let region = language.split(['-', '_']).nth(1).unwrap_or_default().to_uppercase();
    words(language).date(&region, year, month, day)
}

/// Whether decker has the words of a language (`fr-CA` has those of `fr`): the others are
/// printed in English.
pub fn has_words(language: &str) -> bool {
    let code = language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    all().iter().any(|(own, _)| *own == code)
}

/// The words of a language, given as a code (`fr`, `pt-BR`): those of English when decker
/// has none for it.
///
/// ```
/// assert_eq!(decker_layout::words("fr-CA").table, "Tableau");
/// assert_eq!(decker_layout::words("xx").table, "Table");
/// ```
pub fn words(language: &str) -> &'static Words {
    let code = language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    let all = all();
    let found = all.iter().find(|(own, _)| *own == code).or(all.first());
    // `all` always has English: `the_file_of_every_language_is_complete` checks it.
    static NONE: OnceLock<Words> = OnceLock::new();
    found.map_or_else(|| NONE.get_or_init(empty), |(_, words)| words)
}

/// Words with nothing in them: what [`words`] would give if no file could be read, which
/// the tests rule out.
fn empty() -> Words {
    Words {
        figure: String::new(),
        table: String::new(),
        listing: String::new(),
        equation: String::new(),
        section: String::new(),
        chapter: String::new(),
        appendix: String::new(),
        page: String::new(),
        editions: BTreeMap::new(),
        captions: CaptionWords { separator: Separator::Auto, colon: String::new(), sample: String::new() },
        sentence: Sentence {
            lower: false,
            abbreviations: Vec::new(),
            elided: Vec::new(),
            takes_article: Vec::new(),
            article: String::new(),
            range: String::new(),
            on_page: String::new(),
        },
        plural: BTreeMap::new(),
        short: BTreeMap::new(),
        short_plural: BTreeMap::new(),
        contents: String::new(),
        figures: String::new(),
        tables: String::new(),
        listings: String::new(),
        index: String::new(),
        symbols: String::new(),
        acronyms: String::new(),
        references: String::new(),
        credits: String::new(),
        notes: String::new(),
        summary: String::new(),
        keywords: String::new(),
        point: String::new(),
        points: String::new(),
        one_below_two: false,
        and: String::new(),
        indents_first: false,
        new_section: String::new(),
        new_term: String::new(),
        months: Vec::new(),
        date: String::new(),
        first: String::new(),
        date_by_region: BTreeMap::new(),
        letter: LetterWords { subject: String::new(), enclosures: String::new(), at_right: false },
        theorems: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_every_language_is_complete() {
        for (code, file) in FILES {
            let words: Words = toml::from_str(file).unwrap_or_else(|error| panic!("words/{code}.toml: {error}"));
            assert_eq!(words.theorems.len(), 19, "{code}");
            assert_eq!(words.months.len(), 12, "{code}");
            assert_ne!(words.captions.separator, Separator::Auto, "{code}");
            assert!(!words.sentence.range.is_empty() && !words.sentence.on_page.is_empty(), "{code}");
            assert!(!words.and.is_empty() && words.date.contains("{month}"), "{code}");
            assert!(words.date_by_region.values().all(|pattern| pattern.contains("{day}")), "{code}");
        }
        assert_eq!(all().len(), FILES.len());
    }

    #[test]
    fn a_language_is_found_by_the_start_of_its_code() {
        assert_eq!(words("de").chapter, "Kapitel");
        assert_eq!(words("pt_BR").chapter, "Capítulo");
        assert_eq!(words("").chapter, "Chapter");
    }

    #[test]
    fn dates_follow_the_language_and_its_region() {
        assert_eq!(date("en-GB", 2026, 12, 15), "15 December 2026");
        assert_eq!(date("en_US", 2026, 12, 15), "December 15, 2026");
        assert_eq!(date("fr", 2026, 12, 15), "15 décembre 2026");
        assert_eq!(date("fr-CA", 2026, 3, 1), "1er mars 2026");
        assert_eq!(date("de", 2026, 3, 4), "4. März 2026");
        assert_eq!(date("es", 2026, 8, 9), "9 de agosto de 2026");
        // A language decker has no words for is written in English.
        assert_eq!(date("sv", 2026, 5, 2), "2 May 2026");
        // A month out of range is its number, not a panic.
        assert_eq!(date("en", 2026, 13, 2), "2 13 2026");
        assert!(has_words("fr-CA") && !has_words("sv") && !has_words(""));
    }

    #[test]
    fn a_kind_of_theorem_without_a_word_is_called_by_its_name() {
        assert_eq!(words("fr").theorem("lemma"), "Lemme");
        assert_eq!(words("fr").theorem("conjecture"), "Conjecture");
    }
}
