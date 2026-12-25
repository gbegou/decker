//! What the field of a label needs of an open document: the label decker would give, and
//! whether a name is free.

use decker_doc::edit::{EditError, LabelError};
use decker_doc::{BlockId, BlockKind};
use serde::Serialize;
use ts_rs::TS;

use super::OpenDocument;
use crate::label_names::{suggested, suggested_for_panel};

/// The labels decker would give to a block that has none, shown in gray in the empty field.
/// They are written in the document only when something refers to the block.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct LabelHints {
    /// The one of the block; empty for a block that prints no number.
    pub block: String,
    /// Those of the panels of a figure, in their order; empty for anything else.
    pub panels: Vec<String>,
}

impl OpenDocument {
    /// The labels decker would give to a block and to the panels it has.
    pub fn label_hints(&self, id: BlockId) -> LabelHints {
        let block = suggested(&self.document, self.others(), &self.companions).remove(&id).unwrap_or_default();
        let Some(found) = self.document.block(id) else { return LabelHints::default() };
        let figure = found.attrs.label.as_ref().unwrap_or(&block);
        let panels = match &found.kind {
            BlockKind::Figure(whole) => {
                (0..whole.pictures.len()).map(|rank| suggested_for_panel(figure, rank)).collect()
            }
            _ => Vec::new(),
        };
        LabelHints { block, panels }
    }

    /// Refuses a label that is the name of an entry or of an acronym: they are written
    /// `@name` too, and one of the two could not be reached any more.
    pub(super) fn check_name(&self, label: &str) -> Result<(), EditError> {
        let cited = self.companions.bibliography.iter().any(|file| file.keys.contains(label));
        let name = match (cited, self.companions.acronyms().contains(label)) {
            (true, _) => "a citation key",
            (_, true) => "an acronym",
            _ => return Ok(()),
        };
        Err(LabelError::Named { label: label.to_string(), name }.into())
    }
}
