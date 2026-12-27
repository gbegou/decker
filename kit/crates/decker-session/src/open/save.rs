//! Saving an open document, and what is kept of it meanwhile: the recovery copy, and going on with a
//! copy after "Save as".
//!
//! What a person is promised is in `docs/dev/architecture/files.md`. Which state is saved and which is
//! kept is known by [`Saving`](crate::saving::Saving), and what each file holds by [`OnDisk`]; here the
//! two are put together. What someone else does to the files is in `outside.rs`.

use std::path::Path;

use super::OpenDocument;
use crate::folder::{Folder, FolderError};
use crate::on_disk::OnDisk;

impl OpenDocument {
    /// Saves the document in its files. Gives the files of chapters that are no more and that stay
    /// in the folder, because someone else changed them: the person is told.
    ///
    /// # Errors
    ///
    /// [`FolderError::Changed`] when someone else wrote a file since it was read or written here,
    /// another [`FolderError`] when one cannot be written; the document stays modified.
    pub fn save(&mut self) -> Result<Vec<String>, FolderError> {
        self.save_it(false)
    }

    /// Saves the document even over what someone else wrote: the person was asked.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the file cannot be written; the document stays modified.
    pub fn save_over(&mut self) -> Result<Vec<String>, FolderError> {
        self.save_it(true)
    }

    /// Does the work of [`OpenDocument::save`] and [`OpenDocument::save_over`].
    fn save_it(&mut self, over: bool) -> Result<Vec<String>, FolderError> {
        if !over {
            self.take_quiet();
        }
        let (disk, folder, document) = (&mut self.disk, &self.folder, &self.document);
        let saved = self.saving.save(self.revision, |copies| disk.save(folder, document, over, copies));
        if saved.is_ok() {
            // The file says now what is used.
            self.document.put_right.clear();
        }
        // Also when it stopped half way: what was written is not someone else's. What someone
        // else wrote in a chapter with no work here was left alone: it is read at the next look.
        if self.disk.changed(&self.folder).is_empty() {
            self.mark_seen(true);
        } else if saved.is_ok() {
            self.mark_seen(false);
        }
        saved
    }

    /// Writes the recovery copy, if the document changed since the last one. Meant to
    /// be called now and then.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the copy cannot be written.
    pub fn keep_recovery(&mut self) -> Result<(), FolderError> {
        if self.saving.wants_copy(self.revision) {
            self.saving.keep(self.revision, &self.text()?)?;
        }
        Ok(())
    }

    /// Takes the text of a recovery copy as the document: the work the last run did not
    /// save. The document is then modified, and the copy stays until it is saved.
    ///
    /// # Errors
    ///
    /// [`FolderError::Format`] when the copy cannot be read; the document is unchanged.
    pub fn use_recovery(&mut self, text: &str) -> Result<(), FolderError> {
        if let Some(file) = self.chapter_alone().map(str::to_string) {
            return self.use_recovery_alone(&file, text);
        }
        let recovered = self.folder.parse(text, &self.companions.acronyms())?;
        self.replace(recovered);
        self.disk.adopt(&self.folder, &self.document);
        let written = self.disk.written_already(&self.folder, &self.document);
        let changed = self.saving.taken(self.revision, text, |name| written.contains(name))?;
        self.others_changed(&changed);
        self.look_for_work_left();
        Ok(())
    }

    /// Drops the recovery copy: the person chose the saved file.
    pub fn forget_recovery(&mut self) {
        self.saving.dropped();
    }

    /// Notes that a copy of the state `revision` was made elsewhere and is the document from now
    /// on ("Save as"): this file stays as it was last saved.
    pub fn kept_elsewhere(&mut self, revision: u64) {
        self.saving.kept_elsewhere(revision);
    }

    /// Goes on in the copy at `path`, just made of the state `revision` ("Save as"): the text, what
    /// can be undone and what is selected stay as they are, and what was typed since the copy was
    /// made is unsaved there. The files beside the text are read again, from the copy.
    pub fn goes_on(&mut self, path: &Path, revision: u64) {
        let folder = Folder::at(path);
        self.saving.goes_on(&folder, revision);
        self.folder = folder;
        self.disk = self.of_copy().unwrap_or_default();
        self.companions.read_notations(&self.folder);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.files_changed();
        self.spelling.goes_on(self.folder.path());
        self.mark_seen(true);
    }

    /// What the files of the copy the document goes on in hold.
    fn of_copy(&self) -> Result<OnDisk, FolderError> {
        let (text, mut disk) = OnDisk::read(&self.folder)?;
        let document = self.folder.parse(&text, &self.companions.acronyms())?;
        disk.says(&self.folder, &document, true, None);
        Ok(disk)
    }

    /// Has a function called now and then, before the folder is looked at, with whether there is
    /// unsaved work: the host uses it to bring the folder up to date with a `.dkw` file.
    pub fn watch(&mut self, watch: impl FnMut(bool) + Send + 'static) {
        self.saving.set_watch(watch);
    }
}
