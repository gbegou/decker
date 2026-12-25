//! What of an open document or presentation is on the disk: which state is saved, which is in the
//! recovery copy, and what the person has still to be asked.
//!
//! The rules are those of `docs/dev/architecture/files.md` ("What is promised"). A document and a
//! presentation keep them the same way, so they share this: each gives the number of its present
//! state (its revision) and its text, and [`Saving`] decides what is written.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::folder::{Folder, FolderError};

/// A function called now and then, before the folder is looked at, with whether there is unsaved
/// work: the host brings the folder up to date with the `.dkw` file it was unpacked from.
type Watch = Box<dyn FnMut(bool) + Send>;

/// See the top of this file.
pub(crate) struct Saving {
    /// The revision that is in the file.
    saved: u64,
    /// The revision that is in the recovery copy.
    kept: u64,
    /// The recovery copy an earlier run left, until the person says what to do with it.
    offered: Option<PathBuf>,
    /// The revision a copy was made of elsewhere ("Save as"): it needs no recovery copy.
    elsewhere: Option<u64>,
    /// The files someone else wrote that were reported already, with their dates, not to say it
    /// again at every look.
    told: Vec<(String, Option<SystemTime>)>,
    /// See [`Watch`].
    watch: Option<Watch>,
}

// Written by hand: a function cannot be printed.
impl std::fmt::Debug for Saving {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Saving").field("saved", &self.saved).field("kept", &self.kept).finish_non_exhaustive()
    }
}

impl Saving {
    /// What a file just opened starts with, and the work an earlier run left, if it left some.
    /// `is_saved` says whether a text is what the disk holds: that is no work to offer.
    pub fn opened(folder: &Folder, is_saved: impl Fn(&str) -> bool) -> (Saving, Option<String>) {
        let (offered, text) = folder.recovery(is_saved).unzip();
        (Saving { saved: 0, kept: 0, offered, elsewhere: None, told: Vec::new(), watch: None }, text)
    }

    /// Whether the state `revision` is not in the file.
    pub fn is_modified(&self, revision: u64) -> bool {
        revision != self.saved
    }

    /// Notes that the file was read as the state `revision`.
    pub fn was_read(&mut self, revision: u64) {
        (self.saved, self.kept, self.told) = (revision, revision, Vec::new());
    }

    /// Saves the state `revision`: `write` puts it in the files and gives what it has to say, and
    /// refuses when someone else's version would be lost. The recovery copy goes last: until
    /// then, it has the work.
    pub fn save<T>(
        &mut self,
        folder: &Folder,
        revision: u64,
        write: impl FnOnce() -> Result<T, FolderError>,
    ) -> Result<T, FolderError> {
        self.set_aside(folder)?;
        let done = write()?;
        folder.forget_recovery();
        self.was_read(revision);
        Ok(done)
    }

    /// Whether the state `revision` is to be written in the recovery copy.
    pub fn wants_copy(&self, revision: u64) -> bool {
        self.is_modified(revision) && self.kept != revision && self.elsewhere != Some(revision)
    }

    /// Writes `text`, the state `revision`, in the recovery copy.
    pub fn keep(&mut self, folder: &Folder, revision: u64, text: &str) -> Result<(), FolderError> {
        self.set_aside(folder)?;
        folder.keep_recovery_text(text)?;
        self.kept = revision;
        Ok(())
    }

    /// Gives the copy of an earlier run a name of its own before this run writes one: a person who
    /// types before answering must not lose what they are asked about.
    fn set_aside(&mut self, folder: &Folder) -> Result<(), FolderError> {
        if let Some(offered) = &mut self.offered {
            *offered = folder.set_recovery_aside(offered)?;
        }
        Ok(())
    }

    /// The person took the work of the earlier run, which is now `text`, the state `revision`: it
    /// is this run's to keep.
    pub fn taken(&mut self, folder: &Folder, revision: u64, text: &str) -> Result<(), FolderError> {
        // The copy is written before the one it comes from goes.
        let from = self.offered.take();
        folder.keep_recovery_text(text)?;
        self.kept = revision;
        if let Some(from) = from.filter(|from| *from != folder.recovery_copy()) {
            let _ = std::fs::remove_file(from);
        }
        Ok(())
    }

    /// The person dropped the work of the earlier run.
    pub fn dropped(&mut self) {
        if let Some(copy) = self.offered.take() {
            // Nothing to do about a failure: it is offered again at the next opening.
            let _ = std::fs::remove_file(copy);
        }
    }

    /// Notes that a copy of the state `revision` was made elsewhere, and is the document from now
    /// on: this file stays as it was last saved, and has no work to offer at its next opening.
    /// What is typed here after that is kept as ever.
    pub fn kept_elsewhere(&mut self, folder: &Folder, revision: u64) {
        self.elsewhere = Some(revision);
        // The copy an earlier run left is not this work: nobody answered for it.
        if self.offered.as_ref().is_none_or(|offered| *offered != folder.recovery_copy()) {
            folder.forget_recovery();
            self.kept = self.saved;
        }
    }

    /// Goes on in `folder`, the copy that was made of the state `revision` ("Save as"): that state
    /// is what is saved there. `from` is the folder the work came from, which keeps nothing of it.
    pub fn goes_on(&mut self, from: &Folder, folder: &Folder, revision: u64) {
        self.kept_elsewhere(from, revision);
        // A copy has no recovery copy: there is nothing to offer.
        (*self, _) = Saving::opened(folder, |_| true);
        self.was_read(revision);
    }

    /// Sets what is called before each look at the folder.
    pub fn set_watch(&mut self, watch: impl FnMut(bool) + Send + 'static) {
        self.watch = Some(Box::new(watch));
    }

    /// Has the folder brought up to date before it is looked at.
    pub fn before_look(&mut self, revision: u64) {
        let modified = self.is_modified(revision);
        if let Some(watch) = &mut self.watch {
            watch(modified);
        }
    }

    /// Whether the versions someone else wrote, files with their dates, while there is unsaved work
    /// here, are still to be reported.
    pub fn is_news(&mut self, now: Vec<(String, Option<SystemTime>)>) -> bool {
        let is_news = self.told != now;
        self.told = now;
        is_news
    }
}
