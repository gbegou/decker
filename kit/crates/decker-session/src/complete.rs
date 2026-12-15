//! Completion: what the editor offers while a name is being typed.
//!
//! After `@`, a person is naming something: a figure or a section by its label, a work
//! of the bibliography by its key, an acronym. In a formula, a name may be one of the
//! notations. Each offer says which it is ([`Offered`]), since choosing it does not
//! insert the same element.
//!
//! The lists themselves come from `decker_science::complete`; this module adds the
//! labels of the document and puts the lists together.

use decker_doc::{Block, BlockKind, Document, Part};
use decker_science::{complete, Candidate};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;

/// What an offer names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Offered {
    /// Something of the document that has a label: choosing it inserts a
    /// cross-reference.
    Label,
    /// A work of the bibliography: a citation.
    Work,
    /// An acronym of the notations.
    Acronym,
    /// A notation: its name, in a formula.
    Notation,
}

/// One thing the editor offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Offer {
    /// What it names.
    pub kind: Offered,
    /// What to show and what to insert.
    pub candidate: Candidate,
}

/// What can follow `@` when `typed` has been typed after it: the labels of the
/// document, the acronyms, then the works, `limit` of each at most.
///
/// Labels come first: a document has few of them, and the person who types `@fig`
/// wants the figures before the papers that have "fig" in their key.
pub fn after_at(document: &Document, companions: &Companions, typed: &str, limit: usize) -> Vec<Offer> {
    let language = document.meta.language.as_str();
    let mut offers = offers_of(Offered::Label, complete::among(labels(document), typed, limit));
    if let Some(notations) = &companions.notations {
        offers.extend(offers_of(Offered::Acronym, complete::acronyms(notations, typed, language, limit)));
    }
    for bibliography in &companions.bibliography {
        offers.extend(offers_of(Offered::Work, complete::references(&bibliography.file, typed, limit)));
    }
    offers
}

/// The notations whose name fits what is being typed in a formula.
pub fn in_formula(document: &Document, companions: &Companions, typed: &str, limit: usize) -> Vec<Offer> {
    let Some(notations) = &companions.notations else { return Vec::new() };
    offers_of(Offered::Notation, complete::notations(notations, typed, &document.meta.language, limit))
}

/// Candidates as offers of one kind.
fn offers_of(kind: Offered, candidates: Vec<Candidate>) -> Vec<Offer> {
    candidates.into_iter().map(|candidate| Offer { kind, candidate }).collect()
}

/// Every label of the document as a candidate, with what tells it apart: the kind of
/// the block that has it and its first words.
fn labels(document: &Document) -> Vec<Candidate> {
    let mut found = Vec::new();
    for block in document.blocks() {
        let detail = describe_block(block);
        if let Some(label) = &block.attrs.label {
            found.push(Candidate { insert: label.clone(), label: label.clone(), detail: detail.clone() });
        }
        if let BlockKind::Figure(figure) = &block.kind {
            for picture in &figure.pictures {
                if let Some(label) = &picture.label {
                    let detail = format!("{detail} ({})", first_words(&picture.caption.to_plain()));
                    found.push(Candidate { insert: label.clone(), label: label.clone(), detail });
                }
            }
        }
    }
    found
}

/// A block in a few words, to name it for a person: "Figure: A wave tank seen from…".
pub fn describe_block(block: &Block) -> String {
    let kind = match &block.kind {
        BlockKind::Heading(_) => "Section",
        BlockKind::Figure(_) => "Figure",
        BlockKind::Table(_) => "Table",
        BlockKind::Equation(_) => "Equation",
        BlockKind::Code(_) => "Listing",
        BlockKind::Theorem(_) => "Theorem",
        BlockKind::Paragraph(_) => "Paragraph",
        BlockKind::ListItem(_) => "List item",
        BlockKind::Quote(_) => "Quotation",
        _ => "Block",
    };
    // An equation is told apart by its formula; anything else by its caption, or its
    // text when it has no caption.
    let words = match &block.kind {
        BlockKind::Equation(equation) => equation.source.clone(),
        kind => {
            let text = kind.text(&Part::Caption).or_else(|| kind.text(&Part::Body));
            text.map(decker_text::Text::to_plain).unwrap_or_default()
        }
    };
    if words.trim().is_empty() {
        kind.to_string()
    } else {
        format!("{kind}: {}", first_words(&words))
    }
}

/// The start of a text, cut at a few words, with "…" when something was cut.
fn first_words(text: &str) -> String {
    /// How many characters are shown at most.
    const MOST: usize = 48;
    // A formula or a citation is one odd character in the plain text: shown as "[…]".
    let text = text.trim().replace(decker_text::ATOM, "[…]");
    let text = text.as_str();
    if text.chars().count() <= MOST {
        return text.to_string();
    }
    let start: String = text.chars().take(MOST).collect();
    // Cut at the last space, so as not to end in the middle of a word.
    let cut = start.rfind(' ').unwrap_or(start.len());
    format!("{}…", start[..cut].trim_end())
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
        let mut offers = after_at(&document, &companions, typed, 10);
        offers.extend(in_formula(&document, &companions, typed, 10));
        offers.into_iter().map(|offer| (offer.kind, offer.candidate.insert, offer.candidate.detail)).collect()
    }

    #[test]
    fn labels_acronyms_works_and_notations_are_offered_each_as_what_it_is() {
        let found = offered("w");
        let kinds: Vec<Offered> = found.iter().map(|(kind, ..)| *kind).collect();
        assert_eq!(kinds, [Offered::Label, Offered::Acronym, Offered::Work, Offered::Notation]);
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
    fn long_texts_are_cut_at_a_word() {
        let cut = first_words("The quick brown fox jumps over the lazy dog and runs far away");
        assert_eq!(cut, "The quick brown fox jumps over the lazy dog and…");
    }
}
