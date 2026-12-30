//! What a text holds besides its words: its formulas, citations, references…, each with where it is.

use decker_text::{InlineKind, Text};

use crate::block::{BlockId, Part};
use crate::diagnostic::Place;
use crate::document::Document;

/// One element of a text that is not characters, with where it is.
pub struct Atom<'a> {
    /// The block.
    pub block: BlockId,
    /// The text of the block it stands in.
    pub part: Part,
    /// Its offset in that text.
    pub offset: usize,
    /// The element.
    pub kind: &'a InlineKind,
}

impl Atom<'_> {
    /// The place of the atom, for a diagnostic: the one place it takes in its text.
    pub fn place(&self) -> Place {
        Place::Text { block: self.block, part: self.part.clone(), start: self.offset, end: self.offset + 1 }
    }
}

/// Every atom of the document (formulas, citations, references…), those inside notes
/// included, in reading order.
///
/// ```
/// let document = decker_doc::format::read("As [@a].^[See $x$.]\n", &Default::default())?;
/// assert_eq!(decker_doc::atoms(&document).len(), 3);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn atoms(document: &Document) -> Vec<Atom<'_>> {
    let mut found = Vec::new();
    for block in document.blocks() {
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part) {
                atoms_of(block.id, &part, text, &mut found);
            }
        }
    }
    found
}

/// The atoms of one text, and of the notes whose marks stand in it.
fn atoms_of<'a>(block: BlockId, part: &Part, text: &'a Text, found: &mut Vec<Atom<'a>>) {
    let mut offset = 0;
    for inline in text.inlines() {
        if !matches!(inline.kind, InlineKind::Run(_)) {
            found.push(Atom { block, part: part.clone(), offset, kind: &inline.kind });
        }
        // A note holds a text of its own, named by where its mark stands. The function
        // calls itself for it: a note in a note is found the same way.
        if let InlineKind::Note(note) = &inline.kind {
            let inner = Part::Note { of: Box::new(part.clone()), at: offset };
            atoms_of(block, &inner, &note.content, found);
        }
        offset += inline.len();
    }
}
