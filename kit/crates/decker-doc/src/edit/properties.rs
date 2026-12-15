//! Commands on a block as a whole: what an inspector changes.
//!
//! The panel of a figure (its picture, its width), of an equation (its formula), of a
//! code listing (its language) changes fields of the block that are not text typed in the
//! page. It does so by giving the block's new content whole.

use super::{Change, EditError, Editor};
use crate::block::{BlockAttrs, BlockId, BlockKind};
use crate::operation::Operation;

impl Editor<'_> {
    /// Replaces what a block holds. To change one field, copy the kind of the block,
    /// change the field, and give the copy:
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Stamp};
    /// use decker_doc::{BlockKind, Document, Equation};
    ///
    /// let mut document = Document::new();
    /// let block = document.push(BlockKind::Equation(Equation { source: "E = m".into(), ..Equation::default() }));
    ///
    /// let mut kind = document.block(block).unwrap().kind.clone();
    /// if let BlockKind::Equation(equation) = &mut kind {
    ///     equation.source = "E = m c^2".into();
    /// }
    /// Editor::new(&mut document, Stamp::default()).change_block(block, kind)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// The change is not tracked: it is seen by comparing versions.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn change_block(&mut self, block: BlockId, kind: BlockKind) -> Result<Change, EditError> {
        self.find(block)?;
        self.commit("Change the block", vec![Operation::SetKind { block, kind }], None)
    }

    /// Replaces the attributes of a block: its label, whether it is set across the
    /// columns or on a landscape page. Given whole, like [`Editor::change_block`].
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn change_attrs(&mut self, block: BlockId, attrs: BlockAttrs) -> Result<Change, EditError> {
        self.find(block)?;
        self.commit("Change the block", vec![Operation::SetAttrs { block, attrs }], None)
    }

    /// Sets the language of a whole block (a tag such as `fr`, or `zxx` for "do not
    /// check"), or removes it with `None` so that the block takes the language of the
    /// document. Only the language changes; the other attributes stay.
    ///
    /// The words of a run of the block with a language of their own keep it. To set the
    /// language of some words, use [`Editor::restyle`] with
    /// [`decker_text::StyleChange::Language`].
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn set_block_language(&mut self, block: BlockId, language: Option<String>) -> Result<Change, EditError> {
        let mut attrs = self.find(block)?.1.attrs.clone();
        attrs.language = language;
        self.commit("Language of the block", vec![Operation::SetAttrs { block, attrs }], None)
    }
}
