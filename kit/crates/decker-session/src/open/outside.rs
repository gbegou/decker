//! What someone else does to the files of an open document: another program, a synchronizer, a
//! co-author. What a person is promised of it is in `docs/dev/architecture/files.md`.
//!
//! The rule is the same for the document and for each of its chapters that has a file: a file
//! with no unsaved work here is read again; with unsaved work, nothing is read and nothing is
//! written, and the person is asked. Only the chapter that was read again loses what could be
//! undone in it.

use std::collections::BTreeSet;

use decker_doc::edit::{Editor, Stamp};
use decker_doc::format::Texts;
use decker_doc::{BlockId, BlockKind, Diagnostic, Place};

use super::{OpenDocument, Outside, SourceError};
use crate::companions::Companions;
use crate::folder::{Folder, FolderError, Written};
use crate::history::History;
use crate::on_disk::{Changed, OnDisk};
use crate::slides::drawing_folder;

/// The state of the document and of its files when the person was last asked about them.
pub(super) type Asked = (u64, Vec<Option<Written>>);

impl OpenDocument {
    /// The file that keeps the work from being saved, when there is one: someone else wrote it
    /// since it was read or written here. A file that is gone is no version of someone else's:
    /// saving makes it again.
    pub fn changed_outside(&self) -> Option<String> {
        let name = self.disk.held_up(&self.folder, &self.document).into_iter().next()?;
        Some(self.folder.path().join(name).display().to_string())
    }

    /// The files of the chapters that someone else changed and that have unsaved work here, to ask
    /// the person about. Empty when the question is about the document as a whole.
    pub fn chapters_changed(&self) -> Vec<String> {
        let held_up = self.disk.held_up(&self.folder, &self.document);
        let is_main = |name: &String| self.folder.path().join(name) == self.folder.file();
        if held_up.iter().any(is_main) {
            return Vec::new();
        }
        held_up
    }

    /// The files of the chapters the last look read again ([`Outside::Chapters`]).
    pub(crate) fn chapters_read(&self) -> &[String] {
        &self.chapters_read
    }

    /// The document as the texts of its files, as saving would write them now.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when it cannot be written as text.
    pub fn texts(&self) -> Result<Texts, FolderError> {
        self.disk.texts(&self.folder, &self.document)
    }

    /// The files that the next save would remove: no chapter has them any more.
    pub fn chapters_gone(&self) -> Vec<String> {
        self.disk.gone(&self.document)
    }

    /// What there is to say of the chapters whose files could not be read, and of what has unsaved work
    /// elsewhere.
    pub fn chapter_problems(&self) -> Vec<Diagnostic> {
        let mut found = self.disk.diagnostics(&self.document);
        found.extend(self.left_alone.iter().map(|file| {
            let message = format!("The chapter in {file} has unsaved work that is not shown here.");
            let place = Place::File { name: file.clone(), line: None };
            Diagnostic::warning("chapter.unsaved", place, message)
                .with_hint("It was typed in the window of that chapter. Open the chapter to get it back.")
        }));
        found.extend(self.drawings().filter(|(_, source)| self.drawings_left.contains(source)).map(
            |(block, source)| {
                let message = format!("The drawing {source} has unsaved work that is not shown here.");
                Diagnostic::warning("drawing.unsaved", Place::Block(block), message)
                    .with_hint("decker closed before it was saved. Open the drawing to get it back.")
            },
        ));
        found
    }

    /// The drawings of the document: the figure of each, and the name it gives it.
    fn drawings(&self) -> impl Iterator<Item = (BlockId, &String)> {
        self.document.blocks().iter().flat_map(|block| {
            let pictures = match &block.kind {
                BlockKind::Figure(figure) => figure.pictures.as_slice(),
                _ => &[],
            };
            pictures.iter().filter(|picture| picture.is_drawing()).map(|picture| (block.id, &picture.source))
        })
    }

    /// Looks whether the window of a chapter, or a drawing, left unsaved work: here it is not
    /// offered, since it is of that chapter or that drawing only, but the person is told of it.
    pub(super) fn look_for_work_left(&mut self) {
        let files = self.document.chapter_files().into_iter().map(|chapter| chapter.file.to_string());
        let left = files.filter(|file| {
            let folder = Folder::at(&self.folder.path().join(file));
            self.alone.is_none() && self.disk.raw(file).is_some_and(|raw| self.saving.has_work_of(&folder, raw))
        });
        self.left_alone = left.collect();
        self.look_for_drawings_left();
    }

    /// Looks which drawings have unsaved work: also once one was edited, since its work was then
    /// taken back or dropped.
    pub(super) fn look_for_drawings_left(&mut self) {
        let has_work = |source: &String| {
            let folder = Folder::of_presentation(&drawing_folder(&self.folder, source)?);
            Some(self.saving.has_work_of(&folder, &folder.read_text().ok()?))
        };
        let left = self.drawings().filter(|(_, source)| has_work(source) == Some(true));
        self.drawings_left = left.map(|(_, source)| source.clone()).collect();
    }

    /// Notes whether a field of a window (the speaker notes, the source) holds something typed that it
    /// sends after a pause: until then, the files are not read again.
    pub fn held_in_window(&mut self, holds: bool) {
        self.saving.held_in_window(holds);
    }

    /// Looks whether the files changed outside decker, and reads again what can be
    /// read without losing work. Meant to be called now and then.
    pub fn look_outside(&mut self) -> Outside {
        if self.saving.is_look_put_off() {
            return Outside::Nothing;
        }
        self.saving.before_look(self.revision);
        if !self.folder.path().exists() {
            // Renamed or moved away while it is open: what was read is still good.
            return Outside::Nothing;
        }
        let now = self.stamps();
        let asked = self.asked.as_ref().is_some_and(|(revision, files)| (*revision, files) == (self.revision, &now));
        if now == self.seen || asked {
            return self.look_at_pictures();
        }
        let changed = self.disk.changed(&self.folder);
        if changed.is_empty() {
            return self.read_companions(now);
        }
        if changed.main && !self.is_modified() && self.alone.is_none() {
            // It may be on its way, half written: it is tried again when it changes again.
            return if self.reload().is_ok() { Outside::Reloaded } else { self.read_companions(now) };
        }
        let (to_ask, quiet) = self.told_apart(changed);
        if !quiet.is_empty() && self.read_quiet(&quiet).is_ok_and(|read| read) {
            self.mark_seen(to_ask.is_empty());
            if let Some(news) = self.news_alone(&quiet) {
                return news;
            }
            self.chapters_read = quiet.chapters.into_iter().collect();
            return if quiet.main { Outside::Reloaded } else { Outside::Chapters };
        }
        // What was seen is left as it was: the question stays until a save or a reload settles
        // it. It is asked once.
        self.asked = Some((self.revision, now));
        let mut news: Vec<_> =
            to_ask.chapters.into_iter().map(|name| (self.folder.written(&name), name)).map(|(at, n)| (n, at)).collect();
        if to_ask.main || quiet.main {
            news.push((String::new(), self.folder.changed()));
        }
        if self.saving.is_news(news) {
            Outside::Conflict
        } else {
            Outside::Nothing
        }
    }

    /// Looks whether a picture on the pages was replaced: nothing is read again, and the pages are made with
    /// the new one.
    fn look_at_pictures(&self) -> Outside {
        if self.companions.pictures_changed() {
            Outside::Companions
        } else {
            Outside::Nothing
        }
    }

    /// Reads the notations and the bibliography again: something that is not the text changed.
    fn read_companions(&mut self, now: Vec<Option<Written>>) -> Outside {
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.read_places();
        self.seen = now;
        Outside::Companions
    }

    /// The files someone else changed, those with unsaved work here first, then the others.
    fn told_apart(&self, changed: Changed) -> (Changed, Changed) {
        let texts = self.disk.texts(&self.folder, &self.document).ok().filter(|_| self.is_modified());
        let Some(texts) = texts else {
            // Without unsaved work there is nothing to ask; a document that cannot be written
            // as text was never read from one.
            return if self.is_modified() { (changed, Changed::default()) } else { (Changed::default(), changed) };
        };
        let at_work = self.disk.at_work(&texts);
        let (to_ask, quiet) = changed.chapters.into_iter().partition(|name| at_work.chapters.contains(name));
        (
            Changed { main: changed.main && at_work.main, chapters: to_ask },
            Changed { main: changed.main && !at_work.main, chapters: quiet },
        )
    }

    /// Before a save: takes what someone else changed in the text of the document, when nothing is
    /// lost by it. The look that would do it may be half a second away, and until then their text
    /// may name other chapters than the ones to save.
    pub(super) fn take_quiet(&mut self) {
        let changed = self.disk.changed(&self.folder);
        if changed.main && self.is_modified() {
            let (_, quiet) = self.told_apart(changed);
            if quiet.main {
                // What cannot be read holds the save up.
                let _ = self.read_quiet(&quiet);
            }
        }
    }

    /// Reads files again that have no unsaved work here, beside others that do. Says whether they
    /// could be: the text of the document may not name a chapter any more that has work here.
    fn read_quiet(&mut self, quiet: &Changed) -> Result<bool, SourceError> {
        if let Some(file) = self.chapter_alone().map(str::to_string) {
            return self.read_quiet_alone(&file, quiet).map(|()| true);
        }
        if !quiet.main {
            return self.read_chapters(&quiet.chapters).map(|()| true);
        }
        let texts = self.disk.texts(&self.folder, &self.document)?;
        let at_work = self.disk.at_work(&texts).chapters;
        let Some(text) = self.disk.read_around(&self.folder, &texts, &at_work)? else { return Ok(false) };
        self.turn_unseen(&text)?;
        // Everything may be somewhere else.
        self.history = History::default();
        let read = self.disk.texts(&self.folder, &self.document)?.chapters.into_iter().map(|(name, _)| name);
        let read = read.filter(|name| !at_work.contains(name)).collect();
        self.disk.says(&self.folder, &self.document, true, Some(&read));
        Ok(true)
    }

    /// Puts these chapters as they are in their files now in the place of what they are here. What
    /// can be undone in the others stays.
    fn read_chapters(&mut self, files: &BTreeSet<String>) -> Result<(), SourceError> {
        let was_saved = !self.is_modified();
        let text = self.disk.read_chapters(&self.folder, &self.document, files)?;
        let before = self.document.clone();
        self.turn_unseen(&text)?;
        self.history.chapters_replaced(&before, &self.document, files);
        self.disk.says(&self.folder, &self.document, false, Some(files));
        let left = self.disk.texts(&self.folder, &self.document).map(|texts| self.disk.at_work(&texts))?;
        if was_saved || left.is_empty() {
            self.saving.was_read(self.revision);
        }
        Ok(())
    }

    /// Changes the document into the one of a text, with no step to undo.
    fn turn_unseen(&mut self, text: &str) -> Result<(), SourceError> {
        let wanted = self.folder.parse(text, &self.companions.acronyms())?;
        Editor::new(&mut self.document, Stamp::default()).rewrite(&wanted)?;
        self.changed(None);
        self.mend_selection();
        Ok(())
    }

    /// Notes the dates of the files as they are. With `all` unset, a question about some of them
    /// is still to be asked: the next look then sees them again.
    pub(super) fn mark_seen(&mut self, all: bool) {
        self.asked = None;
        self.seen = if all { self.stamps() } else { Vec::new() };
        if all {
            self.starts_here();
        }
    }

    /// Notes that what is typed from now on starts from the files as they are.
    pub(super) fn starts_here(&mut self) {
        // Of a chapter open alone, the text is its own file, and the others are not its work.
        let names = if self.alone.is_some() { Vec::new() } else { self.disk.names() };
        self.saving.starts_from(&names);
    }

    /// The work of an earlier run was taken, and these files have changed since it started: they are
    /// someone else's version. The next look asks the person, and until then nothing is saved.
    pub(super) fn others_changed(&mut self, files: &[String]) {
        if !files.is_empty() {
            self.disk.not_ours(&self.folder, files);
            self.mark_seen(false);
        }
    }

    /// Takes the version of someone else of the chapters they changed, and drops the unsaved work
    /// of those chapters only. When one of them has no file here any more (it was put in the text
    /// of the document), there is no place to read it in: everything is read again, as
    /// [`OpenDocument::reload`] does. Nothing is done when the question is about the whole.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when a file cannot be read; the open document is unchanged.
    pub fn reload_chapters(&mut self) -> Result<(), FolderError> {
        let files: BTreeSet<String> = self.chapters_changed().into_iter().collect();
        if files.is_empty() {
            return Ok(());
        }
        if let Some(file) = self.chapter_alone().map(str::to_string) {
            return self.reload_alone(&file);
        }
        let texts = self.disk.texts(&self.folder, &self.document)?;
        // One that has no chapter here any more has no place to be read in.
        let are_here = files.iter().all(|file| texts.chapters.iter().any(|(name, _)| name == file));
        if !are_here || self.read_chapters(&files).is_err() {
            return self.reload();
        }
        self.mark_seen(true);
        Ok(())
    }

    /// Reads the document and its companions again from the files, dropping unsaved
    /// changes and the undo history.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be read; the open document is unchanged.
    pub fn reload(&mut self) -> Result<(), FolderError> {
        if let Some(file) = self.chapter_alone().map(str::to_string) {
            return self.reload_alone(&file);
        }
        let mut companions = Companions::of(&self.folder);
        let (text, mut disk) = OnDisk::read(&self.folder)?;
        let document = self.folder.parse(&text, &companions.acronyms())?;
        disk.says(&self.folder, &document, true, None);
        companions.read_bibliography(&self.folder, &document.meta.bibliography);
        self.companions = companions;
        self.files_changed();
        self.spelling.read_lists();
        self.replace(document);
        self.disk = disk;
        self.saving.was_read(self.revision);
        self.look_for_work_left();
        self.mark_seen(true);
        Ok(())
    }
}
