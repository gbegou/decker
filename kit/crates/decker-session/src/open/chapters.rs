//! The files of the chapters, for what works by names and by drafts rather than by commands: the
//! command line, scripts, assistants.

use decker_doc::edit::{EditError, Editor, Stamp};
use decker_doc::{BlockId, BlockKind, Document, Operation};

use super::OpenDocument;

impl OpenDocument {
    /// The file of the chapter a person named ([`Document::chapter_file_named`]).
    ///
    /// # Errors
    ///
    /// A sentence that says which files there are.
    pub fn chapter_file(&self, name: &str) -> Result<String, String> {
        if let Some(file) = self.document().chapter_file_named(name) {
            return Ok(file.to_string());
        }
        let files: Vec<&str> = self.document().chapter_files().iter().map(|chapter| chapter.file).collect();
        Err(match files.as_slice() {
            [] => "The document has no chapter in a file of its own.".to_string(),
            files => format!("No chapter is in {name}. The files of the chapters are {}.", files.join(", ")),
        })
    }

    /// The operations that keep chapters of `draft`, a draft of this document, in files of their own, or
    /// in the main file when `in_files` is `false`. `chapters` are their headings; none means all.
    ///
    /// # Errors
    ///
    /// As [`Editor::keep_in_files`] and [`Editor::keep_in_main`].
    pub fn keep_chapters(
        &self,
        draft: &Document,
        chapters: &[BlockId],
        in_files: bool,
    ) -> Result<Vec<Operation>, EditError> {
        let mut kept = draft.clone();
        let taken = self.disk.names_taken(&self.folder, None);
        let mut editor = Editor::new(&mut kept, Stamp::default()).beside(taken.iter().map(String::as_str));
        if in_files {
            editor.keep_in_files(chapters)?;
        } else {
            editor.keep_in_main(chapters)?;
        }
        let changed = kept.blocks().iter().filter(|block| draft.block(block.id).is_some_and(|old| old != *block));
        Ok(changed.map(|block| Operation::SetKind { block: block.id, kind: block.kind.clone() }).collect())
    }

    /// Refuses a draft of a chapter open alone that changes what is of the whole document, as the
    /// commands that do are refused: it would show here, and be saved nowhere.
    pub(super) fn refuse_draft(&self, draft: &Document) -> Result<(), EditError> {
        if self.chapter_alone().is_none() {
            return Ok(());
        }
        if draft.meta != self.document.meta {
            return Err(EditError::InMain("the title block"));
        }
        if draft.layout != self.document.layout {
            return Err(EditError::InMain("the layout"));
        }
        for block in draft.blocks() {
            let Some(old) = self.document.block(block.id) else {
                self.refuse_label_among_others(block.attrs.label.as_deref())?;
                continue;
            };
            self.refuse_label(old.id, None, block.attrs.label.as_deref())?;
            if let (BlockKind::Heading(now), BlockKind::Heading(before)) = (&block.kind, &old.kind) {
                if now.file != before.file {
                    return Err(EditError::InMain("the files of the chapters"));
                }
            }
        }
        Ok(())
    }
}
