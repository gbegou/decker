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
    /// What is shown of the chapter is that it was not read.
    #[error(
        "Could not keep this chapter in the main file: {0} was not read. Put the file right, or remove the chapter."
    )]
    Unread(String),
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

    /// Keeps chapters in the file of the document again. An empty list means every chapter, but
    /// for those that were not read: their text is only in their files.
    ///
    /// # Errors
    ///
    /// As [`Editor::keep_in_files`]; [`ChapterFileError::Unread`] when a chapter named was not
    /// read.
    pub fn keep_in_main(&mut self, chapters: &[BlockId]) -> Result<Change, EditError> {
        let unread: Vec<(BlockId, String)> = self
            .document
            .chapter_files()
            .iter()
            .filter(|chapter| chapter.unread)
            .map(|chapter| (self.document.blocks()[chapter.blocks.start].id, chapter.file.to_string()))
            .collect();
        if let Some((_, file)) = unread.iter().find(|(block, _)| chapters.contains(block)) {
            return Err(ChapterFileError::Unread(file.clone()).into());
        }
        let was_read = |block: &Block| !unread.iter().any(|(id, _)| *id == block.id);
        let headings = self.chapter_headings(chapters, false)?;
        let with_files = headings.into_iter().filter(|(block, heading)| heading.file.is_some() && was_read(block));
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
            for chapter in if filled { document.chapters_with_text() } else { chapters } {
                let block = &document.blocks()[chapter.start];
                if let BlockKind::Heading(heading) = &block.kind {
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
        let copy = Command::InsertBlock { after: None, kind: Box::new(heading.kind), continues: false, deeper: None };
        run(&mut document, copy).expect("inserted");
        run(&mut document, Command::Split { at: crate::Position::body(heading.id, 2) }).expect("cut in two");
        assert_eq!(files(&document), ["chapters/tank.md", "chapters/tank-2.md"]);
        assert_eq!(document.chapter_files()[0].blocks, 2..3, "the second half is a chapter of its own");
    }

    #[test]
    fn a_chapter_that_was_not_read_stays_in_its_file() {
        let kept = "::: {.chapter file=\"chapters/no.md\"}\n:::\n\n::: {.chapter file=\"a.md\"}\n# A\n:::\n";
        let joined = format::join(kept, |name| match name {
            "a.md" => Ok("# A\n".into()),
            _ => Err(format::ChapterFault::NotFound),
        });
        let mut document = read(&joined.text);
        let missing = document.blocks()[document.chapter_files()[0].blocks.start].id;
        let refused = run(&mut document, Command::KeepInMain { chapters: vec![missing] }).expect_err("not read");
        assert!(refused.to_string().contains("chapters/no.md was not read"), "{refused}");
        run(&mut document, Command::KeepInMain { chapters: vec![] }).expect("done");
        assert_eq!(files(&document), ["chapters/no.md"]);
        assert_eq!((document.chapters_kept().all, document.chapters_kept().in_files), (2, 1));
    }

    #[test]
    fn a_title_that_announces_the_lists_is_not_counted_as_left_out() {
        let mut document = read("# A\n\nLong.\n\n# References\n\n::: {.bibliography}\n:::\n");
        run(&mut document, Command::KeepInFiles { chapters: vec![] }).expect("done");
        let kept = document.chapters_kept();
        assert_eq!((files(&document).len(), kept.all, kept.in_files), (1, 1, 1));
    }
}
