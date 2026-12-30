//! Commands on a block as a whole: what an inspector changes.
//!
//! The panel of a figure (its picture, its width), of an equation (its formula), of a
//! code listing (its language) changes fields of the block that are not text typed in the
//! page. It does so by giving the block's new content whole.

use super::{Change, EditError, Editor};
use crate::block::{BlockAttrs, BlockId, BlockKind};
use crate::diff::retyped;
use crate::operation::Operation;
use decker_text::Change as Tracked;

/// What a block says that is no text with marks of its own: a formula, a code, the files of the pictures. The kind of
/// the block counts too, but for one kind of text made another, which is a matter of form.
fn says(kind: &BlockKind) -> Vec<&str> {
    match kind {
        BlockKind::Equation(equation) => vec!["equation", &equation.source],
        BlockKind::Code(code) => vec!["code", &code.source],
        BlockKind::Raw(raw) => vec!["raw", &raw.typst, &raw.latex],
        BlockKind::Figure(figure) => {
            std::iter::once("figure").chain(figure.pictures.iter().map(|picture| picture.source.as_str())).collect()
        }
        BlockKind::Table(_) => vec!["table"],
        BlockKind::Answer(_) => vec!["answer"],
        BlockKind::PageBreak => vec!["break"],
        BlockKind::Listing(_) => vec!["list"],
        _ => Vec::new(),
    }
}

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
    /// When changes are tracked, so is what the block says: the words of its texts that differ, and a formula, a
    /// code or a picture that is another one, which stays above, struck. Its options (a width, a level) change right
    /// away.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn change_block(&mut self, block: BlockId, kind: BlockKind) -> Result<Change, EditError> {
        let (index, found) = self.find(block)?;
        let mine = found
            .attrs
            .revision
            .as_ref()
            .is_some_and(|mark| mark.change == Tracked::Inserted && mark.author == self.stamp.author);
        if !self.tracking() || mine {
            return self.commit("Change block", vec![Operation::SetKind { block, kind }], None);
        }
        if says(&found.kind) == says(&kind) {
            let kind = self.retyped(&found.kind, kind);
            return self.commit("Change block", vec![Operation::SetKind { block, kind }], None);
        }
        let empty = matches!(&found.kind, BlockKind::Paragraph(paragraph) if paragraph.text.is_empty());
        let (mut attrs, old) = (found.attrs.clone(), found.kind.clone());
        attrs.revision = Some(self.stamp.revision(Tracked::Deleted));
        let struck = (!empty).then(|| self.document.new_block(attrs.clone(), old));
        // The block that is there becomes the new one, so whoever looks at it goes on with that.
        attrs.revision = Some(self.stamp.revision(Tracked::Inserted));
        let mut operations = vec![Operation::SetKind { block, kind }, Operation::SetAttrs { block, attrs }];
        operations.extend(struck.map(|block| Operation::InsertBlock { index, block }));
        self.commit("Change block", operations, None)
    }

    /// What a block becomes, with the words of its texts that differ from the old ones marked.
    fn retyped(&self, old: &BlockKind, mut new: BlockKind) -> BlockKind {
        // Another table has other cells: a cell cannot be told from the one that is in its place.
        if std::mem::discriminant(old) != std::mem::discriminant(&new) || old.parts() != new.parts() {
            return new;
        }
        for part in old.parts() {
            if let (Some(was), Some(is)) = (old.text(&part), new.text_mut(&part)) {
                if was != is {
                    *is = retyped(was, is, &self.stamp.author, &self.stamp.date);
                }
            }
        }
        new
    }

    /// Replaces the attributes of a block: its label, whether it is set across the
    /// columns or on a landscape page. Given whole, like [`Editor::change_block`].
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn change_attrs(&mut self, block: BlockId, attrs: BlockAttrs) -> Result<Change, EditError> {
        self.find(block)?;
        self.commit("Change block", vec![Operation::SetAttrs { block, attrs }], None)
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
        self.commit("Change language", vec![Operation::SetAttrs { block, attrs }], None)
    }

    /// Sets the tags of the editions these blocks are in; none for all of them. What a block holds goes with it.
    ///
    /// # Errors
    ///
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn set_only(&mut self, blocks: &[BlockId], only: &[String]) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        let only = crate::tags_in(only);
        for block in blocks {
            let mut attrs = self.find(*block)?.1.attrs.clone();
            attrs.set_only(only.clone());
            operations.push(Operation::SetAttrs { block: *block, attrs });
        }
        self.commit("Change editions", operations, None)
    }

    /// Gives a tag another name everywhere: on the blocks, in the editions and in its settings.
    ///
    /// # Errors
    ///
    /// [`EditError::NoTag`] when the new name is empty, or a name that decker gives a meaning to.
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<Change, EditError> {
        let to = crate::tags_in([to]).into_iter().next().ok_or(EditError::NoTag)?;
        if [from, &to].contains(&crate::Theorem::SOLUTION) {
            return Err(EditError::NoTag);
        }
        let mut meta = self.document.meta.clone();
        meta.rename_tag(from, &to);
        let mut operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
        for block in self.document.blocks() {
            let mut attrs = block.attrs.clone();
            attrs.rename_tag(from, &to);
            if !attrs.has_tags_of(&block.attrs) {
                operations.push(Operation::SetAttrs { block: block.id, attrs });
            }
        }
        self.commit("Rename tag", operations, None)
    }
}
