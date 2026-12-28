//! Completion: what an editor offers while a person types a name.
//!
//! After `@` in a text, or in a formula, the editor asks which notations, acronyms or
//! bibliography entries fit the letters typed so far. Each answer is a list of
//! [`Candidate`]s, ordered the same way everywhere:
//!
//! 1. the names that **start with** the typed text, in alphabetical order;
//! 2. then the names that **contain** it, in alphabetical order;
//! 3. for acronyms and entries, then those whose description (the author, the title) has
//!    each word typed at the start of one of its own.
//!
//! Upper and lower case are the same when matching and when ordering. An empty typed text
//! matches everything.
//!
//! ```
//! use decker_science::complete;
//! use decker_science::NotationSet;
//!
//! let set = NotationSet::from_toml(
//!     "[notations.depth]\nsymbol = 'h'\ndescription = 'Water depth'\n\
//!      [notations.speed]\nsymbol = 'c'\n\
//!      [notations.width]\nsymbol = 'b'\n",
//! )?;
//! let found = complete::notations(&set, "d", "en", 10);
//! let labels: Vec<&str> = found.iter().map(|candidate| candidate.label.as_str()).collect();
//! assert_eq!(labels, ["depth", "speed", "width"], "depth starts with d; the others only hold one");
//! assert_eq!(found[0].detail, "h: Water depth");
//! # Ok::<(), decker_science::NotationError>(())
//! ```

use crate::bib::{plain, BibEntry, BibFile};
use crate::notations::{Acronym, Notation, NotationSet, Translated};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One thing the editor can offer to complete what is being typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Candidate {
    /// What is put in the text when the candidate is chosen: the name or the key.
    pub insert: String,
    /// What the list shows for it, and what the typed text is matched against.
    pub label: String,
    /// A few words to tell candidates apart: a description, an author and a title.
    pub detail: String,
}

impl Candidate {
    /// A candidate that inserts its own label.
    fn named(name: &str, detail: String) -> Self {
        Self { insert: name.to_string(), label: name.to_string(), detail }
    }
}

/// How well a label fits the typed text: the smaller the better.
// Deriving `PartialOrd` and `Ord` on an enum orders its variants as they are written:
// `StartsWith` sorts before `Contains`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// The label starts with the typed text.
    StartsWith,
    /// The label holds the typed text further on.
    Contains,
    /// What is said of it has each word typed.
    Says,
}

/// Whether each word of `typed` starts a word of `said`, both already in lower case and without accents. One letter
/// alone starts a word of nearly every title: it says nothing.
///
/// ```
/// use decker_science::complete::has_words;
///
/// assert!(has_words("the tray seen from above", "seen tray"));
/// assert!(has_words("the tray seen from above", "tr"));
/// assert!(!has_words("the tray seen from above", "tray wave") && !has_words("the tray", "t"));
/// ```
#[must_use]
pub fn has_words(said: &str, typed: &str) -> bool {
    let words = |text: &'_ str| {
        let words = text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
        words.map(str::to_string).collect::<Vec<_>>()
    };
    let (said, typed) = (words(said), words(typed));
    typed.iter().any(|word| word.chars().count() > 1)
        && typed.iter().all(|word| said.iter().any(|one| one.starts_with(word)))
}

/// How `label` fits `typed`, both already in lower case; `None` when it does not.
fn fit(label: &str, typed: &str) -> Option<Fit> {
    if label.starts_with(typed) {
        Some(Fit::StartsWith)
    } else if label.contains(typed) {
        Some(Fit::Contains)
    } else {
        None
    }
}

/// The candidates that fit `typed`, best first, `limit` at most; with `by_words`, also by what is said of them.
fn ranked(candidates: impl Iterator<Item = Candidate>, typed: &str, by_words: bool, limit: usize) -> Vec<Candidate> {
    let typed = typed.to_lowercase();
    let folded = crate::bib::fold(&typed);
    // Each candidate that fits, with what orders it: how it fits, then its label without
    // case, then its label as written so that `Re` and `re` always come the same way.
    let mut fitting: Vec<((Fit, String, String), Candidate)> = candidates
        .filter_map(|candidate| {
            let lower = candidate.label.to_lowercase();
            let says = || by_words && has_words(&crate::bib::fold(&candidate.detail), &folded);
            let how = fit(&lower, &typed).or_else(|| says().then_some(Fit::Says))?;
            Some(((how, lower, candidate.label.clone()), candidate))
        })
        .collect();
    // Tuples compare field by field, left to right.
    fitting.sort_by(|a, b| a.0.cmp(&b.0));
    fitting.into_iter().take(limit).map(|(_, candidate)| candidate).collect()
}

/// A translated text in `language` (else in the default language of `set`) as written
/// for Typst; empty without one.
fn in_language<'a>(set: &NotationSet, text: &'a Translated, language: &str) -> &'a str {
    text.resolve(language, set.default_language()).map_or("", |found| found.typst.as_str())
}

/// What tells a notation apart: its symbol as written for Typst, then its description
/// (`u: Velocity`); the symbol alone when it has no description.
fn notation_detail(set: &NotationSet, notation: &Notation, language: &str) -> String {
    let description = in_language(set, &notation.description, language);
    let symbol = in_language(set, &notation.symbol, language);
    if description.is_empty() {
        symbol.to_string()
    } else {
        format!("{symbol}: {description}")
    }
}

/// What tells an acronym apart: its short and long forms (`CFD: computational fluid
/// dynamics`).
fn acronym_detail(set: &NotationSet, acronym: &Acronym, language: &str) -> String {
    format!("{}: {}", in_language(set, &acronym.short, language), in_language(set, &acronym.long, language))
}

/// What tells a bibliography entry apart: first author, year, title, with commas between
/// those it has. Braces, which in BibTeX protect capitals, are left out of the title.
fn entry_detail(entry: &BibEntry) -> String {
    let title = plain(entry.get("title").unwrap_or(""));
    let parts = [entry.first_author(), entry.year(), title.trim().to_string()];
    let filled: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    filled.join(", ")
}

/// The notations of `set` whose name fits `typed`, `limit` at most.
///
/// A candidate inserts the name of the notation; its detail is the symbol as written for
/// Typst and the description in `language` (in the default language of the set when not
/// translated, or when `language` is empty).
pub fn notations(set: &NotationSet, typed: &str, language: &str, limit: usize) -> Vec<Candidate> {
    let all = set.notations.iter().map(|n| Candidate::named(&n.name, notation_detail(set, n, language)));
    ranked(all, typed, false, limit)
}

/// The acronyms and abbreviations of `set` whose name or words fit `typed`, `limit` at most.
///
/// A candidate inserts the name of the acronym; its detail is the short and the long form
/// in `language`.
///
/// ```
/// use decker_science::complete;
/// use decker_science::NotationSet;
///
/// let set = NotationSet::from_toml("[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n")?;
/// let found = complete::acronyms(&set, "CF", "", 5);
/// assert_eq!(found[0].insert, "cfd");
/// assert_eq!(found[0].detail, "CFD: computational fluid dynamics");
/// # Ok::<(), decker_science::NotationError>(())
/// ```
pub fn acronyms(set: &NotationSet, typed: &str, language: &str, limit: usize) -> Vec<Candidate> {
    let all = set.acronyms.iter().map(|a| Candidate::named(&a.name, acronym_detail(set, a, language)));
    ranked(all, typed, true, limit)
}

/// The entries of a bibliography whose key, author, year or title fits `typed`, `limit` at most.
///
/// A candidate inserts the key; its detail is the first author, the year and the title.
///
/// ```
/// use decker_science::{complete, BibFile};
///
/// let bib = BibFile::parse("@book{knuth1984, title = {The {\\TeX}book}, author = {Donald E. Knuth}, year = 1984}");
/// let found = complete::references(&bib, "kn", 5);
/// assert_eq!(found[0].insert, "knuth1984");
/// assert_eq!(found[0].detail, "Knuth, 1984, The TeXbook");
/// ```
pub fn references(bib: &BibFile, typed: &str, limit: usize) -> Vec<Candidate> {
    entries(bib.entries(), typed, limit)
}

/// The entries given that fit `typed`, `limit` at most, as [`references`] gives them:
/// for entries that are not all those of one file.
pub fn entries<'a>(entries: impl IntoIterator<Item = &'a BibEntry>, typed: &str, limit: usize) -> Vec<Candidate> {
    ranked(entries.into_iter().map(|entry| Candidate::named(&entry.key, entry_detail(entry))), typed, true, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A set with the notations named, each with the symbol `x`.
    fn set_of(names: &[&str]) -> NotationSet {
        let sections: Vec<String> = names.iter().map(|name| format!("[notations.{name}]\nsymbol = 'x'\n")).collect();
        NotationSet::from_toml(&sections.join("")).expect("the test's notation file is valid")
    }

    /// The labels of candidates, in order.
    fn labels(candidates: &[Candidate]) -> Vec<&str> {
        candidates.iter().map(|candidate| candidate.label.as_str()).collect()
    }

    #[test]
    fn names_that_start_with_the_typed_text_come_before_those_that_contain_it() {
        let set = set_of(&["velocity", "level", "elevation", "pressure", "eleven"]);
        let found = notations(&set, "el", "", 10);
        assert_eq!(labels(&found), ["elevation", "eleven", "level", "velocity"]);
        let found = notations(&set, "e", "", 10);
        assert_eq!(labels(&found), ["elevation", "eleven", "level", "pressure", "velocity"]);
    }

    #[test]
    fn matching_and_ordering_ignore_case() {
        let set = set_of(&["Re", "beta", "Alpha", "re", "RE"]);
        assert_eq!(labels(&notations(&set, "", "", 10)), ["Alpha", "beta", "RE", "Re", "re"]);
        assert_eq!(labels(&notations(&set, "RE", "", 10)), ["RE", "Re", "re"]);
        assert_eq!(labels(&notations(&set, "LPH", "", 10)), ["Alpha"]);
    }

    #[test]
    fn no_more_candidates_than_asked_for_and_the_best_are_kept() {
        let set = set_of(&["zeta", "theta", "eta", "beta"]);
        assert_eq!(labels(&notations(&set, "eta", "", 2)), ["eta", "beta"]);
        assert!(notations(&set, "eta", "", 0).is_empty());
        assert!(notations(&set, "omega", "", 10).is_empty());
    }

    #[test]
    fn a_prefixed_name_is_matched_as_written() {
        let set = set_of(&["blq.thickness", "thickness"]);
        assert_eq!(labels(&notations(&set, "thick", "", 10)), ["thickness", "blq.thickness"]);
        assert_eq!(labels(&notations(&set, "blq.", "", 10)), ["blq.thickness"]);
    }

    #[test]
    fn the_detail_of_a_notation_is_its_symbol_and_its_description_in_the_language() {
        let set = NotationSet::from_toml(
            "languages = ['en', 'fr']\n\
             [notations.velocity]\nsymbol = { latex = '\\vec{u}', typst = 'arrow(u)' }\n\
             description = { en = 'Velocity', fr = 'Vitesse' }\n\
             [notations.viscosity]\nsymbol = 'nu'\ndescription = 'Viscosity'\n\
             [notations.vorticity]\nsymbol = 'omega'\n",
        )
        .unwrap();
        let details = |language: &str| -> Vec<String> {
            notations(&set, "v", language, 10).into_iter().map(|candidate| candidate.detail).collect()
        };
        assert_eq!(details("fr"), ["arrow(u): Vitesse", "nu: Viscosity", "omega"]);
        assert_eq!(details("en"), ["arrow(u): Velocity", "nu: Viscosity", "omega"]);
        assert_eq!(details("de"), details(""), "an unknown language is the default one");
        assert_eq!(notations(&set, "v", "", 1)[0].insert, "velocity");
    }

    #[test]
    fn acronyms_and_abbreviations_are_offered_with_their_two_forms() {
        let set = NotationSet::from_toml(
            "languages = ['en', 'fr']\n\
             [acronyms.cfd]\nshort = { en = 'CFD', fr = 'MFN' }\n\
             long = { en = 'computational fluid dynamics', fr = 'mécanique des fluides numérique' }\n\
             [acronyms.les]\nshort = 'LES'\nlong = 'large-eddy simulation'\n\
             [abbreviations.cf]\nshort = 'cf.'\nlong = 'compare'\n",
        )
        .unwrap();
        let found = acronyms(&set, "c", "fr", 10);
        assert_eq!(labels(&found), ["cf", "cfd"]);
        assert_eq!(found[0].detail, "cf.: compare");
        assert_eq!(found[1].detail, "MFN: mécanique des fluides numérique");
        assert_eq!(labels(&acronyms(&set, "E", "", 10)), ["les"]);
    }

    #[test]
    fn bibliography_entries_are_offered_by_key_with_author_year_and_title() {
        let bib = BibFile::parse(
            "@article{smith2020, author = {Smith, Ann and Doe, Jo}, title = {Deep {W}ater}, year = 2020}\n\
             @book{Knuth1984, author = {Donald E. Knuth}, title = {The Book}, date = {1984-05-01}}\n\
             @misc{asmith, title = {Only a title}}\n\
             @misc{bare}\n",
        );
        let found = references(&bib, "smith", 10);
        assert_eq!(labels(&found), ["smith2020", "asmith"]);
        assert_eq!(found[0].detail, "Smith, 2020, Deep Water");
        assert_eq!(found[1].detail, "Only a title");
        let found = references(&bib, "k", 10);
        assert_eq!((found[0].insert.as_str(), found[0].detail.as_str()), ("Knuth1984", "Knuth, 1984, The Book"));
        assert_eq!(references(&bib, "bare", 10)[0].detail, "");
        assert_eq!(labels(&references(&bib, "", 2)), ["asmith", "bare"]);
    }

    #[test]
    fn an_entry_is_found_by_words_of_its_title_after_those_found_by_their_key() {
        let bib = BibFile::parse(
            "@article{smith2020, author = {Smith, Ann}, title = {Écume on Deep {W}ater}, year = 2020}\n\
             @misc{water1, title = {Rain}}\n",
        );
        assert_eq!(labels(&references(&bib, "water", 10)), ["water1", "smith2020"]);
        assert_eq!(labels(&references(&bib, "smith ecume", 10)), ["smith2020"]);
        assert!(references(&bib, "deep rain", 10).is_empty());
        let set = NotationSet::from_toml("[notations.flow]\nsymbol = 'u'\ndescription = 'Speed'\n").unwrap();
        assert!(notations(&set, "speed", "", 10).is_empty(), "in a formula, only the name is typed");
    }
}
