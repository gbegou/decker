//! What decker knows of the files of a document on the disk: the text of the document, and the
//! file of each chapter that has one.
//!
//! In memory the document is whole (see `docs/dev/architecture/chapters.md`). Here is what is
//! needed to write it back in its files without losing anything of anybody:
//!
//! - what each file held when it was last read or written here, and its date then. A save writes
//!   the files that differ, and a file someone else wrote since is told from one that is ours;
//! - why a chapter was not read. **A file decker did not read is never written over, nor
//!   removed**: nobody knows what is in it.
//!
//! The order of a save is that of [`OnDisk::save`]. What is done with a file someone else
//! changed is in `open/outside.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use decker_doc::format::{
    blocks_of_chapter, comments_of_chapter, join, read_again, two_versions, write_chapter_alone, write_files_beside,
    ChapterFault, FormatError, Joined, Texts,
};
use decker_doc::{is_chapter_file_name, same_file_key, BlockKind, Comment, Diagnostic, Document, Place};

use crate::folder::{Folder, FolderError, Written};

/// A file as it was when it was last read or written here.
#[derive(Debug, Clone, Default)]
struct Kept {
    /// What it held, to the letter.
    raw: String,
    /// What a save would write for it if nothing changed here. A file written by hand may say the
    /// same in other letters: it is left as it is until its chapter changes. `None` when the file
    /// is to be written at the next save whatever happened.
    written: Option<String>,
    /// When it was written.
    stamp: Option<Written>,
}

/// What the files of chapters gave when they were read: see [`OnDisk::read`].
#[derive(Debug, Default)]
struct Found {
    /// Those that were read.
    kept: BTreeMap<String, Kept>,
    /// The dates of those that were not.
    unread: BTreeMap<String, Option<Written>>,
}

/// The files of a document that someone else wrote since they were read or written here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Changed {
    /// Whether the text of the document is among them.
    pub main: bool,
    /// The files of the chapters, those that could not be read before included.
    pub chapters: BTreeSet<String>,
}

impl Changed {
    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        !self.main && self.chapters.is_empty()
    }
}

mod save;

/// The folder the chapters are put in, in that of the document.
const CHAPTERS: &str = "chapters";

/// See the top of this file.
#[derive(Debug, Clone, Default)]
pub(crate) struct OnDisk {
    /// The file of the chapter that is open alone (`open/alone.rs`): the only one that is ever
    /// written. The others are known so that a change of them is seen. `None` when the document is
    /// open whole.
    only: Option<String>,
    /// The text of the document. Its `raw` is not kept: nothing asks for it.
    main: Kept,
    /// The files of the chapters that were read or written here.
    chapters: BTreeMap<String, Kept>,
    /// The files of chapters that could not be read, and their dates when it was tried.
    unread: BTreeMap<String, Option<Written>>,
    /// Why, for the person.
    faults: Vec<(String, ChapterFault)>,
}

/// The name of the file of the text of the document, as its chapters give it.
pub(crate) fn main_name(folder: &Folder) -> String {
    folder.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The error for a document that cannot be written as text.
fn not_written(folder: &Folder, source: FormatError) -> FolderError {
    FolderError::Format { path: folder.file().display().to_string(), source }
}

/// The system's error about a file, as a fault of its chapter.
fn fault_of(name: &str, error: &std::io::Error) -> ChapterFault {
    match error.kind() {
        std::io::ErrorKind::NotFound => ChapterFault::NotFound,
        std::io::ErrorKind::InvalidData => ChapterFault::Unreadable("it is not text".to_string()),
        _ => ChapterFault::Unreadable(decker_disk::why(name, error)),
    }
}

/// Whether two files have the same comments, whatever their numbers and their order.
fn say_the_same(some: &[Comment], others: &[Comment]) -> bool {
    let is_there = |one: &Comment| {
        others
            .iter()
            .any(|other| (&one.note, &one.replies, one.resolved) == (&other.note, &other.replies, other.resolved))
    };
    some.len() == others.len() && some.iter().all(is_there)
}

/// Reads the file of a chapter and notes it in `found`.
fn read_one(folder: &Folder, name: &str, found: &mut Found) -> Result<String, ChapterFault> {
    // The date first: what is written from then on is someone else's again.
    let stamp = folder.written(name);
    let read = chapter_path(folder, name)
        .and_then(|path| std::fs::read_to_string(path).map_err(|error| fault_of(name, &error)));
    match read {
        Ok(text) => {
            found.kept.insert(name.to_string(), Kept { raw: text.clone(), written: None, stamp });
            Ok(text)
        }
        Err(fault) => {
            found.unread.insert(name.to_string(), stamp);
            Err(fault)
        }
    }
}

/// Where the file of a chapter is. A link that leads out of the folder is refused: the document
/// may come from anybody, and must not have decker write in other files of the person.
fn chapter_path(folder: &Folder, name: &str) -> Result<PathBuf, ChapterFault> {
    let path = folder.path().join(name);
    // The file of the text may have another name than `document.md`.
    if !is_chapter_file_name(name) || path == folder.file() {
        return Err(ChapterFault::Name);
    }
    let root = folder.path().canonicalize().map_err(|error| fault_of(name, &error))?;
    let mut at = folder.path().to_path_buf();
    for part in name.split('/') {
        at.push(part);
        let is_link = std::fs::symlink_metadata(&at).is_ok_and(|there| there.is_symlink());
        if is_link && !at.canonicalize().is_ok_and(|to| to.starts_with(&root)) {
            return Err(ChapterFault::Outside);
        }
    }
    Ok(path)
}

impl OnDisk {
    /// Reads the files of the document in a folder as one text.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the text of the document cannot be read. A chapter that cannot is
    /// none: the document opens without it, and says so ([`OnDisk::diagnostics`]).
    pub fn read(folder: &Folder) -> Result<(String, OnDisk), FolderError> {
        let stamp = folder.changed();
        let main = folder.read_text()?;
        let mut found = Found::default();
        let Joined { text, faults } = join(&main, |name| read_one(folder, name, &mut found));
        let mut disk = OnDisk { main: Kept { stamp, ..Kept::default() }, ..OnDisk::default() };
        disk.took(found, faults);
        Ok((text, disk))
    }

    /// The document as the texts of its files. Of a chapter open alone there is its own only, and
    /// nothing for the text of the document.
    pub fn texts(&self, folder: &Folder, document: &Document) -> Result<Texts, FolderError> {
        let name = main_name(folder);
        let texts = match &self.only {
            Some(file) => write_chapter_alone(document, file, &name)
                .map(|text| Texts { main: String::new(), chapters: vec![(file.clone(), text)] }),
            None => write_files_beside(document, &name),
        };
        texts.map_err(|source| not_written(folder, source))
    }

    /// Only the file of this chapter is to be written from now on.
    pub fn only(&mut self, file: &str) {
        self.only = Some(file.to_string());
    }

    /// What the file of a chapter held when it was last read or written here.
    pub fn raw(&self, file: &str) -> Option<&str> {
        self.chapters.get(file).map(|kept| kept.raw.as_str())
    }

    /// Why the file of a chapter was not read, when it was not.
    pub fn fault(&self, file: &str) -> Option<&ChapterFault> {
        self.faults.iter().find(|(name, _)| name == file).map(|(_, fault)| fault)
    }

    /// Puts what was just read in the place of what was known of the same files.
    fn took(&mut self, found: Found, faults: Vec<(String, ChapterFault)>) {
        for (name, kept) in found.kept {
            self.unread.remove(&name);
            self.chapters.insert(name, kept);
        }
        for (name, stamp) in found.unread {
            self.chapters.remove(&name);
            self.unread.insert(name, stamp);
        }
        for (name, fault) in &faults {
            // Read, but nothing that can be a chapter.
            let is_none = matches!(fault, ChapterFault::Header(_) | ChapterFault::Unclosed);
            if let Some(kept) = is_none.then(|| self.chapters.remove(name)).flatten() {
                self.unread.insert(name.clone(), kept.stamp);
            }
        }
        // A chapter that is in two places stays so until the document is saved.
        self.faults.retain(|(_, fault)| *fault == ChapterFault::InPlace);
        self.faults.extend(faults);
    }

    /// Notes that these files say what `document`, just read from them, does. `main` is whether
    /// the text of the document is one of them; `only` are the chapters, all when it is `None`.
    pub fn says(&mut self, folder: &Folder, document: &Document, main: bool, only: Option<&BTreeSet<String>>) {
        if self.chapters.is_empty() && self.faults.is_empty() {
            // One file, which every save writes.
            return;
        }
        // It was read a moment ago: were it not to be written, every file counts as changed.
        let Ok(texts) = self.texts(folder, document) else { return };
        let blocks: BTreeMap<&str, usize> =
            document.chapter_files().iter().map(|chapter| (chapter.file, chapter.blocks.len())).collect();
        // Whether what is of the text of the document here is in the file of a chapter there, or
        // the other way round.
        let mut spilled = false;
        for (name, text) in texts.chapters {
            let kept = self.chapters.get_mut(&name).filter(|_| only.is_none_or(|only| only.contains(&name)));
            let Some(kept) = kept else { continue };
            let held = blocks.get(name.as_str()).copied().unwrap_or(0);
            let spills = || {
                blocks_of_chapter(&kept.raw) != held
                    || !say_the_same(&comments_of_chapter(&kept.raw), &comments_of_chapter(&text))
            };
            if !two_versions(&kept.raw).is_empty() {
                // What is here is both, joined: the next save writes it in the place of the marks of git.
                kept.written = None;
            } else if self.only.is_none() && kept.raw != text && spills() {
                // The last blocks of the file, or its comments without a passage, go to the text of
                // the document; what the text of the document has after the chapter goes to the
                // file; a reply in one file goes to each file that has the comment. Were one of them
                // written without the others, these would be nowhere on the disk.
                spilled = true;
                kept.written = None;
            } else {
                kept.written = Some(text);
            }
        }
        let in_place = self.faults.iter().any(|(_, fault)| *fault == ChapterFault::InPlace);
        let marked = document.put_right.iter().any(|one| one.code == "git.two_versions");
        if spilled || marked {
            self.main.written = None;
        } else if main && !in_place {
            self.main.written = Some(texts.main);
        }
    }

    /// The dates of the files of the chapters, to see at a glance that nothing happened.
    pub fn stamps<'a>(&'a self, folder: &'a Folder) -> impl Iterator<Item = Option<Written>> + 'a {
        self.chapters.keys().chain(self.unread.keys()).map(|name| folder.seen(name))
    }

    /// The names of the files of the chapters that were read or written here.
    pub fn names(&self) -> Vec<String> {
        self.chapters.keys().cloned().collect()
    }

    /// Notes that these files are someone else's version, though they were just read: the work here
    /// started from an earlier one.
    pub fn not_ours(&mut self, folder: &Folder, files: &[String]) {
        for name in files {
            if *name == main_name(folder) {
                self.main.stamp = None;
            } else if let Some(kept) = self.chapters.get_mut(name) {
                kept.stamp = None;
            }
        }
    }

    /// The files someone else wrote since. One that is gone is no version of anybody: what was
    /// read of it is still here, and saving makes it again.
    pub fn changed(&self, folder: &Folder) -> Changed {
        let is_new = |now: Option<Written>, known: Option<Written>| now.is_some() && now != known;
        let read = self.chapters.iter().map(|(name, kept)| (name, kept.stamp));
        let unread = self.unread.iter().map(|(name, stamp)| (name, *stamp));
        let new = read.chain(unread).filter(|(name, stamp)| is_new(folder.written(name), *stamp));
        Changed {
            main: is_new(folder.changed(), self.main.stamp),
            chapters: new.map(|(name, _)| name.clone()).collect(),
        }
    }

    /// The files whose text here is not the one they were read with or saved with: those with
    /// work to lose. `texts` is the document as it is.
    pub fn at_work(&self, texts: &Texts) -> Changed {
        let here: BTreeMap<&str, &str> = texts.chapters.iter().map(|(name, text)| (&**name, &**text)).collect();
        // Of a chapter open alone, what the others say is not here.
        let is_here = |name: &str| self.only.as_deref().is_none_or(|only| only == name);
        let differs = |name: &str, kept: &Kept| is_here(name) && here.get(name).copied() != kept.written.as_deref();
        let read = self.chapters.iter().filter(|(name, kept)| differs(name, kept)).map(|(name, _)| name.clone());
        let new = here.keys().filter(|name| !self.chapters.contains_key(**name)).map(ToString::to_string);
        Changed { main: self.main.written.as_ref() != Some(&texts.main), chapters: read.chain(new).collect() }
    }

    /// The text of the document with these chapters as they are in their files now, the others as
    /// they are here.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when the document cannot be written as text.
    pub fn read_chapters(
        &mut self,
        folder: &Folder,
        document: &Document,
        files: &BTreeSet<String>,
    ) -> Result<String, FolderError> {
        let mut found = Found::default();
        let joined = read_again(document, files, |name| read_one(folder, name, &mut found));
        let Joined { text, faults } = joined.map_err(|source| not_written(folder, source))?;
        self.took(found, faults);
        Ok(text)
    }

    /// The text of the document with all its files read again, but for the chapters `at_work`,
    /// which are as `texts` has them. `None` when the text of the document has no place for one of
    /// those any more: the work in it would be lost.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the text of the document cannot be read.
    pub fn read_around(
        &mut self,
        folder: &Folder,
        texts: &Texts,
        at_work: &BTreeSet<String>,
    ) -> Result<Option<String>, FolderError> {
        let stamp = folder.changed();
        let main = folder.read_text()?;
        let mut found = Found::default();
        let mut kept = BTreeSet::new();
        let Joined { text, faults } =
            join(&main, |name| match texts.chapters.iter().find(|(file, _)| file == name && at_work.contains(name)) {
                Some((_, text)) => {
                    kept.insert(name.to_string());
                    Ok(text.clone())
                }
                None => read_one(folder, name, &mut found),
            });
        if kept != *at_work {
            return Ok(None);
        }
        self.main = Kept { stamp, ..Kept::default() };
        // A chapter their text no longer names is none of ours.
        self.chapters.retain(|name, _| at_work.contains(name));
        self.unread.clear();
        self.faults.clear();
        self.took(found, faults);
        Ok(Some(text))
    }

    /// The names of files that no chapter may take: those in the folder of the chapters, or
    /// `asked`, that were not read as a chapter of this document.
    pub fn names_taken(&self, folder: &Folder, asked: Option<&str>) -> Vec<String> {
        let known: BTreeSet<String> = self.chapters.keys().map(|name| same_file_key(name)).collect();
        let entries = std::fs::read_dir(folder.path().join(CHAPTERS)).into_iter().flatten().flatten();
        let there = entries.map(|entry| format!("{CHAPTERS}/{}", entry.file_name().to_string_lossy()));
        let asked = asked.filter(|name| std::fs::symlink_metadata(folder.path().join(name)).is_ok());
        let taken = there.chain(asked.map(str::to_string)).filter(|name| !known.contains(&same_file_key(name)));
        taken.chain(self.unread.keys().cloned()).collect()
    }

    /// Notes the files that are in the folder and that nobody read, but that say to the letter
    /// what this document does: a save that was stopped half way wrote them, and the work it was
    /// saving is this one.
    pub fn adopt(&mut self, folder: &Folder, document: &Document) {
        let Ok(texts) = self.texts(folder, document) else { return };
        for (name, text) in texts.chapters {
            if self.chapters.contains_key(&name) || self.unread.contains_key(&name) {
                continue;
            }
            let mut found = Found::default();
            if read_one(folder, &name, &mut found).is_ok_and(|there| there == text) {
                self.took(found, Vec::new());
            }
        }
    }

    /// The files that hold, to the letter, what a save of this document would write in them: there is
    /// nothing of anybody else in those.
    pub fn written_already(&self, folder: &Folder, document: &Document) -> BTreeSet<String> {
        let Ok(texts) = self.texts(folder, document) else { return BTreeSet::new() };
        let main = self.only.is_none().then(|| (main_name(folder), texts.main));
        let says_it = |(name, text): &(String, String)| {
            std::fs::read_to_string(folder.path().join(name)).is_ok_and(|there| there == *text)
        };
        texts.chapters.into_iter().chain(main).filter(says_it).map(|(name, _)| name).collect()
    }

    /// What there is to say of the chapters that were not read.
    pub fn diagnostics(&self, document: &Document) -> Vec<Diagnostic> {
        let heading = |file: &str| {
            let has_it =
                |kind: &BlockKind| matches!(kind, BlockKind::Heading(one) if one.file.as_deref() == Some(file));
            document.blocks().iter().filter(|block| has_it(&block.kind)).map(|block| block.id).next_back()
        };
        let said = self.faults.iter().filter_map(|(file, fault)| {
            let message = format!("{file} {fault}.");
            if *fault == ChapterFault::InPlace {
                let place = Place::File { name: file.clone(), line: None };
                return Some(Diagnostic::warning("chapter.file", place, message));
            }
            // Without a heading, the person removed the chapter.
            let place = Place::Block(heading(file)?);
            let hint = match fault {
                ChapterFault::NotFound => "Put the file back, or remove the chapter from the document.",
                _ => "The file is left as it is. Put it right, or remove the chapter from the document.",
            };
            Some(Diagnostic::error("chapter.file", place, message).with_hint(hint))
        });
        said.collect()
    }
}
