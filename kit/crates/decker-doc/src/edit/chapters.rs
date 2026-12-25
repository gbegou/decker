//! Commands on where chapters are kept: in files of their own, or in the file of the document.
//!
//! They change what the headings say ([`crate::Heading::file`]). Nothing happens on the disk
//! until the document is saved, and undo takes it back like any change.

use std::collections::BTreeSet;

use super::{Change, EditError, Editor};
use crate::block::{Block, BlockId, BlockKind, Heading};
use crate::chapter_files::{is_chapter_file_name, same_file_key};
use crate::operation::Operation;

/// Why a chapter cannot be kept as asked. Each message is for the person who asked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChapterFileError {
    /// The block does not start a chapter.
    #[error("Could not keep this in a file: only a heading of level 1 starts a chapter.")]
    NotAChapter,
    /// The chapter is in the file of the document: there is no file to rename.
    #[error("Could not rename the file: the chapter is in the main file.")]
    NoFile,
    /// The name cannot be that of the file of a chapter.
    #[error("Could not rename the file: \"{0}\" is not a name for it. Choose one such as chapters/tank.md.")]
    Name(String),
    /// Another chapter has the file.
    #[error("Could not rename the file: another chapter is in \"{0}\". Choose another name.")]
    Taken(String),
    /// The folder has a file of this name that is no chapter of the document.
    #[error("Could not rename the file: \"{0}\" is already in the folder. Choose another name.")]
    InFolder(String),
}

impl Editor<'_> {
    /// Keeps chapters in files of their own, each named after the label or the title of its
    /// heading, and as no file in the folder ([`Editor::beside`]). One that has a file keeps it. An empty list means every chapter, but for a
    /// title that only announces the lists that close the document.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    /// use decker_doc::edit::{Editor, Stamp};
    ///
    /// let mut document = decker_doc::format::read("# The tank\n\nLong.\n\n# Tides\n", &BTreeSet::new())?;
    /// Editor::new(&mut document, Stamp::default()).keep_in_files(&[])?;
    /// let files: Vec<&str> = document.chapter_files().iter().map(|chapter| chapter.file).collect();
    /// assert_eq!(files, ["chapters/the-tank.md", "chapters/tides.md"]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`ChapterFileError::NotAChapter`] when a block is not the heading of a chapter;
    /// [`EditError::NoBlock`] when the document has no such block.
    pub fn keep_in_files(&mut self, chapters: &[BlockId]) -> Result<Change, EditError> {
        let mut taken: BTreeSet<String> = self.files_named().union(&self.beside).cloned().collect();
        let mut operations = Vec::new();
        for (block, heading) in self.chapter_headings(chapters, true)? {
            if heading.file.is_none() {
                let name = self.document.chapter_file_name(&block, &taken);
                taken.insert(same_file_key(&name));
                operations.push(with_file(&block, heading, Some(name)));
            }
        }
        self.commit("Keep chapters in files", operations, None)
    }

    /// Keeps chapters in the file of the document again. An empty list means every chapter.
    ///
    /// # Errors
    ///
    /// As [`Editor::keep_in_files`].
    pub fn keep_in_main(&mut self, chapters: &[BlockId]) -> Result<Change, EditError> {
        let headings = self.chapter_headings(chapters, false)?;
        let with_files = headings.into_iter().filter(|(_, heading)| heading.file.is_some());
        let operations = with_files.map(|(block, heading)| with_file(&block, heading, None)).collect();
        self.commit("Keep chapters in one file", operations, None)
    }

    /// Gives another name to the file of a chapter. The file on the disk follows when the
    /// document is saved.
    ///
    /// # Errors
    ///
    /// [`ChapterFileError`] when the chapter has no file, the name cannot be used, or another
    /// chapter or another file of the folder has it; [`EditError::NoBlock`] when the document has no such block.
    pub fn rename_chapter_file(&mut self, chapter: BlockId, file: &str) -> Result<Change, EditError> {
        let found = self.chapter_headings(&[chapter], false)?.into_iter().next();
        let (block, heading) = found.ok_or(ChapterFileError::NotAChapter)?;
        let old = heading.file.clone().ok_or(ChapterFileError::NoFile)?;
        if !is_chapter_file_name(file) {
            return Err(ChapterFileError::Name(file.to_string()).into());
        }
        // The same name with other capitals is still its own.
        let own = same_file_key(&old) == same_file_key(file);
        if !own && self.files_named().contains(&same_file_key(file)) {
            return Err(ChapterFileError::Taken(file.to_string()).into());
        }
        if !own && self.beside.contains(&same_file_key(file)) {
            return Err(ChapterFileError::InFolder(file.to_string()).into());
        }
        self.commit("Rename chapter file", vec![with_file(&block, heading, Some(file.to_string()))], None)
    }

    /// The headings of the chapters asked for, or of all when none is. With `filled`, all are
    /// those that have more than a title before the lists that close the document.
    fn chapter_headings(&self, asked: &[BlockId], filled: bool) -> Result<Vec<(Block, Heading)>, EditError> {
        let (document, mut found) = (&*self.document, Vec::new());
        let chapters = document.chapters();
        for id in asked {
            let (rank, block) = self.find(*id)?;
            match &block.kind {
                BlockKind::Heading(heading) if chapters.iter().any(|chapter| chapter.start == rank) => {
                    found.push((block.clone(), heading.clone()));
                }
                _ => return Err(ChapterFileError::NotAChapter.into()),
            }
        }
        if asked.is_empty() {
            for chapter in chapters {
                let only_lists = chapter.len() == 1 && chapter.end < document.blocks().len();
                let last =
                    document.blocks()[chapter.end..].iter().all(|block| matches!(block.kind, BlockKind::Listing(_)));
                let block = &document.blocks()[chapter.start];
                if let (BlockKind::Heading(heading), false) = (&block.kind, filled && only_lists && last) {
                    found.push((block.clone(), heading.clone()));
                }
            }
        }
        Ok(found)
    }

    /// The names of files the headings of the document have, as keys to compare.
    fn files_named(&self) -> BTreeSet<String> {
        let headings = self.document.blocks().iter().filter_map(|block| match &block.kind {
            BlockKind::Heading(heading) => heading.file.as_deref(),
            _ => None,
        });
        headings.map(same_file_key).collect()
    }
}

/// The operation that gives a heading a file, or takes it away.
fn with_file(block: &Block, heading: Heading, file: Option<String>) -> Operation {
    Operation::SetKind { block: block.id, kind: BlockKind::Heading(Heading { file, ..heading }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Command, Stamp};
    use crate::{format, Document};

    /// A document from its text.
    fn read(source: &str) -> Document {
        format::read(source, &BTreeSet::new()).expect("a document")
    }

    /// Runs a command.
    fn run(document: &mut Document, command: Command) -> Result<Change, EditError> {
        Editor::new(document, Stamp::default()).run(command)
    }

    /// The files of the chapters.
    fn files(document: &Document) -> Vec<String> {
        document.chapter_files().iter().map(|chapter| chapter.file.to_string()).collect()
    }

    const THESIS: &str = "Dedication.\n\n# Tank\n\nLong.\n\n# Tank\n\n# References {.unnumbered}\n\n::: {#refs}\n:::\n";

    #[test]
    fn all_chapters_go_to_files_and_back_in_one_step_each() {
        let mut document = read(THESIS);
        let before = document.clone();
        let change = run(&mut document, Command::KeepInFiles { chapters: vec![] }).expect("kept in files");
        assert_eq!(files(&document), ["chapters/tank.md", "chapters/tank-2.md"], "the title of the references stays");
        let kept = document.clone();

        document.apply_all(change.undo).expect("undone");
        assert_eq!(document, before);

        document = kept;
        run(&mut document, Command::KeepInMain { chapters: vec![] }).expect("kept in the document");
        assert_eq!(document, before);
    }

    #[test]
    fn a_chapter_alone_goes_to_a_file_that_can_be_renamed() {
        let mut document = read(THESIS);
        let ids: Vec<_> = document.blocks().iter().map(|block| block.id).collect();
        run(&mut document, Command::KeepInFiles { chapters: vec![ids[3]] }).expect("kept in a file");
        assert_eq!(files(&document), ["chapters/tank.md"]);
        run(&mut document, Command::KeepInFiles { chapters: vec![ids[1]] }).expect("kept in a file");

        let rename = |file: &str| Command::RenameChapterFile { chapter: ids[1], file: file.into() };
        assert_eq!(
            run(&mut document, rename("chapters/Tank.md")).unwrap_err(),
            ChapterFileError::Taken("chapters/Tank.md".into()).into()
        );
        assert_eq!(run(&mut document, rename("../a.md")).unwrap_err(), ChapterFileError::Name("../a.md".into()).into());
        run(&mut document, rename("one.md")).expect("renamed");
        run(&mut document, rename("One.md")).expect("renamed again, with a capital");
        assert_eq!(files(&document), ["One.md", "chapters/tank.md"]);

        for block in [ids[0], ids[2]] {
            let refused = run(&mut document, Command::KeepInFiles { chapters: vec![block] }).unwrap_err();
            assert_eq!(refused, ChapterFileError::NotAChapter.into());
        }
    }

    #[test]
    fn a_file_that_is_in_the_folder_and_is_no_chapter_is_never_named() {
        let mut document = read(THESIS);
        let ids: Vec<_> = document.blocks().iter().map(|block| block.id).collect();
        let there = ["chapters/Tank.md", "notes.md"];
        let mut beside = |command| Editor::new(&mut document, Stamp::default()).beside(there).run(command);
        beside(Command::KeepInFiles { chapters: vec![ids[1]] }).expect("kept in a file");
        let rename = Command::RenameChapterFile { chapter: ids[1], file: "notes.md".into() };
        assert_eq!(beside(rename).unwrap_err(), ChapterFileError::InFolder("notes.md".into()).into());
        assert_eq!(files(&document), ["chapters/tank-2.md"]);
    }

    #[test]
    fn a_heading_put_in_again_or_cut_in_two_does_not_take_the_file_along() {
        let mut document = read(THESIS);
        run(&mut document, Command::KeepInFiles { chapters: vec![] }).expect("kept in files");
        let heading = document.blocks()[1].clone();
        let copy = Command::InsertBlock { after: None, kind: Box::new(heading.kind), continues: false };
        run(&mut document, copy).expect("inserted");
        run(&mut document, Command::Split { at: crate::Position::body(heading.id, 2) }).expect("cut in two");
        assert_eq!(files(&document), ["chapters/tank.md", "chapters/tank-2.md"]);
        assert_eq!(document.chapter_files()[0].blocks, 2..3, "the second half is a chapter of its own");
    }
}
