//! Several changes worked out one after the other, then made as one command.
//!
//! A program that edits a document (an assistant, see `docs/manual/src/assistant.md`) asks for many
//! changes in one go: "replace this paragraph, add a figure after it, move that section".
//! Each change must see the ones before it, and either all of them are made or none. So
//! they are first made on a copy, the [`Draft`], which keeps the operations it was given.
//! When every change went well the draft is handed to the [`Editor`], which either makes
//! the same operations on the document ([`Editor::make`]) or shows them as tracked changes
//! for a person to accept ([`Editor::propose`]). Undo takes the whole back in one step.

use super::{Change, EditError, Editor};
use crate::block::{Block, BlockAttrs, BlockKind};
use crate::document::Document;
use crate::operation::{Operation, OperationError};

/// A copy of a document that is being changed, with the operations made on it so far.
///
/// ```
/// use decker_doc::edit::{Draft, Editor, Stamp};
/// use decker_doc::{BlockAttrs, BlockKind, Document, Operation, Paragraph};
/// use decker_text::Text;
///
/// let paragraph = |words: &str| BlockKind::Paragraph(Paragraph { text: Text::plain(words) });
/// let mut document = Document::new();
/// document.push(paragraph("One."));
///
/// let mut draft = Draft::of(&document);
/// let block = draft.new_block(BlockAttrs::default(), paragraph("Two."));
/// draft.apply(Operation::InsertBlock { index: 1, block })?;
/// assert_eq!(document.blocks().len(), 1, "nothing is changed yet");
///
/// let change = Editor::new(&mut document, Stamp::default()).make("Add a paragraph", draft)?;
/// assert_eq!(document.blocks().len(), 2);
/// document.apply_all(change.undo)?;
/// assert_eq!(document.blocks().len(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct Draft {
    /// The copy, as the operations left it.
    document: Document,
    /// The operations made, in order.
    operations: Vec<Operation>,
}

impl Draft {
    /// A draft that starts as the document is.
    pub fn of(document: &Document) -> Draft {
        Draft { document: document.clone(), operations: Vec::new() }
    }

    /// The document as the draft has it now.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Whether nothing was done yet.
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    /// A block with an identity nothing in the document has, for
    /// [`Operation::InsertBlock`].
    pub fn new_block(&mut self, attrs: BlockAttrs, kind: BlockKind) -> Block {
        self.document.new_block(attrs, kind)
    }

    /// Makes one change on the copy.
    ///
    /// # Errors
    ///
    /// [`OperationError`] when it does not apply; the draft is then as it was.
    pub fn apply(&mut self, operation: Operation) -> Result<(), OperationError> {
        self.document.apply(operation.clone())?;
        self.operations.push(operation);
        Ok(())
    }
}

impl Editor<'_> {
    /// Makes the changes of a draft of this document, as one command called `name`.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the document is no longer the one the draft was made of and an
    /// operation does not apply; nothing is changed then.
    pub fn make(&mut self, name: &str, draft: Draft) -> Result<Change, EditError> {
        self.commit(name, draft.operations, None)
    }

    /// Shows the changes of a draft as tracked changes, signed by whoever edits: the
    /// document says what is added and what is removed, and a person accepts or rejects
    /// each. One command called `name`. A change of the layout waits too, beside the document (see
    /// [`crate::LayoutProposal`]), and so does one of what a reader sees of the title block (see
    /// [`Editor::propose_metadata`]).
    ///
    /// # Errors
    ///
    /// As [`Editor::make`].
    pub fn propose(&mut self, name: &str, draft: &Draft) -> Result<Change, EditError> {
        let mut compared = crate::diff(self.document, &draft.document, &self.stamp);
        compared.proposals = self.document.proposals_with(&draft.document.layout, name, &self.stamp);
        compared.layout.clone_from(&self.document.layout);
        let (now, lines) = self.document.proposed_lines(&draft.document.meta, &self.stamp);
        compared.meta = now;
        compared.add_differences(lines);
        self.rewrite_as(name, &compared)
    }
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::*;
    use crate::block::Paragraph;
    use crate::edit::{Decision, Scope, Stamp};

    /// A paragraph with these words.
    fn paragraph(words: &str) -> BlockKind {
        BlockKind::Paragraph(Paragraph { text: Text::plain(words) })
    }

    /// The words of each block.
    fn words(document: &Document) -> Vec<String> {
        let body = crate::Part::Body;
        document.blocks().iter().filter_map(|block| block.kind.text(&body)).map(Text::to_plain).collect()
    }

    #[test]
    fn a_proposal_changes_nothing_until_it_is_accepted() {
        let mut document = Document::new();
        let first = document.push(paragraph("Deep water is cold in winter."));
        document.push(paragraph("The end."));
        let before = document.clone();
        let mut draft = Draft::of(&document);
        draft
            .apply(Operation::SetKind { block: first, kind: paragraph("Deep water is warm in winter.") })
            .expect("the block is there");

        let stamp = Stamp { author: "Helper".into(), date: "2026-12-07T10:00:00Z".into() };
        let mut editor = Editor::new(&mut document, stamp);
        let change = editor.propose("Propose", &draft).expect("proposed");
        assert_eq!(crate::review(&document).changes[0].revision.author, "Helper");

        let mut accepted = document.clone();
        Editor::new(&mut accepted, Stamp::default()).decide(&Scope::All, Decision::Accept).expect("accepted");
        assert_eq!(words(&accepted), ["Deep water is warm in winter.", "The end."]);
        let mut rejected = document.clone();
        Editor::new(&mut rejected, Stamp::default()).decide(&Scope::All, Decision::Reject).expect("rejected");
        assert_eq!(words(&rejected), words(&before));

        document.apply_all(change.undo).expect("undone");
        assert_eq!(document, before);
    }
}
