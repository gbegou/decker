//! Where the entries of a bibliography are cited in a document.

use decker_text::{Inline, InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{BlockId, Part};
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

/// A citation found in a text: where it is, and what it holds.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// The block.
    pub block: BlockId,
    /// The text of the block it stands in.
    pub part: Part,
    /// Its offset in that text.
    pub offset: usize,
    /// The element, a citation.
    pub inline: Inline,
    /// The words around it.
    pub context: String,
}

/// About how many characters of the text on each side of a citation are kept as its
/// context.
const AROUND: usize = 24;

/// The words around the place `offset` of a text, with `@key` standing for the atom there.
pub(crate) fn around(text: &Text, offset: usize, key: &str) -> String {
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

/// Adds the citations of one text, and of the notes whose marks stand in it, to `found`.
fn find_in(block: BlockId, part: &Part, text: &Text, found: &mut Vec<Found>) {
    let mut offset = 0;
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Citation(citation) => {
                let key = citation.items.first().map(|item| item.key.as_str()).unwrap_or_default();
                let context = around(text, offset, key);
                found.push(Found { block, part: part.clone(), offset, inline: inline.clone(), context });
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
    /// Every citation of the document, notes included, in reading order.
    pub(crate) fn citations_found(&self) -> Vec<Found> {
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
        for found in self.citations_found() {
            let InlineKind::Citation(citation) = &found.inline.kind else { continue };
            for item in &citation.items {
                let at = Position { block: found.block, part: found.part.clone(), offset: found.offset };
                uses.push(CitationUse { key: item.key.clone(), at, context: found.context.clone() });
            }
        }
        uses
    }
}
