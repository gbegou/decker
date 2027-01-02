//! Completion: what the editor offers while a name is being typed.
//!
//! After `@`, a person is naming something: a figure or a section by its label, an entry
//! of the bibliography by its key, an acronym. In a formula, a name may be one of the
//! notations. Each offer says which it is ([`Offered`]), since choosing it does not
//! insert the same element.
//!
//! The lists themselves come from `decker_science::complete`; this module adds the
//! labels of the document and puts the lists together.

use decker_doc::Document;
use decker_science::bib::{BibEntry, BibSource};
use decker_science::{complete, Candidate, NotationSet};
use decker_text::{
    Acronym, AcronymForm, CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Reference,
    ReferenceForm, Text,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;
use crate::labels::Referables;
use crate::others::Others;

/// What an offer names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Offered {
    /// Something of the document that has a label: choosing it inserts a
    /// cross-reference.
    Label,
    /// Something of the document that could have a label and has none: choosing it gives
    /// it the label offered, then inserts the cross-reference.
    Unlabelled,
    /// An entry of the bibliography: a citation.
    Entry,
    /// An acronym of the notations.
    Acronym,
    /// A notation: its name, in a formula.
    Notation,
    /// An entry that is only in the person's library: choosing it copies the entry
    /// into the bibliography, then cites it.
    LibraryEntry,
    /// An acronym that is only in the person's notation library: choosing it copies the acronym into the document, then
    /// puts it in the text.
    LibraryAcronym,
    /// A notation that is only there: the same, in a formula.
    LibraryNotation,
}

/// One thing the editor offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Offer {
    /// What it names.
    pub kind: Offered,
    /// What to show and what to insert.
    pub candidate: Candidate,
    /// For an entry, the person's summary, in Markdown: it helps to choose what to cite. Empty for
    /// none.
    #[serde(default)]
    pub summary: String,
}

/// An entry of the bibliography with what the person wrote about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct EntrySummary {
    /// Its key.
    pub key: String,
    /// Its title, as plain text.
    pub title: String,
    /// The person's summary, in Markdown.
    pub summary: String,
}

impl Offer {
    /// What choosing the offer puts in a text: a cross-reference, a citation, an acronym.
    /// The same in a document and on a slide. A notation goes in a formula (`open::notations::insertion_of`).
    pub(crate) fn inline(&self) -> Inline {
        let name = self.candidate.insert.clone();
        match self.kind {
            Offered::Label | Offered::Unlabelled => {
                Inline::new(InlineKind::Reference(Reference::to(name, ReferenceForm::default())))
            }
            Offered::Entry | Offered::LibraryEntry => {
                let items = vec![CitationItem { key: name, ..CitationItem::default() }];
                Inline::new(InlineKind::Citation(Citation { items, form: CitationForm::default() }))
            }
            Offered::Acronym | Offered::LibraryAcronym => {
                Inline::new(InlineKind::Acronym(Acronym { key: name, form: AcronymForm::default() }))
            }
            // A notation is a name in a formula: in a line of text it is its letters.
            Offered::Notation | Offered::LibraryNotation => Inline::run(&name, CharStyle::default()),
        }
    }
}

/// Where a person can find an entry to cite: what the list after `@` says when it has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Citable {
    /// The bibliography has entries.
    Entries,
    /// Only the person's library has some: they are offered once something is typed.
    InLibrary,
    /// There is none anywhere.
    Nothing,
}

/// Where the names offered come from. A presentation has the same ones as a document,
/// except labels: nothing on a slide is numbered.
pub struct Names<'a> {
    /// The document whose labels are offered; `None` for a presentation.
    pub document: Option<&'a Document>,
    /// The chapters around the document, when it is one open alone: their labels are offered too.
    pub others: Others<'a>,
    /// The language descriptions are given in.
    pub language: &'a str,
    /// The notations and the bibliography.
    pub companions: &'a Companions,
    /// The person's library of entries, when there is one.
    pub library: Option<&'a BibSource>,
    /// The person's library of notations and acronyms, when there is one.
    pub notation_library: Option<&'a NotationSet>,
}

impl Names<'_> {
    /// What can follow `@` when `typed` has been typed after it: the labels of the
    /// document, what could have one, the acronyms, the entries, the notations, then what is only in the person's
    /// libraries, `limit` of each at most.
    ///
    /// Labels come first: a document has few of them, and the person who types `@fig`
    /// wants the figures before the papers that have "fig" in their key. What is found only
    /// by a word of its caption comes after the entries: `@knuth` is the book before the
    /// figure that mentions its author.
    pub fn after_at(&self, typed: &str, limit: usize) -> Vec<Offer> {
        let (mut offers, mut by_words) = (Vec::new(), Vec::new());
        if let Some(document) = self.document {
            let referables = Referables::of(document, self.others, self.companions);
            for (kind, fitting) in [
                (Offered::Label, referables.labeled(typed, limit)),
                (Offered::Unlabelled, referables.unlabeled(typed, limit)),
            ] {
                offers.extend(offers_of(kind, fitting.by_name));
                by_words.extend(offers_of(kind, fitting.by_words));
            }
        }
        if let Some(notations) = &self.companions.notations {
            offers.extend(offers_of(Offered::Acronym, complete::acronyms(notations, typed, self.language, limit)));
        }
        let own = &self.companions.bibliography;
        for bibliography in own {
            offers.extend(offers_of(Offered::Entry, complete::references(&bibliography.file, typed, limit)));
        }
        offers.append(&mut by_words);
        offers.extend(self.notations_after_at(typed, limit));
        // With nothing typed, a library of thousands of entries says nothing useful.
        if let Some(library) = self.library.filter(|_| !typed.is_empty()) {
            let others = library.entries().filter(|entry| own.iter().all(|file| file.file.entry(&entry.key).is_none()));
            offers.extend(offers_of(Offered::LibraryEntry, complete::entries(others, typed, limit)));
        }
        for offer in offers.iter_mut().filter(|offer| matches!(offer.kind, Offered::Entry | Offered::LibraryEntry)) {
            offer.summary =
                self.summarized(&offer.candidate.insert).map(|(_, summary)| summary.to_string()).unwrap_or_default();
        }
        offers
    }

    /// The notations offered after `@`, found by their name, their symbol or the words of their description, and what
    /// only the notation library has. That only once something is typed: a library is long.
    fn notations_after_at(&self, typed: &str, limit: usize) -> Vec<Offer> {
        let mine = self.companions.notations.as_ref();
        let mut offers = Vec::new();
        if let Some(mine) = mine {
            offers
                .extend(offers_of(Offered::Notation, complete::notations_by_words(mine, typed, self.language, limit)));
        }
        if let Some(library) = self.notation_library.filter(|_| !typed.is_empty()) {
            // What the document has already, under the same name, is offered above.
            let is_new = |one: &Candidate| mine.is_none_or(|mine| mine.entry(&one.insert).is_none());
            let all = library.notations.len() + library.acronyms.len();
            let first = |found: Vec<Candidate>| found.into_iter().filter(is_new).take(limit).collect();
            let acronyms = first(complete::acronyms(library, typed, self.language, all));
            offers.extend(offers_of(Offered::LibraryAcronym, acronyms));
            let notations = first(complete::notations_by_words(library, typed, self.language, all));
            offers.extend(offers_of(Offered::LibraryNotation, notations));
        }
        offers
    }

    /// Where there are entries to cite.
    pub fn citable(&self) -> Citable {
        if self.companions.bibliography.iter().any(|file| file.file.entries().next().is_some()) {
            Citable::Entries
        } else if self.library.is_some_and(|library| library.entries().next().is_some()) {
            Citable::InLibrary
        } else {
            Citable::Nothing
        }
    }

    /// The entries of these keys that have a summary, in the same order.
    pub fn summaries(&self, keys: &[String]) -> Vec<EntrySummary> {
        let one = |key: &String| {
            let (entry, summary) = self.summarized(key)?;
            let title = decker_science::bib::plain(entry.get("title").unwrap_or(""));
            Some(EntrySummary { key: key.clone(), title, summary: summary.to_string() })
        };
        keys.iter().filter_map(one).collect()
    }

    /// An entry with its summary: its own, else the one it has in the person's library. `None`
    /// when it has neither.
    fn summarized(&self, key: &str) -> Option<(&BibEntry, &str)> {
        let own = self.companions.bibliography.iter().find_map(|file| file.file.entry(key));
        let theirs = || self.library.and_then(|library| library.entry(key));
        let found = own.filter(|entry| !entry.summary().is_empty()).or_else(theirs)?;
        Some((found, found.summary())).filter(|(_, summary)| !summary.is_empty())
    }

    /// The notations whose name fits what is being typed in a formula.
    pub fn in_formula(&self, typed: &str, limit: usize) -> Vec<Offer> {
        let Some(notations) = &self.companions.notations else { return Vec::new() };
        offers_of(Offered::Notation, complete::notations(notations, typed, self.language, limit))
    }
}

/// The formula that a `$` just typed closes: where its first `$` is, and what is between
/// the two. `None` when the `$` is only a dollar.
///
/// Many write formulas as `$x^2$` without thinking. A space beside a dollar on its inner
/// side means money ("from $5 to $6"), as in Pandoc's Markdown.
pub(crate) fn formula_closed(text: &Text, caret: usize) -> Option<(usize, String)> {
    let before: Vec<char> = text.to_plain().chars().take(caret).collect();
    let (last, inside) = before.split_last()?;
    if *last != '$' {
        return None;
    }
    let open = inside.iter().rposition(|letter| *letter == '$')?;
    let source: String = inside[open + 1..].iter().collect();
    // Something that is not a letter (a citation) cannot be in a formula.
    let sound = !source.is_empty() && source.trim() == source && !source.contains(decker_text::ATOM);
    let digits_only = source.chars().all(|letter| letter.is_ascii_digit() || ".,".contains(letter));
    (sound && !digits_only).then_some((open, source))
}

/// Candidates as offers of one kind.
fn offers_of(kind: Offered, candidates: Vec<Candidate>) -> Vec<Offer> {
    candidates.into_iter().map(|candidate| Offer { kind, candidate, summary: String::new() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::Folder;
    use std::collections::BTreeSet;

    /// What is offered after `@` and what was typed, in a document with a labeled
    /// section and figure, an acronym and an entry.
    fn offered(typed: &str) -> Vec<(Offered, String, String)> {
        let place = tempfile::tempdir().expect("a folder to write in");
        let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
        write("notations.toml", "[acronyms.wt]\nshort = 'WT'\nlong = 'wave tank'\n\n[notations.width]\nsymbol = 'b'\n");
        write("r.bib", "@book{waterhouse1900, title = {On tanks}, author = {Ann Waterhouse}, year = 1900}");
        let folder = Folder::at(place.path());
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["r.bib".to_string()]);
        let text = "# Waves in deep water {#sec:waves}\n\n![The tank seen from above.](tank.png){#fig:tank}\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let library = BibSource::parse("@book{waterhouse1900, title = {A}}\n@book{wake2001, title = {Wakes}}");
        let theirs =
            "[acronyms.wt]\nshort = 'WT'\nlong = 'another'\n\n[acronyms.wec]\nshort = 'WEC'\nlong = 'wave energy \
                      converter'\n\n[notations.weight]\nsymbol = 'W'\n";
        let theirs = NotationSet::from_toml(theirs).expect("notations");
        let notation_library = Some(&theirs);
        let (document, library) = (Some(&document), Some(&library));
        let names = Names {
            document,
            others: Others::default(),
            language: "en",
            companions: &companions,
            library,
            notation_library,
        };
        let mut offers = names.after_at(typed, 10);
        offers.extend(names.in_formula(typed, 10));
        offers.into_iter().map(|offer| (offer.kind, offer.candidate.insert, offer.candidate.detail)).collect()
    }

    #[test]
    fn labels_acronyms_entries_and_notations_are_offered_each_as_what_it_is() {
        let found = offered("w");
        let kinds: Vec<Offered> = found.iter().map(|(kind, ..)| *kind).collect();
        let after_at = [Offered::Label, Offered::Acronym, Offered::Entry, Offered::Notation, Offered::LibraryAcronym];
        let others = [Offered::LibraryNotation, Offered::LibraryEntry, Offered::Notation];
        assert_eq!(kinds, [after_at.as_slice(), &others].concat());
        assert_eq!(
            (found[4].1.as_str(), found[5].1.as_str()),
            ("wec", "weight"),
            "the document's own is not offered again"
        );
        assert_eq!(found[6].1, "wake2001", "nor an entry it has");
        let none = offered("");
        // After `@`, and in a formula.
        assert_eq!(none.iter().filter(|(kind, ..)| *kind == Offered::Notation).count(), 2, "{none:?}");
        assert!(!none.iter().any(|(kind, ..)| matches!(kind, Offered::LibraryNotation)), "{none:?}");
        assert!(!none.iter().take(4).any(|(kind, ..)| matches!(kind, Offered::LibraryAcronym)), "{none:?}");
        assert_eq!(found[0].1, "sec:waves");
        assert_eq!(found[0].2, "Section 1: Waves in deep water");
        assert_eq!(found[2].2, "Waterhouse, 1900, On tanks");
    }

    #[test]
    fn a_label_is_told_apart_by_the_caption_of_its_figure() {
        let found = offered("fig");
        assert_eq!(
            found,
            [(Offered::Label, "fig:tank".to_string(), "Figure 1: The tank seen from above.".to_string())]
        );
    }

    #[test]
    fn two_dollars_make_a_formula_but_not_two_prices() {
        let closed = |typed: &str| formula_closed(&Text::plain(typed), typed.chars().count());
        assert_eq!(closed("The energy $E = m c^2$"), Some((11, "E = m c^2".to_string())));
        assert_eq!(closed("from $5 to $"), None);
        assert_eq!(closed("$5$"), None);
        assert_eq!(closed("one $"), None);
    }

    #[test]
    fn an_entry_is_offered_with_its_summary_or_the_one_the_library_has() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let bib =
            "@book{wave1, title = {A}, comment = {Mine.}}\n@book{wave2, title = {{B} c}}\n@book{wave3, title = {C}}";
        std::fs::write(place.path().join("r.bib"), bib).expect("written");
        let folder = Folder::at(place.path());
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &["r.bib".to_string()]);
        let theirs = "@book{wave1, title = {A}, comment = {Theirs.}}\n@book{wave2, title = {B}, comment = {Read it.}}";
        let library = BibSource::parse(theirs);
        let names = Names {
            document: None,
            others: Others::default(),
            language: "en",
            companions: &companions,
            library: Some(&library),
            notation_library: None,
        };

        let offered: Vec<String> = names.after_at("wave", 10).into_iter().map(|offer| offer.summary).collect();
        assert_eq!(offered, ["Mine.", "Read it.", ""]);
        let keys = ["wave3", "wave2", "wave1", "gone"].map(str::to_string);
        let summaries = names.summaries(&keys);
        let found: Vec<(&str, &str)> = summaries.iter().map(|one| (one.key.as_str(), one.summary.as_str())).collect();
        assert_eq!(found, [("wave2", "Read it."), ("wave1", "Mine.")]);
    }
}
