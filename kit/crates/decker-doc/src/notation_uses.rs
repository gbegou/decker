//! Where the notations and acronyms of a document are used: in its formulas and its text.
//!
//! The panel of notations lists these places, and goes to them. Those inside texts are found by
//! `spots.rs`, as they are for renaming; the displayed formulas are blocks, and are read here.

use decker_science::notations::formula_words;
use decker_text::InlineKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::BlockKind;
use crate::document::{Document, Position};
use crate::spots::Spot;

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

impl Document {
    /// Every formula in a line and every acronym of the document, in reading order. The
    /// displayed formulas are not here: they are blocks, not text.
    pub(crate) fn notation_spots(&self) -> Vec<Spot> {
        self.spots(|kind| matches!(kind, InlineKind::Math(_) | InlineKind::Acronym(_)))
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
        let mut spots = self.notation_spots().into_iter().peekable();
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
            while let Some(spot) = spots.next_if(|spot| spot.at.block == block.id) {
                let at = spot.at;
                match &spot.inline.kind {
                    InlineKind::Math(math) => {
                        for word in formula_words(&math.source).into_iter().filter(|word| known(&word.text)) {
                            let context = short(&math.source);
                            uses.push(NotationUse { name: word.text, kind: UseKind::Formula, at: at.clone(), context });
                        }
                    }
                    InlineKind::Acronym(acronym) => {
                        let (name, context) = (acronym.key.clone(), spot.context);
                        uses.push(NotationUse { name, kind: UseKind::Acronym, at, context });
                    }
                    _ => {}
                }
            }
        }
        uses
    }
}
