//! What the spell checker reads of a text: its places with their languages, the texts of a
//! block of a document, and the names that are always right (those of the notations, the
//! bibliography and the title block, which documents and presentations both have).

use decker_doc::{Block, Metadata, Part};
use decker_text::{Change, InlineKind, Text};

use crate::companions::Companions;

/// One place of a text, as the checker sees it.
pub(crate) struct Place {
    /// The character, or a space when the place is not language.
    pub character: char,
    /// The language, as an index in [`Places::languages`]; `None` when the place is not
    /// language (an atom, code, deleted text).
    pub language: Option<usize>,
}

/// The places of a text, one for each place of the text, so that an offset in this list is
/// an offset in the document.
pub(crate) struct Places {
    /// The places, in order.
    pub list: Vec<Place>,
    /// The languages found, each once, in the order met.
    pub languages: Vec<String>,
}

/// The places of a text. The language of a run is its own, else its block's, else the
/// document's (`en` when that is empty).
pub(crate) fn places_of(text: &Text, block_language: Option<&str>, document_language: &str) -> Places {
    let document_language = if document_language.is_empty() { "en" } else { document_language };
    let mut places = Places { list: Vec::new(), languages: Vec::new() };
    for inline in text.inlines() {
        let deleted = inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted);
        match &inline.kind {
            InlineKind::Run(run) => {
                let language = if deleted || run.style.code {
                    None
                } else {
                    let tag = run.style.language.as_deref().or(block_language).unwrap_or(document_language);
                    Some(index_of(&mut places.languages, tag))
                };
                places.list.extend(run.text.chars().map(|character| Place { character, language }));
            }
            // A line break and every atom (formula, citation, reference, acronym, note
            // mark) take one place and are not language.
            _ => places.list.push(Place { character: ' ', language: None }),
        }
    }
    places
}

/// The index of a tag in a list, added at the end when it is not there.
fn index_of(languages: &mut Vec<String>, tag: &str) -> usize {
    if let Some(index) = languages.iter().position(|known| known == tag) {
        return index;
    }
    languages.push(tag.to_string());
    languages.len() - 1
}

/// The texts of a block that are language, with their parts: the body, the caption, the
/// cells, and the content of each note, in reading order.
pub(crate) fn texts_of(block: &Block) -> Vec<(Part, &Text)> {
    let mut found = Vec::new();
    for part in block.kind.parts() {
        if let Some(text) = block.kind.text(&part) {
            with_notes(part, text, &mut found);
        }
    }
    found
}

/// Adds a text, then the notes whose marks stand in it.
fn with_notes<'a>(part: Part, text: &'a Text, found: &mut Vec<(Part, &'a Text)>) {
    found.push((part.clone(), text));
    let mut place = 0;
    for inline in text.inlines() {
        if let InlineKind::Note(note) = &inline.kind {
            with_notes(Part::Note { of: Box::new(part.clone()), at: place }, &note.content, found);
        }
        place += inline.len();
    }
}

/// The words that are right whatever the language: the names and acronyms of the
/// notations, the authors of the bibliography, the authors of the title block. Sorted,
/// without repeats.
pub(crate) fn known_names(meta: &Metadata, companions: &Companions) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Some(notations) = &companions.notations {
        names.extend(notations.notations.iter().map(|notation| notation.name.clone()));
        for acronym in &notations.acronyms {
            names.push(acronym.name.clone());
            for (_, short) in &acronym.short.0 {
                names.extend(split(&short.typst));
            }
        }
    }
    for bibliography in &companions.bibliography {
        for entry in bibliography.file.entries() {
            for field in ["author", "editor"] {
                names.extend(entry.get(field).map(split).unwrap_or_default());
            }
        }
    }
    for author in &meta.authors {
        names.extend(split(&author.name));
    }
    names.sort();
    names.dedup();
    names
}

/// The words of a name or a list of names: cut at everything that is not a letter or an
/// apostrophe.
fn split(text: &str) -> Vec<String> {
    let apostrophe = |character: char| character == '\'' || character == '\u{2019}';
    text.split(|character: char| !character.is_alphabetic() && !apostrophe(character))
        .filter(|word| word.chars().count() > 1)
        .map(str::to_string)
        .collect()
}
