//! The recovery copies of a document or a presentation: its text as it was a moment ago, for when
//! the program stops before a save.
//!
//! They are in the data folder of this computer (`KeptWork` of `decker-container`), where neither a
//! synchronizer nor a co-author finds them. They are beside the text when the program was not told
//! of such a place, when that cannot be written, and for the text of a `.dkw` or `.dks` file, whose
//! folder is on this computer already: hidden there by a dot, `.document.md.recovery`.
//!
//! A run never writes in a copy it did not make: it takes the first name that is free,
//! `document.md.recovery` then `document.md.2.recovery`, so that work nobody answered for is there
//! at the next opening. `decker-container` knows these names too: a working folder that holds such
//! work is never removed.

use std::path::{Path, PathBuf};

use decker_container::{Area, KeptPlace, KeptWork};

mod started_from;

pub(crate) use started_from::StartedFrom;

use crate::folder::{is_presentation, Folder, FolderError};
use crate::put_whole::put_whole;

/// Whether this computer keeps unsaved work of the document or the presentation in a folder (or of
/// its text file): that of an app that has it open now, or what an earlier run left. For a program
/// that is about to change the files without an app, and must leave that to the person. Nothing is
/// taken nor removed.
///
/// An app writes its copy every 15 seconds. What was typed since the last one is not known here; the
/// app then sees that the files changed, and asks.
#[must_use]
pub fn has_unsaved_work(path: &Path, area: &Area) -> bool {
    let folder = if is_presentation(path) { Folder::of_presentation(path) } else { Folder::at(path) };
    let copies = Copies::of(&folder, Some(&KeptWork::beside(area)));
    let saved = folder.read_text().unwrap_or_default();
    copies.have_other_than(&saved) || copies.kept.as_ref().is_some_and(|kept| kept.moved().is_some())
}

/// The copies of one text, and the one this run writes.
#[derive(Debug)]
pub(crate) struct Copies {
    /// The file of the text.
    file: PathBuf,
    /// Where the copies are on this computer; `None` when they are beside the text.
    kept: Option<KeptPlace>,
    /// The copy this run wrote, if it did.
    own: Option<PathBuf>,
    /// What the files held when the work of this run started.
    started_from: StartedFrom,
}

impl Copies {
    /// The copies of the text of a folder, kept in `kept` when there is such a place.
    pub fn of(folder: &Folder, kept: Option<&KeptWork>) -> Copies {
        let file = folder.file().to_path_buf();
        Copies {
            kept: kept.and_then(|kept| kept.place_of(&file)),
            file,
            own: None,
            started_from: StartedFrom::default(),
        }
    }

    /// Writes a text as the copy of this run.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when it cannot be written.
    pub fn keep(&mut self, text: &str) -> Result<(), FolderError> {
        // Written every few seconds: it does not wait for the disk.
        self.write(text, false).map_err(|(copy, source)| refused(&copy, source))
    }

    /// Writes the copy before a save that touches several files, and waits until the disk has it: a
    /// save that is stopped half way is made whole from it.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when it cannot be written. It is said of the document: the person never
    /// heard of the copy, and it is the document that is not saved.
    pub fn keep_surely(&mut self, text: &str) -> Result<(), FolderError> {
        self.write(text, true).map_err(|(_, source)| refused(&self.file, source))
    }

    /// Writes the copy of this run on this computer, or beside the text when that cannot be. Gives
    /// the file that could not be written, and why.
    fn write(&mut self, text: &str, surely: bool) -> Result<(), (PathBuf, std::io::Error)> {
        if let Some(place) = self.kept.as_ref().map(|kept| kept.path().to_path_buf()) {
            let copy = self.name_in(&place, "");
            let ready = self.kept.as_mut().map_or(Ok(()), KeptPlace::prepare);
            match ready.and_then(|()| self.put(&copy, text, surely)) {
                Ok(()) => {
                    self.is_now(copy);
                    return Ok(());
                }
                Err(error) => log::warn!("{} is not written, but beside the text: {error}", copy.display()),
            }
        }
        let copy = self.name_in(self.folder(), ".");
        self.put(&copy, text, surely).map_err(|error| (copy.clone(), error))?;
        self.is_now(copy);
        Ok(())
    }

    /// Writes a copy, after what the files held when its work started.
    fn put(&self, copy: &Path, text: &str, surely: bool) -> std::io::Result<()> {
        if self.kept.is_some() {
            self.started_from.note(copy)?;
        }
        put_whole(copy, text.as_bytes(), surely)
    }

    /// Notes which copy has the work of this run. The one before, in the other place, has less.
    fn is_now(&mut self, copy: PathBuf) {
        if let Some(before) = self.own.replace(copy).filter(|before| Some(before) != self.own.as_ref()) {
            StartedFrom::remove(&before);
        }
    }

    /// Notes that the text and `others`, the files of its chapters, were read or written: what is
    /// typed from now on starts from them. Of a text whose copies are beside it by right, in a working
    /// folder, nothing is noted: whether its `.dkw` file changed is known otherwise.
    pub fn look(&mut self, others: &[String]) {
        // Of a folder that was renamed while the document is open, what was read is still good.
        if self.kept.is_some() && self.file.exists() {
            self.started_from = StartedFrom::now(self.folder(), std::iter::once(&self.name()).chain(others));
        }
    }

    /// The work of an earlier run, which started from `then`, is this run's now. Gives the names of
    /// the files that someone else changed since. `says_it` is whether a file holds what this work
    /// would write in it: then a save that was stopped half way wrote it, and the work goes on from it.
    pub fn goes_on_from(&mut self, then: StartedFrom, says_it: impl Fn(&str) -> bool) -> Vec<String> {
        self.started_from = then;
        let (ours, theirs): (Vec<_>, Vec<_>) =
            self.started_from.changed(self.folder()).into_iter().partition(|name| says_it(name));
        let folder = self.folder().to_path_buf();
        self.started_from.look_again(&folder, &ours);
        theirs
    }

    /// The latest copy that differs from what is saved, and its text: the work an earlier run did
    /// not save. The others wait for the next opening. `is_saved` says whether a text is the one
    /// that was just read from the disk.
    ///
    /// When there is none, the work of this text from when its folder had another path is looked
    /// for.
    pub fn latest(&self, is_saved: impl Fn(&str) -> bool) -> Option<(PathBuf, String)> {
        let found = self.latest_here(&is_saved).or_else(|| {
            let moved = self.kept.as_ref().is_some_and(KeptPlace::take_moved);
            moved.then(|| self.latest_here(&is_saved)).flatten()
        });
        if found.is_none() {
            self.tidy();
        }
        found
    }

    /// As [`Copies::latest`], of the copies that are where they should be.
    fn latest_here(&self, is_saved: impl Fn(&str) -> bool) -> Option<(PathBuf, String)> {
        let mut found = Vec::new();
        for copy in self.all() {
            let Ok(text) = std::fs::read_to_string(&copy) else { continue };
            if !is_saved(&text) {
                let written = std::fs::metadata(&copy).and_then(|data| data.modified()).ok();
                found.push((written, copy, text));
            } else {
                // It was saved after all: later, it would differ from the file and be taken for work.
                StartedFrom::remove(&copy);
            }
        }
        found.into_iter().max_by_key(|(written, ..)| *written).map(|(_, copy, text)| (copy, text))
    }

    /// Whether there is a copy that differs from `saved`. Nothing is taken nor removed.
    pub fn have_other_than(&self, saved: &str) -> bool {
        self.all().iter().any(|copy| std::fs::read_to_string(copy).is_ok_and(|text| text != saved))
    }

    /// Removes the copy of this run, if there is one.
    pub fn forget(&mut self) {
        if let Some(own) = self.own.take() {
            self.remove(&own);
        }
    }

    /// Removes a copy that was answered for.
    pub fn remove(&self, copy: &Path) {
        StartedFrom::remove(copy);
        self.tidy();
    }

    /// Leaves nothing on this computer for a text without unsaved work.
    fn tidy(&self) {
        if let Some(kept) = &self.kept {
            kept.tidy();
        }
    }

    /// The copy of this run in a folder: the one it wrote there, or the first name that is free.
    /// `hidden` is what the name starts with.
    fn name_in(&self, folder: &Path, hidden: &str) -> PathBuf {
        if let Some(own) = self.own.as_ref().filter(|own| own.parent() == Some(folder)) {
            return own.clone();
        }
        let name = self.name();
        let first = folder.join(format!("{hidden}{name}.recovery"));
        let numbered = |number: u32| folder.join(format!("{hidden}{name}.{number}.recovery"));
        let mut names = std::iter::once(first.clone()).chain((2..).map(numbered));
        names.find(|path| !path.exists()).unwrap_or(first)
    }

    /// Every copy of the text, of this run and of others, on this computer and beside it.
    fn all(&self) -> Vec<PathBuf> {
        let mut found = self.all_in(self.folder(), ".");
        found.extend(self.kept.iter().flat_map(|kept| self.all_in(kept.path(), "")));
        found
    }

    /// The copies of the text in a folder. `hidden` is what their names start with.
    fn all_in(&self, folder: &Path, hidden: &str) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
        let start = format!("{hidden}{}.", self.name());
        let is_copy = |entry: &std::fs::DirEntry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(end) = name.strip_prefix(&start) else { return false };
            let number = end.strip_suffix(".recovery").unwrap_or_default();
            end == "recovery" || (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        };
        entries.flatten().filter(is_copy).map(|entry| entry.path()).collect()
    }

    /// The folder of the text.
    fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    /// The name of the file of the text.
    fn name(&self) -> String {
        self.file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// What is said when the system refused a file.
fn refused(path: &Path, source: std::io::Error) -> FolderError {
    FolderError::Io { path: path.display().to_string(), source }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with a saved text, and the place of the work of this computer, in `computer/`.
    fn saved(home: &tempfile::TempDir, text: &str) -> (Folder, KeptWork) {
        std::fs::create_dir_all(home.path().join("paper")).expect("made");
        let folder = Folder::at(&home.path().join("paper"));
        folder.save_text(text).expect("it is saved");
        (folder, KeptWork::beside(&Area::at(&home.path().join("computer/open"))))
    }

    /// What a new run offers.
    fn offered(folder: &Folder, kept: &KeptWork) -> Option<(PathBuf, String)> {
        let saved = folder.read_text().expect("the text");
        Copies::of(folder, Some(kept)).latest(|text| text == saved)
    }

    /// Has a run keep a text and stop.
    fn stopped(folder: &Folder, kept: &KeptWork, text: &str) {
        Copies::of(folder, Some(kept)).keep(text).expect("the copy is written");
        // Two copies are told apart by their dates.
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    /// The files of a folder.
    fn files(folder: &Folder) -> usize {
        std::fs::read_dir(folder.path()).expect("listed").count()
    }

    #[test]
    fn a_run_writes_one_copy_away_from_the_folder_and_removes_it() {
        let home = tempfile::tempdir().expect("a folder to write in");
        let (folder, kept) = saved(&home, "Saved.\n");
        let mut copies = Copies::of(&folder, Some(&kept));
        copies.keep("One.\n").expect("written");
        copies.keep_surely("Two.\n").expect("written");
        let (copy, text) = offered(&folder, &kept).expect("offered");
        assert_eq!((copy.file_name(), text.as_str()), (Some("document.md.recovery".as_ref()), "Two.\n"));
        assert!(copy.starts_with(home.path().join("computer/kept")), "{copy:?}");
        assert_eq!(files(&folder), 1);
        copies.forget();
        assert_eq!(offered(&folder, &kept), None);
        assert_eq!(std::fs::read_dir(home.path().join("computer/kept")).expect("listed").count(), 0);
    }

    #[test]
    fn a_copy_that_says_what_is_saved_is_no_work_and_goes() {
        let home = tempfile::tempdir().expect("a folder to write in");
        let (folder, kept) = saved(&home, "Saved.\n");
        stopped(&folder, &kept, "First.\n");
        stopped(&folder, &kept, "Second.\n");
        assert_eq!(offered(&folder, &kept).map(|(_, text)| text).as_deref(), Some("Second.\n"));
        folder.save_text("Second.\n").expect("saved");
        assert_eq!(offered(&folder, &kept).map(|(_, text)| text).as_deref(), Some("First.\n"));
        folder.save_text("First.\n").expect("saved");
        assert_eq!(offered(&folder, &kept), None);
        folder.save_text("Something later.\n").expect("saved");
        assert_eq!(offered(&folder, &kept), None, "what was saved once is not offered as lost work");
    }

    #[test]
    fn when_the_place_cannot_be_written_the_copy_is_beside_the_text_and_found_there() {
        let home = tempfile::tempdir().expect("a folder to write in");
        let (folder, kept) = saved(&home, "Saved.\n");
        std::fs::write(home.path().join("computer"), "a file where the folder should be").expect("written");
        stopped(&folder, &kept, "Work.\n");
        assert!(folder.path().join(".document.md.recovery").is_file());
        assert_eq!(files(&folder), 3, "the text, the copy and what goes with it");
        std::fs::remove_file(home.path().join("computer")).expect("removed");
        assert_eq!(offered(&folder, &kept).map(|(_, text)| text).as_deref(), Some("Work.\n"));
        // The place comes back while a run is at work: the copy beside the text goes.
        StartedFrom::remove(&folder.path().join(".document.md.recovery"));
        std::fs::write(home.path().join("computer"), "again").expect("written");
        let mut copies = Copies::of(&folder, Some(&kept));
        copies.keep("One.\n").expect("written");
        std::fs::remove_file(home.path().join("computer")).expect("removed");
        copies.keep("Two.\n").expect("written");
        assert_eq!(files(&folder), 1);
        assert_eq!(offered(&folder, &kept).map(|(_, text)| text).as_deref(), Some("Two.\n"));
    }
}
