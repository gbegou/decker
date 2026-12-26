//! Where the entries of a bibliography are cited in a document.
//!
//! The bibliography panel lists them and goes to them. They are found by `spots.rs`, as they are
//! for renaming a key.

use decker_text::InlineKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::document::{Document, Position};

/// One citation of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct CitationUse {
    /// The key of the entry cited.
    pub key: String,
    /// Where the citation stands: a place a caret can be put at.
    pub at: Position,
    /// The words around it, for a list to show: a few words before, then the citation as
    /// `@key`, then a few words after.
    pub context: String,
}

impl Document {
    /// Every use of an entry: one for each entry of each citation, in reading order. A
    /// citation of several entries is listed once for each.
    ///
    /// ```
    /// use decker_doc::{BlockKind, Document, Paragraph};
    /// use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind, Text};
    ///
    /// let mut document = Document::new();
    /// let item = |key: &str| CitationItem { key: key.into(), ..CitationItem::default() };
    /// let citation = Citation { items: vec![item("a"), item("b")], form: CitationForm::default() };
    /// let text = Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))]);
    /// document.push(BlockKind::Paragraph(Paragraph { text }));
    /// let keys: Vec<String> = document.citation_uses().into_iter().map(|used| used.key).collect();
    /// assert_eq!(keys, ["a", "b"]);
    /// ```
    pub fn citation_uses(&self) -> Vec<CitationUse> {
        let mut uses = Vec::new();
        for spot in self.spots(|kind| matches!(kind, InlineKind::Citation(_))) {
            let InlineKind::Citation(citation) = &spot.inline.kind else { continue };
            for item in &citation.items {
                uses.push(CitationUse { key: item.key.clone(), at: spot.at.clone(), context: spot.context.clone() });
            }
        }
        uses
    }
}
