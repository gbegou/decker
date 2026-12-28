//! The command behind editing as source: make the document the one that was typed.
//!
//! A person can edit a document as its source (Markdown with Typst formulas). The text
//! they typed is read as a whole new document; [`Editor::rewrite`] then changes the
//! open document into it. It does so with ordinary operations, as few as it can, so
//! that:
//!
//! - it is one step that undo takes back, like any command;
//! - the blocks that did not change keep their identity: the caret in the pages, the
//!   pages already drawn, whatever refers to a block stay good.
//!
//! # How the two documents are compared
//!
//! The blocks are lined up as for a comparison of versions (`diff/align.rs`): those
//! exactly the same in both are found first. Between two of them, the blocks that are
//! gone and the blocks that are new are paired in order: the first old one *becomes*
//! the first new one (it keeps its id and takes the new content), and so on. A
//! paragraph that was edited is therefore one block that changed, not one removed and
//! one added. Old blocks left over are removed, new ones left over are inserted.

use super::{Change, EditError, Editor};
use crate::block::{Block, BlockId};
use crate::diff::{align, Step};
use crate::document::Document;
use crate::operation::Operation;

impl Editor<'_> {
    /// Changes the document into `wanted`: its blocks, its title block, its layout and
    /// its comments.
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use decker_doc::{BlockKind, Document, Paragraph};
    /// use decker_text::Text;
    ///
    /// let paragraph = |words: &str| BlockKind::Paragraph(Paragraph { text: Text::plain(words) });
    /// let mut document = Document::new();
    /// let first = document.push(paragraph("One."));
    /// let second = document.push(paragraph("Two."));
    ///
    /// // The document as typed in the source: the second paragraph was edited.
    /// let mut wanted = Document::new();
    /// wanted.push(paragraph("One."));
    /// wanted.push(paragraph("Two and a half."));
    ///
    /// let change = Editor::new(&mut document, Stamp::default()).rewrite(&wanted)?;
    /// // Both blocks are the ones they were; the second has its new text.
    /// assert_eq!(document.blocks()[0].id, first);
    /// assert_eq!(document.blocks()[1].id, second);
    /// assert_eq!(document.blocks()[1].kind, paragraph("Two and a half."));
    ///
    /// // One step takes it all back.
    /// document.apply_all(change.undo)?;
    /// assert_eq!(document.blocks()[1].kind, paragraph("Two."));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// The change is not tracked: the source shows tracked changes as marks the person
    /// can write and remove themselves.
    ///
    /// # Errors
    ///
    /// None is expected: the operations are made from the document itself. The
    /// `Result` is that of every command.
    pub fn rewrite(&mut self, wanted: &Document) -> Result<Change, EditError> {
        self.rewrite_as("Edit source", wanted)
    }

    /// The same as [`Editor::rewrite`], under the name the Edit menu gives to the step.
    pub(super) fn rewrite_as(&mut self, name: &str, wanted: &Document) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        if self.document.meta != wanted.meta {
            operations.push(Operation::SetMetadata { meta: Box::new(wanted.meta.clone()) });
        }
        if self.document.layout != wanted.layout {
            operations.push(Operation::SetLayout { layout: Box::new(wanted.layout.clone()) });
        }
        operations.extend(self.blocks_into(wanted.blocks()));
        operations.extend(self.comments_into(wanted));
        if self.document.proposals != wanted.proposals {
            operations.push(Operation::SetProposals { proposals: wanted.proposals.clone() });
        }
        if self.document.differences != wanted.differences {
            operations.push(Operation::SetDifferences { differences: wanted.differences.clone() });
        }
        self.commit(name, operations, None)
    }

    /// The operations that turn the blocks of the document into `new`.
    fn blocks_into(&mut self, new: &[Block]) -> Vec<Operation> {
        // A copy, so that the document can hand out new ids while its old blocks are
        // being read.
        let old = self.document.blocks().to_vec();
        let steps = align(&old, new, |a, b| a.kind == b.kind && a.attrs == b.attrs);
        let mut operations = Vec::new();
        // The rank, in the document as the operations leave it, of the next block.
        let mut rank = 0;
        // The blocks gone and the blocks new since the last block that is the same.
        let (mut removed, mut added): (Vec<&Block>, Vec<&Block>) = (Vec::new(), Vec::new());
        for step in steps {
            match step {
                Step::Removed(a) => removed.push(&old[a]),
                Step::Added(b) => added.push(&new[b]),
                Step::Same(..) => {
                    operations.extend(self.stretch_into(&removed, &added, &mut rank));
                    removed.clear();
                    added.clear();
                    rank += 1;
                }
            }
        }
        operations.extend(self.stretch_into(&removed, &added, &mut rank));
        operations
    }

    /// The operations for a stretch where the documents differ: `removed` is what the
    /// document has there, `added` what it must have. `rank` is where the stretch
    /// starts, and is moved to where it ends.
    fn stretch_into(&mut self, removed: &[&Block], added: &[&Block], rank: &mut usize) -> Vec<Operation> {
        let mut operations = Vec::new();
        let paired = removed.len().min(added.len());
        // An old block becomes the new block at the same place of the stretch.
        for (old, new) in removed.iter().zip(added) {
            if old.kind != new.kind {
                operations.push(Operation::SetKind { block: old.id, kind: new.kind.clone() });
            }
            if old.attrs != new.attrs {
                operations.push(Operation::SetAttrs { block: old.id, attrs: new.attrs.clone() });
            }
            *rank += 1;
        }
        for old in &removed[paired..] {
            operations.push(Operation::RemoveBlock { block: old.id });
        }
        for new in &added[paired..] {
            // The id a block has in `wanted` means nothing here: it gets one of this
            // document.
            let block = Block { id: BlockId(self.document.fresh_id()), ..(*new).clone() };
            operations.push(Operation::InsertBlock { index: *rank, block });
            *rank += 1;
        }
        operations
    }

    /// The operations that turn the comments of the document into those of `wanted`.
    fn comments_into(&self, wanted: &Document) -> Vec<Operation> {
        let (old, new) = (&self.document.comments, &wanted.comments);
        let gone = old.iter().filter(|comment| !new.iter().any(|kept| kept.id == comment.id));
        let put = new.iter().filter(|comment| !old.contains(comment));
        gone.map(|comment| Operation::RemoveComment { id: comment.id })
            .chain(put.map(|comment| Operation::PutComment { comment: comment.clone() }))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use crate::block::BlockKind;
    use crate::edit::{Editor, Stamp};
    use crate::{Document, Equation, Heading, Paragraph};

    /// A paragraph with these words.
    fn paragraph(words: &str) -> BlockKind {
        BlockKind::Paragraph(Paragraph { text: Text::plain(words) })
    }

    /// A document with these blocks.
    fn document(kinds: &[BlockKind]) -> Document {
        let mut document = Document::new();
        for kind in kinds {
            document.push(kind.clone());
        }
        document
    }

    /// The kinds of the blocks of a document.
    fn kinds(document: &Document) -> Vec<BlockKind> {
        document.blocks().iter().map(|block| block.kind.clone()).collect()
    }

    #[test]
    fn a_block_added_in_the_middle_leaves_its_neighbours_as_they_are() {
        let mut before = document(&[paragraph("One."), paragraph("Three.")]);
        let ids: Vec<_> = before.blocks().iter().map(|block| block.id).collect();
        let wanted = document(&[paragraph("One."), paragraph("Two."), paragraph("Three.")]);

        Editor::new(&mut before, Stamp::default()).rewrite(&wanted).expect("rewritten");

        assert_eq!(kinds(&before), kinds(&wanted));
        assert_eq!(before.blocks()[0].id, ids[0]);
        assert_eq!(before.blocks()[2].id, ids[1]);
        assert!(!ids.contains(&before.blocks()[1].id), "the new block has an id of its own");
    }

    #[test]
    fn a_block_can_change_kind_and_others_go_in_one_step_that_undo_takes_back() {
        let equation = BlockKind::Equation(Equation { source: "x".into(), ..Equation::default() });
        let start = [paragraph("Title"), paragraph("Words."), equation, paragraph("End.")];
        let mut before = document(&start);
        let first = before.blocks()[0].id;
        let heading = BlockKind::Heading(Heading { level: 1, text: Text::plain("Title"), ..Heading::default() });
        let wanted = document(&[heading, paragraph("End.")]);

        let change = Editor::new(&mut before, Stamp::default()).rewrite(&wanted).expect("rewritten");
        assert_eq!(kinds(&before), kinds(&wanted));
        assert_eq!(before.blocks()[0].id, first, "the paragraph became the heading");

        before.apply_all(change.undo).expect("undone");
        assert_eq!(kinds(&before), start);
    }

    #[test]
    fn the_title_block_follows_and_the_same_document_needs_nothing() {
        let mut before = document(&[paragraph("One.")]);
        let mut wanted = before.clone();
        let nothing = Editor::new(&mut before, Stamp::default()).rewrite(&wanted).expect("rewritten");
        assert!(nothing.undo.operations.is_empty());

        wanted.meta.title = Text::plain("A title");
        Editor::new(&mut before, Stamp::default()).rewrite(&wanted).expect("rewritten");
        assert_eq!(before.meta.title.to_plain(), "A title");
    }
}
