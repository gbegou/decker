//! What of an open document or presentation is on the disk: which state is saved, which is in the
//! recovery copy, and what the person has still to be asked.
//!
//! The rules are those of `docs/dev/architecture/files.md` ("What is promised"). A document and a
//! presentation keep them the same way, so they share this: each gives the number of its present
//! state (its revision) and its text, and [`Saving`] decides what is written.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use decker_container::KeptWork;

use crate::folder::{Folder, FolderError, Written};
use crate::recovery::{Copies, StartedFrom};

/// How long the word of a window that a field holds something is believed. A field sends after a pause in
/// the typing; a window that went away without a word must not keep the session from its files.
const HELD_AT_MOST: Duration = Duration::from_secs(60);

/// A function called now and then, before the folder is looked at, with whether there is unsaved
/// work: the host brings the folder up to date with the `.dkw` file it was unpacked from.
type Watch = Box<dyn FnMut(bool) + Send>;

/// See the top of this file.
pub(crate) struct Saving {
    /// The revision that is in the file.
    saved: u64,
    /// The revision that is in the recovery copy.
    kept: u64,
    /// The recovery copies: this run's, and those of earlier ones.
    copies: Copies,
    /// Where this computer keeps the copies of documents that are folders, for the document the
    /// session goes on with after "Save as".
    place: Option<KeptWork>,
    /// The recovery copy an earlier run left, until the person says what to do with it.
    offered: Option<PathBuf>,
    /// What the files held when that work started.
    offered_from: Option<StartedFrom>,
    /// The revision a copy was made of elsewhere ("Save as"): it needs no recovery copy.
    elsewhere: Option<u64>,
    /// The files someone else wrote that were reported already, with their dates, not to say it
    /// again at every look.
    told: Vec<(String, Option<Written>)>,
    /// See [`Watch`].
    watch: Option<Watch>,
    /// Since when a field of a window holds something typed that the session was not sent.
    held_in_window: Option<Instant>,
}

// Written by hand: a function cannot be printed.
impl std::fmt::Debug for Saving {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Saving").field("saved", &self.saved).field("kept", &self.kept).finish_non_exhaustive()
    }
}

/// What a file held when a script began, with nothing unsaved: a script that fails puts the work back, which is then
/// saved as before (`open/script.rs`).
#[derive(Debug)]
pub struct SavedText {
    /// The state that was saved.
    revision: u64,
    /// Its text.
    text: String,
}

impl Saving {
    /// The state `revision` and its `text`, when it is what the file holds.
    pub fn saved_text(&self, revision: u64, text: impl FnOnce() -> Option<String>) -> Option<SavedText> {
        let text = text().filter(|_| !self.is_modified(revision))?;
        Some(SavedText { revision, text })
    }

    /// Notes that what a script did was taken back: the state `revision`, whose text is `text`, is saved when it says
    /// what the file held `before`. Not when something was saved meanwhile, by the script itself.
    pub fn taken_back(&mut self, before: &SavedText, revision: u64, text: &str) {
        if self.saved == before.revision && text == before.text {
            // The recovery copy, when the script was long enough for one, is of work that is gone.
            self.copies.forget();
            (self.saved, self.kept) = (revision, revision);
        }
    }

    /// What a file just opened starts with, and the work an earlier run left, if it left some.
    /// `place` is where this computer keeps such work, if it is not beside the text. `is_saved` says
    /// whether a text is what the disk holds: that is no work to offer.
    pub fn opened(
        folder: &Folder,
        place: Option<KeptWork>,
        is_saved: impl Fn(&str) -> bool,
    ) -> (Saving, Option<String>) {
        let mut saving = Saving::fresh(folder, place);
        let (offered, text) = saving.copies.latest(is_saved).unzip();
        saving.offered_from = offered.as_deref().and_then(StartedFrom::of);
        saving.offered = offered;
        (saving, text)
    }

    /// What a file starts with when no work is waiting for it.
    fn fresh(folder: &Folder, place: Option<KeptWork>) -> Saving {
        let copies = Copies::of(folder, place.as_ref());
        Saving {
            saved: 0,
            kept: 0,
            copies,
            place,
            offered: None,
            offered_from: None,
            elsewhere: None,
            told: Vec::new(),
            watch: None,
            held_in_window: None,
        }
    }

    /// Whether an earlier run left unsaved work of another text, `folder`, whose file holds `saved`.
    pub fn has_work_of(&self, folder: &Folder, saved: &str) -> bool {
        Copies::of(folder, self.place.as_ref()).have_other_than(saved)
    }

    /// Whether the state `revision` is not in the file.
    pub fn is_modified(&self, revision: u64) -> bool {
        revision != self.saved
    }

    /// Notes that the text and `others`, the files of its chapters by their names from its folder,
    /// were read or written here: what is typed from now on starts from them.
    pub fn starts_from(&mut self, others: &[String]) {
        self.copies.look(others);
    }

    /// Notes that the file was read as the state `revision`. What this run had kept aside was in
    /// the file already, or the person dropped it: it is not offered later.
    pub fn was_read(&mut self, revision: u64) {
        self.copies.forget();
        (self.saved, self.kept, self.told) = (revision, revision, Vec::new());
    }

    /// Saves the state `revision`: `write` puts it in the files and gives what it has to say, and
    /// refuses when someone else's version would be lost. It is given the recovery copies, for a
    /// save of several files. The copy of this run goes last: until then, it has the work.
    pub fn save<T>(
        &mut self,
        revision: u64,
        write: impl FnOnce(&mut Copies) -> Result<T, FolderError>,
    ) -> Result<T, FolderError> {
        let done = write(&mut self.copies)?;
        self.was_read(revision);
        Ok(done)
    }

    /// Whether the state `revision` is to be written in the recovery copy.
    pub fn wants_copy(&self, revision: u64) -> bool {
        self.is_modified(revision) && self.kept != revision && self.elsewhere != Some(revision)
    }

    /// Writes `text`, the state `revision`, in the recovery copy.
    pub fn keep(&mut self, revision: u64, text: &str) -> Result<(), FolderError> {
        self.copies.keep(text)?;
        self.kept = revision;
        Ok(())
    }

    /// The person took the work of the earlier run, which is now `text`, the state `revision`: it
    /// is this run's to keep. Gives the names of the files that someone else changed since that work
    /// started: saving it would undo what they did. A file that `says_it` already, what this work would
    /// write in it, is none of them.
    pub fn taken(
        &mut self,
        revision: u64,
        text: &str,
        says_it: impl Fn(&str) -> bool,
    ) -> Result<Vec<String>, FolderError> {
        let changed = self.offered_from.take().map(|then| self.copies.goes_on_from(then, says_it)).unwrap_or_default();
        // The copy is written before the one it comes from goes.
        self.keep(revision, text)?;
        self.dropped();
        Ok(changed)
    }

    /// The person dropped the work of the earlier run.
    pub fn dropped(&mut self) {
        if let Some(copy) = self.offered.take() {
            self.copies.remove(&copy);
        }
    }

    /// Notes that a copy of the state `revision` was made elsewhere, and is the document from now
    /// on: this file stays as it was last saved, and has no work to offer at its next opening.
    /// What is typed here after that is kept as ever.
    /// The copy an earlier run left stays: it is not this work, and nobody answered for it.
    pub fn kept_elsewhere(&mut self, revision: u64) {
        self.elsewhere = Some(revision);
        self.copies.forget();
        self.kept = self.saved;
    }

    /// Goes on in `folder`, the copy that was made of the state `revision` ("Save as"): that state
    /// is what is saved there. The folder the work came from keeps nothing of it.
    pub fn goes_on(&mut self, folder: &Folder, revision: u64) {
        self.kept_elsewhere(revision);
        // A copy has no recovery copy: there is nothing to offer.
        *self = Saving::fresh(folder, self.place.take());
        self.was_read(revision);
    }

    /// Notes whether a field of a window holds something typed that was not sent.
    pub fn held_in_window(&mut self, holds: bool) {
        self.held_in_window = holds.then(Instant::now);
    }

    /// Whether the files are not to be looked at now: what a field holds is about what was read, and the
    /// session does not know yet that there is unsaved work. Read again now, the files would give what is
    /// typed another text, or another slide, to go to.
    pub fn is_look_put_off(&self) -> bool {
        self.held_in_window.is_some_and(|since| since.elapsed() < HELD_AT_MOST)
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
    pub fn is_news(&mut self, now: Vec<(String, Option<Written>)>) -> bool {
        let is_news = self.told != now;
        self.told = now;
        is_news
    }
}
