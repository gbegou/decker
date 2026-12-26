//! The elements of a document that name something defined elsewhere, found one by one: its
//! citations, its acronyms, the formulas in its lines.
//!
//! The panels list them and renaming changes them, both from here, so what a panel shows is what a
//! renaming reaches. They are found by reading the document again each time: nothing is kept that
//! could be out of date.

use decker_text::{Inline, InlineKind, Text};

use crate::block::{BlockId, Part};
use crate::document::{Document, Position};

/// An element found in a text: where it is, and what it holds.
#[derive(Debug, Clone)]
pub(crate) struct Spot {
    /// The place just before the element, which takes up one place of its text.
    pub at: Position,
    /// The element, copied.
    pub inline: Inline,
    /// For a citation or an acronym, the words around it, for a list to show; empty for a formula,
    /// which a list shows by itself.
    pub context: String,
}

/// About how many characters of the text on each side of an element are kept as its
/// context.
const AROUND: usize = 24;

/// The words around the place `offset` of a text, with `@key` standing for the atom there.
fn around(text: &Text, offset: usize, key: &str) -> String {
    let mut before = String::new();
    let mut after = String::new();
    let mut at = 0;
    for inline in text.inlines() {
        let piece = match &inline.kind {
            InlineKind::Run(run) => run.text.clone(),
            _ => "·".to_string(),
        };
        if at < offset {
            before.push_str(&piece);
        } else if at > offset {
            after.push_str(&piece);
        }
        at += inline.len();
    }
    let before: Vec<char> = before.chars().collect();
    let tail: String = before[before.len().saturating_sub(AROUND)..].iter().collect();
    let head: String = after.chars().take(AROUND).collect();
    format!("{tail}@{key}{head}")
}

/// Which elements are looked for. `fn(&InlineKind) -> bool` is a plain function given as a value.
type Wanted = fn(&InlineKind) -> bool;

/// Adds the elements of one text that are wanted, and those of the notes whose marks stand in it.
fn find_in(block: BlockId, part: &Part, text: &Text, wanted: Wanted, found: &mut Vec<Spot>) {
    let mut offset = 0;
    for inline in text.inlines() {
        if wanted(&inline.kind) {
            let context = match &inline.kind {
                InlineKind::Citation(citation) => {
                    let key = citation.items.first().map(|item| item.key.as_str()).unwrap_or_default();
                    around(text, offset, key)
                }
                InlineKind::Acronym(acronym) => around(text, offset, &acronym.key),
                _ => String::new(),
            };
            let at = Position { block, part: part.clone(), offset };
            found.push(Spot { at, inline: inline.clone(), context });
        }
        // A note holds a text of its own, named by where its mark stands.
        if let InlineKind::Note(note) = &inline.kind {
            let inner = Part::Note { of: Box::new(part.clone()), at: offset };
            find_in(block, &inner, &note.content, wanted, found);
        }
        offset += inline.len();
    }
}

impl Document {
    /// Every element of the document that is wanted, notes and captions included, in reading
    /// order. A displayed formula is not here: it is a block, not an element of a text.
    pub(crate) fn spots(&self, wanted: Wanted) -> Vec<Spot> {
        let mut found = Vec::new();
        for block in self.blocks() {
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    find_in(block.id, &part, text, wanted, &mut found);
                }
            }
        }
        found
    }
}
