//! Where the notations and acronyms of a document are used: in its formulas and its text.

use decker_science::notations::formula_words;
use decker_text::{Inline, InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{BlockId, BlockKind, Part};
use crate::citations::around;
use crate::document::{Document, Position};

/// What kind of use it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum UseKind {
    /// The name of a notation, written in a formula.
    Formula,
    /// An acronym in the text.
    Acronym,
}

/// One use of a notation or an acronym.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct NotationUse {
    /// The name used.
    pub name: String,
    /// How it is used.
    pub kind: UseKind,
    /// Where it stands: a place a caret can be put at.
    pub at: Position,
    /// The formula it is in, or the words around the acronym.
    pub context: String,
}

/// A formula or an acronym found in a text: where it is, and what it holds.
#[derive(Debug, Clone)]
pub(crate) struct Spot {
    /// The block.
    pub block: BlockId,
    /// The text of the block it stands in.
    pub part: Part,
    /// Its offset in that text.
    pub offset: usize,
    /// The element: a formula or an acronym.
    pub inline: Inline,
    /// The words around an acronym.
    pub context: String,
}

/// About how many characters of a formula are kept as the context of a use.
const LONGEST: usize = 60;

/// A formula shortened for a list.
fn short(source: &str) -> String {
    let flat: String = source.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > LONGEST {
        format!("{}…", flat.chars().take(LONGEST).collect::<String>())
    } else {
        flat
    }
}

/// Adds the formulas and acronyms of one text, and of the notes whose marks stand in it.
fn find_in(block: BlockId, part: &Part, text: &Text, found: &mut Vec<Spot>) {
    let mut offset = 0;
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Math(_) => {
                found.push(Spot { block, part: part.clone(), offset, inline: inline.clone(), context: String::new() });
            }
            InlineKind::Acronym(acronym) => {
                let context = around(text, offset, &acronym.key);
                found.push(Spot { block, part: part.clone(), offset, inline: inline.clone(), context });
            }
            // A note holds a text of its own, named by where its mark stands.
            InlineKind::Note(note) => {
                let inner = Part::Note { of: Box::new(part.clone()), at: offset };
                find_in(block, &inner, &note.content, found);
            }
            _ => {}
        }
        offset += inline.len();
    }
}

impl Document {
    /// Every formula in a line and every acronym of the document, in reading order. The
    /// displayed formulas are not here: they are blocks, not text.
    pub(crate) fn notation_spots(&self) -> Vec<Spot> {
        let mut found = Vec::new();
        for block in self.blocks() {
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    find_in(block.id, &part, text, &mut found);
                }
            }
        }
        found
    }

    /// Every use of a notation in a formula, and of an acronym in the text, in reading
    /// order. `known` says which words of a formula are names to report (the names of
    /// the notations); acronyms are all reported.
    ///
    /// ```
    /// use decker_doc::{BlockKind, Document, Equation};
    ///
    /// let mut document = Document::new();
    /// document.push(BlockKind::Equation(Equation { source: "velocity * t".into(), numbered: false, ..Equation::default() }));
    /// let uses = document.notation_uses(&|word| word == "velocity");
    /// assert_eq!(uses.len(), 1);
    /// assert_eq!(uses[0].name, "velocity");
    /// ```
    pub fn notation_uses(&self, known: &dyn Fn(&str) -> bool) -> Vec<NotationUse> {
        let mut uses = Vec::new();
        let spots = self.notation_spots();
        let mut spots = spots.into_iter().peekable();
        for block in self.blocks() {
            if let BlockKind::Equation(equation) = &block.kind {
                for word in formula_words(&equation.source).into_iter().filter(|word| known(&word.text)) {
                    let at = Position::body(block.id, 0);
                    uses.push(NotationUse {
                        name: word.text,
                        kind: UseKind::Formula,
                        at,
                        context: short(&equation.source),
                    });
                }
            }
            while let Some(spot) = spots.next_if(|spot| spot.block == block.id) {
                let at = Position { block: spot.block, part: spot.part.clone(), offset: spot.offset };
                match &spot.inline.kind {
                    InlineKind::Math(math) => {
                        for word in formula_words(&math.source).into_iter().filter(|word| known(&word.text)) {
                            let context = short(&math.source);
                            uses.push(NotationUse { name: word.text, kind: UseKind::Formula, at: at.clone(), context });
                        }
                    }
                    InlineKind::Acronym(acronym) => {
                        let context = spot.context.clone();
                        uses.push(NotationUse { name: acronym.key.clone(), kind: UseKind::Acronym, at, context });
                    }
                    _ => {}
                }
            }
        }
        uses
    }
}
