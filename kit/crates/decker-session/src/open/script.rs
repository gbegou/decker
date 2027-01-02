//! What a script needs of an open document that a person at the keyboard does not: several
//! commands as one step of undo that can be taken back whole, and blocks written as
//! Markdown put into the document in one go.
//!
//! A script (the Python package, see `docs/dev/python.md`) edits through the same commands
//! as a window. A step groups the commands it sends: the person sees one "Undo" for the
//! whole script, and a script that fails undoes everything it did.

use decker_doc::edit::{Command, EditError};
use decker_doc::{Block, BlockAttrs, BlockId};

use super::{Done, OpenDocument};
use crate::history::OpenStep;

impl OpenDocument {
    /// Starts a step: the commands run until [`OpenDocument::end_step`] are one step of
    /// undo called `name`.
    ///
    /// # Errors
    ///
    /// A sentence, when a step is open already: steps do not nest here (the Python
    /// package counts its own nesting and sends one step for the outermost).
    pub fn begin_step(&mut self, name: &str) -> Result<(), String> {
        if let Some(OpenStep { name: open, .. }) = &self.step {
            return Err(format!("A step is open already (\"{open}\"): end it before beginning another."));
        }
        let saved = self.saving.saved_text(self.revision, || self.text().ok());
        self.step = Some(OpenStep { mark: self.history.depth(), name: name.to_string(), saved });
        Ok(())
    }

    /// Ends the open step. `keep` makes one step of undo of what was done since it began;
    /// without it, all of that is undone, and cannot be redone. Gives what the undoing
    /// did, if it did anything.
    ///
    /// # Errors
    ///
    /// A sentence, when no step is open. [`EditError`] when undoing fails, which would be
    /// a bug of decker.
    pub fn end_step(&mut self, keep: bool) -> Result<Option<Done>, String> {
        let Some(OpenStep { mark, name, saved }) = self.step.take() else { return Err("No step is open.".to_string()) };
        if keep {
            self.history.join_since(mark, &name);
            return Ok(None);
        }
        let mut done = None;
        // A person who pressed Undo meanwhile may have taken some of the step away
        // already: the loop stops when the history is back at the mark.
        while self.history.depth() > mark {
            match self.undo(None).map_err(|error| error.to_string())? {
                Some(undone) => done = Some(undone),
                None => break,
            }
        }
        self.history.forget_redo();
        // The document is as it was: one that was saved still is.
        if let Some(saved) = saved {
            let text = self.text().map_err(|error| error.to_string())?;
            self.saving.taken_back(&saved, self.revision, &text);
        }
        Ok(done)
    }

    /// Whether the open step holds a change: what an undo will take back once it has ended.
    pub fn step_changed(&self) -> bool {
        self.step.as_ref().is_some_and(|step| self.history.depth() > step.mark)
    }

    /// Whether a step is open.
    pub fn in_step(&self) -> bool {
        self.step.is_some()
    }

    /// Reads `markdown` as the blocks of a document (the format of `document.md`: labels,
    /// formulas, citations, tables) and inserts them after a block, or at the start. All
    /// of it is one step of undo. Gives the identities of the blocks inserted, in order.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the markdown cannot be read, the block `after` is not in the
    /// document or a block cannot be inserted; the blocks inserted before it are taken
    /// back.
    pub fn insert_markdown(
        &mut self,
        after: Option<BlockId>,
        markdown: &str,
    ) -> Result<(Done, Vec<BlockId>), EditError> {
        // `@fig:tank` is a reference when the document has that label already, not only
        // when the Markdown does.
        let labels: std::collections::BTreeSet<String> = self
            .document
            .blocks()
            .iter()
            .flat_map(|block| {
                let panels = match &block.kind {
                    decker_doc::BlockKind::Figure(figure) => {
                        figure.pictures.iter().filter_map(|picture| picture.label.clone()).collect()
                    }
                    _ => Vec::new(),
                };
                block.attrs.label.clone().into_iter().chain(panels)
            })
            .collect();
        let fragment = decker_doc::format::read_among(markdown, &self.companions.acronyms(), &labels)
            .map_err(|error| EditError::File(error.to_string()))?;
        self.insert_blocks(after, fragment.blocks().to_vec(), "Insert Markdown")
    }

    /// Inserts blocks after a block, or at the start, each with its attributes (label,
    /// continuation, language). Their identities are not used: the document gives new
    /// ones. All of it is one step of undo called `name`. Gives the identities of the new
    /// blocks, in order.
    ///
    /// # Errors
    ///
    /// [`EditError`] when the block `after` is not in the document or a block cannot be
    /// inserted; the blocks inserted before it are taken back.
    pub fn insert_blocks(
        &mut self,
        after: Option<BlockId>,
        blocks: Vec<Block>,
        name: &str,
    ) -> Result<(Done, Vec<BlockId>), EditError> {
        let mark = self.history.depth();
        // A step the script has open is not touched: this one is joined inside it.
        let result = self.insert_each(after, &blocks);
        match result {
            Ok(inserted) => {
                self.history.join_since(mark, name);
                Ok((Done { revision: self.revision, caret: None }, inserted))
            }
            Err(error) => {
                while self.history.depth() > mark {
                    if self.undo(None)?.is_none() {
                        break;
                    }
                }
                self.history.forget_redo();
                Err(error)
            }
        }
    }

    /// Inserts blocks one after the other.
    fn insert_each(&mut self, after: Option<BlockId>, blocks: &[Block]) -> Result<Vec<BlockId>, EditError> {
        let mut inserted = Vec::new();
        let mut after = after;
        for block in blocks {
            // A block of an older script says only that it goes on with the one before.
            let deeper = Some(block.attrs.deeper).filter(|deeper| *deeper > 0);
            let command = Command::InsertBlock {
                after,
                kind: Box::new(block.kind.clone()),
                continues: block.attrs.continues,
                deeper,
            };
            self.run(command, None)?;
            let index = match after {
                Some(id) => self.document.index_of(id).ok_or(EditError::NoBlock(id))? + 1,
                None => 0,
            };
            let new = self.document.blocks().get(index).map(|made| made.id).ok_or(EditError::NoBlock(BlockId(0)))?;
            // The attributes asked for are added to the ones the insertion made, which may
            // say the block is a tracked insertion.
            let made = self.document.blocks().get(index).map(|made| made.attrs.clone()).unwrap_or_default();
            let wanted = BlockAttrs {
                label: block.attrs.label.clone(),
                landscape: block.attrs.landscape,
                wide: block.attrs.wide,
                place: block.attrs.place,
                language: block.attrs.language.clone(),
                // As the script says, where a person typing here goes on with the tags of the block before.
                only: block.attrs.only.clone(),
                around: block.attrs.around.clone(),
                ..made.clone()
            };
            if wanted != made {
                self.run(Command::ChangeAttrs { block: new, attrs: wanted }, None)?;
            }
            inserted.push(new);
            after = Some(new);
        }
        Ok(inserted)
    }
}
