//! Completion: what the editor offers while a name is being typed.
//!
//! After `@`, a person is naming something: a figure or a section by its label, a work
//! of the bibliography by its key, an acronym. In a formula, a name may be one of the
//! notations. Each offer says which it is ([`Offered`]), since choosing it does not
//! insert the same element.
//!
//! The lists themselves come from `decker_science::complete`; this module adds the
//! labels of the document and puts the lists together.

use decker_doc::Document;
use decker_science::bib::BibSource;
use decker_science::{complete, Candidate};
use decker_text::{
    Acronym, AcronymForm, CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Reference,
    ReferenceForm, Text,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;
use crate::labels::{labels, unlabelled};

/// What an offer names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Offered {
    /// Something of the document that has a label: choosing it inserts a
    /// cross-reference.
    Label,
    /// Something of the document that could have a label and has none: choosing it gives
    /// it the label offered, then inserts the cross-reference.
    Unlabelled,
    /// A work of the bibliography: a citation.
    Work,
    /// An acronym of the notations.
    Acronym,
    /// A notation: its name, in a formula.
    Notation,
    /// A work that is only in the person's master library: choosing it copies the work
    /// into the bibliography, then cites it.
    LibraryWork,
}

/// One thing the editor offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Offer {
    /// What it names.
    pub kind: Offered,
    /// What to show and what to insert.
    pub candidate: Candidate,
}

impl Offer {
    /// What choosing the offer puts in a text: a cross-reference, a citation, an acronym.
    /// The same in a document and on a slide.
    pub(crate) fn inline(&self) -> Inline {
        let name = self.candidate.insert.clone();
        match self.kind {
            Offered::Label | Offered::Unlabelled => {
                Inline::new(InlineKind::Reference(Reference { label: name, form: ReferenceForm::default() }))
            }
            Offered::Work | Offered::LibraryWork => {
                let items = vec![CitationItem { key: name, ..CitationItem::default() }];
                Inline::new(InlineKind::Citation(Citation { items, form: CitationForm::default() }))
            }
            Offered::Acronym => Inline::new(InlineKind::Acronym(Acronym { key: name, form: AcronymForm::default() })),
            // A notation is a name in a formula: in a line of text it is its letters.
            Offered::Notation => Inline::run(&name, CharStyle::default()),
        }
    }
}

/// Where the names offered come from. A presentation has the same ones as a document,
/// except labels: nothing on a slide is numbered.
pub struct Names<'a> {
    /// The document whose labels are offered; `None` for a presentation.
    pub document: Option<&'a Document>,
    /// The language descriptions are given in.
    pub language: &'a str,
    /// The notations and the bibliography.
    pub companions: &'a Companions,
    /// The person's master library of works, when there is one.
    pub library: Option<&'a BibSource>,
}

impl Names<'_> {
    /// What can follow `@` when `typed` has been typed after it: the labels of the
    /// document, what could have one, the acronyms, the works, then the works that are only in the person's
    /// library, `limit` of each at most.
    ///
    /// Labels come first: a document has few of them, and the person who types `@fig`
    /// wants the figures before the papers that have "fig" in their key.
    pub fn after_at(&self, typed: &str, limit: usize) -> Vec<Offer> {
        let labels = self.document.map(labels).unwrap_or_default();
        let mut offers = offers_of(Offered::Label, complete::among(labels, typed, limit));
        let others = self.document.map(unlabelled).unwrap_or_default().into_iter().map(|(_, candidate)| candidate);
        offers.extend(offers_of(Offered::Unlabelled, complete::among(others, typed, limit)));
        if let Some(notations) = &self.companions.notations {
            offers.extend(offers_of(Offered::Acronym, complete::acronyms(notations, typed, self.language, limit)));
        }
        let own = &self.companions.bibliography;
        for bibliography in own {
            offers.extend(offers_of(Offered::Work, complete::references(&bibliography.file, typed, limit)));
        }
        // With nothing typed, a library of thousands of works says nothing useful.
        if let Some(library) = self.library.filter(|_| !typed.is_empty()) {
            let others = library.entries().filter(|entry| own.iter().all(|file| file.file.entry(&entry.key).is_none()));
            offers.extend(offers_of(Offered::LibraryWork, complete::works(others, typed, limit)));
        }
        offers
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
    candidates.into_iter().map(|candidate| Offer { kind, candidate }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::Folder;
    use std::collections::BTreeSet;

    /// What is offered after `@` and what was typed, in a document with a labelled
    /// section and figure, an acronym and a work.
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
        let (document, library) = (Some(&document), Some(&library));
        let names = Names { document, language: "en", companions: &companions, library };
        let mut offers = names.after_at(typed, 10);
        offers.extend(names.in_formula(typed, 10));
        offers.into_iter().map(|offer| (offer.kind, offer.candidate.insert, offer.candidate.detail)).collect()
    }

    #[test]
    fn labels_acronyms_works_and_notations_are_offered_each_as_what_it_is() {
        let found = offered("w");
        let kinds: Vec<Offered> = found.iter().map(|(kind, ..)| *kind).collect();
        assert_eq!(kinds, [Offered::Label, Offered::Acronym, Offered::Work, Offered::LibraryWork, Offered::Notation]);
        assert_eq!(found[3].1, "wake2001", "a work the document has is not offered again");
        assert_eq!(found[0].1, "sec:waves");
        assert_eq!(found[0].2, "Section: Waves in deep water");
        assert_eq!(found[2].2, "Waterhouse, 1900, On tanks");
    }

    #[test]
    fn a_label_is_told_apart_by_the_caption_of_its_figure() {
        let found = offered("fig");
        assert_eq!(found, [(Offered::Label, "fig:tank".to_string(), "Figure: The tank seen from above.".to_string())]);
    }

    #[test]
    fn two_dollars_make_a_formula_but_not_two_prices() {
        let closed = |typed: &str| formula_closed(&Text::plain(typed), typed.chars().count());
        assert_eq!(closed("The energy $E = m c^2$"), Some((11, "E = m c^2".to_string())));
        assert_eq!(closed("from $5 to $"), None);
        assert_eq!(closed("$5$"), None);
        assert_eq!(closed("one $"), None);
    }
}
