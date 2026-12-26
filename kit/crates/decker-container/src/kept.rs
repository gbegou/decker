//! Where the unsaved work of a document that is a folder is kept: on this computer, away from the
//! folder.
//!
//! A folder can be in a place that is copied to other computers, or that several people share: a
//! recovery copy in it would be offered to a co-author, who could drop it. So the copies are in
//! `kept/`, beside `open/` (`area.rs`) in the data folder of decker, which stays on its computer:
//!
//! ```text
//! kept/
//!   3fa9c1d2e47b8a10/           the text /home/ana/thesis/document.md
//!     kept.json                 what the text and its folder were when the copy was written
//!     document.md.recovery      the copy; `.2.recovery` and so on for those of other runs
//!     document.md.recovery.held what the files held when that work started (decker-session)
//! ```
//!
//! The work is found by the path of the text. For a folder that was renamed or moved, the rules are
//! those of a `.dkw` file (`earlier.rs`): the work goes with it when the disk says that it is the
//! same folder (`mark.rs`), or when nothing is left at the old place and the text is the one the
//! work started from. A copy of a folder does not take the work of its original.
//!
//! What a `.dkw` or `.dks` file is unpacked in is on this computer already: its copies stay in the
//! working folder, whose care they are part of.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::area::{name_for, Area};
use crate::error::ContainerError;
use crate::full_path::existing_path;
use crate::mark::Mark;
use crate::one_window::{self, OnlyWindow};
use crate::stamp::bytes_stamp;
use crate::waiting::Waiting;

/// The name of the folder of the kept work, in the data folder of decker.
const FOLDER: &str = "kept";

/// The name of the note beside the copies of a text.
const NOTE_FILE: &str = "kept.json";

/// The ending of the names of the copies.
const COPY_ENDING: &str = ".recovery";

/// How long the work of a document that is gone is kept, from the day decker first finds it gone.
/// Long, since a folder on a disk that is not plugged in looks like one that is gone.
const KEPT_WITHOUT_DOCUMENT: Duration = Duration::from_secs(180 * DAY);

/// How long a folder without a copy stays: another decker may be about to write one in it.
const KEPT_EMPTY: Duration = Duration::from_secs(DAY);

/// The seconds of a day.
const DAY: u64 = 24 * 60 * 60;

/// The unsaved work kept on this computer: see the top of this file.
#[derive(Debug, Clone)]
pub struct KeptWork {
    /// The folder.
    root: PathBuf,
    /// The folder of the working folders, whose copies stay in them.
    open: PathBuf,
}

/// What the text and its folder were when a copy was written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Note {
    /// The file of the text, as a full path. One that is no text in Unicode cannot be noted: the
    /// copy is then beside the text.
    source: PathBuf,
    /// The mark of its folder. That of the file would not do: each save makes another file.
    folder: Mark,
    /// The stamp of what the file held; `None` when it could not be read.
    saved: Option<u64>,
    /// When the file was first found gone, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gone: Option<u64>,
}

impl Note {
    /// What there is to say of a text now.
    fn of(source: &Path) -> Note {
        let folder = source.parent().map(Mark::of).unwrap_or_default();
        let saved = std::fs::read(source).ok().map(|bytes| bytes_stamp(&bytes));
        Note { source: source.to_path_buf(), folder, saved, gone: None }
    }

    /// The note in a folder of `kept/`; `None` when there is none or it cannot be read.
    fn read(place: &Path) -> Option<Note> {
        serde_json::from_slice(&std::fs::read(place.join(NOTE_FILE)).ok()?).ok()
    }

    /// Writes the note, never leaving half of one.
    fn write(&self, place: &Path) -> std::io::Result<()> {
        let half = place.join(format!("{NOTE_FILE}.{}", std::process::id()));
        std::fs::write(&half, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&half, place.join(NOTE_FILE))
    }

    /// Whether the system says that there is no such text any more.
    fn is_gone(&self) -> bool {
        matches!(self.source.try_exists(), Ok(false))
    }

    /// Whether the text this note is of is now the one `now` is of, under another path.
    fn became(&self, now: &Note) -> bool {
        let same_name = self.source.file_name() == now.source.file_name();
        let same_text = self.saved.is_some() && self.saved == now.saved;
        same_name && (self.folder.is_same_file(now.folder) || (same_text && self.is_gone()))
    }
}

impl KeptWork {
    /// The place of the kept work beside that of the working folders.
    pub fn beside(area: &Area) -> KeptWork {
        KeptWork { root: area.root().with_file_name(FOLDER), open: area.root().to_path_buf() }
    }

    /// Where the copies of the text `file` are; `None` when they are to be beside it: it is in the
    /// working folder of a `.dkw` or `.dks` file, or there is no such folder.
    pub fn place_of(&self, file: &Path) -> Option<KeptPlace> {
        let folder = file.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let folder = existing_path(folder).ok()?;
        if existing_path(&self.open).is_ok_and(|open| folder.starts_with(open)) {
            return None;
        }
        let source = folder.join(file.file_name()?);
        let path = self.root.join(name_for(&source));
        Some(KeptPlace { root: self.root.clone(), path, note: Note::of(&source) })
    }

    /// Makes the caller the only window with the text `file`, until what is given is dropped; another
    /// one is refused, in this program or not, on this computer (see `one_window.rs`). `shown` is what
    /// the person calls it. Nothing is locked for the text of a `.dkw` or `.dks` file, which has a lock
    /// already, nor when this computer cannot.
    ///
    /// # Errors
    ///
    /// [`ContainerError::Busy`] when a window has it.
    pub fn hold(&self, file: &Path, shown: &Path) -> Result<Option<OnlyWindow>, ContainerError> {
        self.place_of(file).map(|place| one_window::hold(&place.path, shown)).transpose()
    }

    /// The work there is, of every document that no window has open: see [`crate::Waiting`].
    pub(crate) fn waiting(&self) -> impl Iterator<Item = Waiting> {
        let places = folders(&self.root).into_iter();
        let places = places.filter(|place| !copies(place).is_empty() && !one_window::is_held(place));
        places.map(|place| Waiting { document: Note::read(&place).map(|note| note.source), place })
    }

    /// Removes the work of documents that were found gone 180 days ago, and
    /// the folders with no work in them. The work of a document that is there is never touched,
    /// however old. Called once per run of decker; it costs a look at each folder.
    ///
    /// Returns how many folders it removed.
    pub fn sweep(&self) -> usize {
        self.sweep_at(SystemTime::now())
    }

    /// Does the work of [`KeptWork::sweep`], at a given time.
    fn sweep_at(&self, now: SystemTime) -> usize {
        one_window::sweep(&self.root, now);
        let places = folders(&self.root);
        places.into_iter().filter(|place| is_over(place, now) && std::fs::remove_dir_all(place).is_ok()).count()
    }
}

/// Whether what a folder of `kept/` holds is of no use to anyone at the time `now`. Notes, for a
/// document that is gone, when that was first seen.
fn is_over(place: &Path, now: SystemTime) -> bool {
    if copies(place).is_empty() {
        let written = std::fs::metadata(place).and_then(|data| data.modified()).ok();
        return written.and_then(|written| now.duration_since(written).ok()).is_some_and(|age| age >= KEPT_EMPTY);
    }
    // Without a note, nobody knows whose work it is: it stays, for the person to find.
    let Some(note) = Note::read(place) else { return false };
    let today = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let gone = note.is_gone().then(|| note.gone.unwrap_or(today));
    if gone != note.gone {
        // Nothing to do about a failure: it is noted at the next look.
        let _ = Note { gone, ..note }.write(place);
    }
    gone.is_some_and(|gone| today.saturating_sub(gone) >= KEPT_WITHOUT_DOCUMENT.as_secs())
}

/// Where the copies of one text are.
#[derive(Debug)]
pub struct KeptPlace {
    /// The folder of all the kept work.
    root: PathBuf,
    /// The folder of the copies of this text.
    path: PathBuf,
    /// What the text and its folder were when they were last looked at.
    note: Note,
}

impl KeptPlace {
    /// The folder of the copies. It is there once [`KeptPlace::prepare`] was called.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Makes the folder and notes what the text is now, before a copy is written in it: a copy
    /// always has a note.
    ///
    /// # Errors
    ///
    /// What the system says when the folder cannot be written.
    pub fn prepare(&mut self) -> std::io::Result<()> {
        // A folder that was renamed while the document is open is known by what it was before.
        if !self.note.is_gone() {
            self.note = Note::of(&self.note.source);
        }
        std::fs::create_dir_all(&self.path)?;
        if Note::read(&self.path).as_ref() != Some(&self.note) {
            self.note.write(&self.path)?;
        }
        Ok(())
    }

    /// Brings here the work of this text from when its folder had another path, if there is some;
    /// the latest, if there are several. Meant for when nothing waits here. Says whether it did. The work
    /// of a window that is open under the other path is left to it.
    pub fn take_moved(&self) -> bool {
        let Some(from) = self.latest_moved(|place| !one_window::is_held(place)) else { return false };
        if !copies(&self.path).is_empty() {
            return false;
        }
        let _ = std::fs::remove_dir_all(&self.path);
        if let Err(error) = std::fs::rename(&from, &self.path) {
            log::warn!("{} stays where it is: {error}", from.display());
            return false;
        }
        log::info!("{} was elsewhere when its unsaved work was kept", self.note.source.display());
        // Were this to fail, the work is found by its place all the same.
        let _ = self.note.write(&self.path);
        true
    }

    /// The latest work of this text from when its folder had another path. Nothing is moved.
    pub fn moved(&self) -> Option<PathBuf> {
        self.latest_moved(|_| true)
    }

    /// As [`KeptPlace::moved`], among the folders that `may_be` allows.
    fn latest_moved(&self, may_be: impl Fn(&Path) -> bool) -> Option<PathBuf> {
        let others = folders(&self.root).into_iter().filter(|other| *other != self.path);
        let mine = others.filter(|other| Note::read(other).is_some_and(|theirs| theirs.became(&self.note)));
        let mine = mine.filter(|other| may_be(other));
        mine.filter_map(|other| Some((latest_copy(&other)?, other))).max().map(|(_, place)| place)
    }

    /// Removes the folder when no copy is left in it.
    pub fn tidy(&self) {
        if copies(&self.path).is_empty() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// The folders in a folder; none when it is not there.
fn folders(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
}

/// The copies in a folder of `kept/`.
fn copies(place: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(place).into_iter().flatten().flatten();
    let is_copy = |path: &PathBuf| path.to_string_lossy().ends_with(COPY_ENDING);
    entries.map(|entry| entry.path()).filter(is_copy).collect()
}

/// When the latest copy of a folder of `kept/` was written; `None` when it has none.
fn latest_copy(place: &Path) -> Option<SystemTime> {
    copies(place).iter().filter_map(|copy| std::fs::metadata(copy).and_then(|data| data.modified()).ok()).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place with a `kept/` of its own and a document called `paper`.
    struct Desk {
        /// The temporary folder.
        home: tempfile::TempDir,
        /// The kept work.
        kept: KeptWork,
    }

    impl Desk {
        /// See [`Desk`].
        fn new() -> Desk {
            let home = tempfile::tempdir().unwrap();
            let kept = KeptWork::beside(&Area::at(&home.path().join("data/open")));
            let desk = Desk { home, kept };
            desk.document("paper", "Saved.");
            desk
        }

        /// The path of a name.
        fn path(&self, name: &str) -> PathBuf {
            self.home.path().join(name)
        }

        /// Writes a document that is a folder.
        fn document(&self, name: &str, text: &str) {
            std::fs::create_dir_all(self.path(name)).unwrap();
            std::fs::write(self.path(name).join("document.md"), text).unwrap();
        }

        /// The place of the work of a document.
        fn place(&self, name: &str) -> KeptPlace {
            self.kept.place_of(&self.path(name).join("document.md")).unwrap()
        }

        /// Keeps work for a document.
        fn keep(&self, name: &str) {
            let mut place = self.place(name);
            place.prepare().unwrap();
            std::fs::write(place.path().join("document.md.recovery"), "Work.").unwrap();
        }

        /// Whether the work of an earlier path is brought to a document.
        fn comes_to(&self, name: &str) -> bool {
            let place = self.place(name);
            place.take_moved() && copies(place.path()).len() == 1
        }
    }

    #[test]
    fn the_copies_of_an_open_file_stay_in_its_working_folder() {
        let desk = Desk::new();
        desk.document("data/open/12/paper", "Saved.");
        assert!(desk.kept.place_of(&desk.path("data/open/12/paper/document.md")).is_none());
        assert!(desk.kept.place_of(&desk.path("not there/document.md")).is_none());
        assert!(desk.place("paper").path().starts_with(desk.path("data/kept")));
    }

    #[test]
    fn the_work_goes_with_a_folder_that_is_renamed_whatever_became_of_its_text_and_its_old_place() {
        let desk = Desk::new();
        desk.keep("paper");
        std::fs::rename(desk.path("paper"), desk.path("renamed")).unwrap();
        desk.document("renamed", "Of a co-author.");
        desk.document("paper", "Another.");
        assert!(desk.comes_to("renamed"));
        assert!(!desk.comes_to("renamed"), "once");
        assert_eq!(folders(&desk.path("data/kept")).len(), 1);
        std::fs::rename(desk.path("renamed"), desk.path("again")).unwrap();
        assert!(desk.comes_to("again"), "the note is of its new place");
    }

    #[test]
    fn the_work_goes_with_a_folder_moved_to_another_disk_and_not_with_a_copy() {
        let desk = Desk::new();
        desk.keep("paper");
        // Another disk gives it another number, as a copy has.
        desk.document("copy", "Saved.");
        assert!(!desk.comes_to("copy"), "the original is there");
        std::fs::remove_dir_all(desk.path("paper")).unwrap();
        desk.document("other", "Something else.");
        assert!(!desk.comes_to("other"));
        assert!(desk.comes_to("copy"));
    }

    #[test]
    fn the_work_of_another_text_of_the_folder_stays_with_that_text() {
        let desk = Desk::new();
        // A chapter that was open alone.
        std::fs::write(desk.path("paper/tank.md"), "Saved.").unwrap();
        let mut chapter = desk.kept.place_of(&desk.path("paper/tank.md")).unwrap();
        chapter.prepare().unwrap();
        std::fs::write(chapter.path().join("tank.md.recovery"), "Work.").unwrap();
        assert!(!desk.comes_to("paper"));
        std::fs::rename(desk.path("paper"), desk.path("renamed")).unwrap();
        assert!(!desk.comes_to("renamed"));
        assert!(desk.kept.place_of(&desk.path("renamed/tank.md")).unwrap().take_moved());
    }

    #[test]
    fn work_that_comes_from_elsewhere_never_takes_the_place_of_work_that_is_here() {
        let desk = Desk::new();
        desk.keep("paper");
        std::fs::rename(desk.path("paper"), desk.path("renamed")).unwrap();
        desk.keep("renamed");
        assert!(!desk.place("renamed").take_moved());
        assert_eq!(folders(&desk.path("data/kept")).len(), 2, "both are there");
        // Of two that come from elsewhere, the latest does.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(desk.place("renamed").path().join("document.md.recovery"), "Later work.").unwrap();
        std::fs::rename(desk.path("renamed"), desk.path("again")).unwrap();
        assert!(desk.comes_to("again"));
        let copy = desk.place("again").path().join("document.md.recovery");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "Later work.");
    }

    #[cfg(unix)]
    #[test]
    fn a_document_the_system_cannot_look_for_is_not_gone() {
        let desk = Desk::new();
        desk.keep("paper");
        desk.document("copy", "Saved.");
        std::fs::rename(desk.path("paper"), desk.path("aside")).unwrap();
        // A link that leads to itself: the system answers with an error, as for a server that is away.
        std::os::unix::fs::symlink("paper", desk.path("paper")).unwrap();
        assert!(!desk.comes_to("copy"));
        assert_eq!(desk.kept.sweep_at(SystemTime::now() + Duration::from_secs(400 * DAY)), 0);
        std::fs::remove_file(desk.path("paper")).unwrap();
        assert!(desk.comes_to("copy"), "now it is");
    }

    #[test]
    fn a_folder_renamed_before_the_first_copy_is_known_by_what_it_was() {
        let desk = Desk::new();
        let mut place = desk.place("paper");
        std::fs::rename(desk.path("paper"), desk.path("renamed")).unwrap();
        place.prepare().unwrap();
        std::fs::write(place.path().join("document.md.recovery"), "Work.").unwrap();
        assert!(desk.comes_to("renamed"));
    }

    #[test]
    fn work_goes_180_days_after_its_document_was_found_gone_and_never_before() {
        let desk = Desk::new();
        desk.keep("paper");
        let start = SystemTime::now();
        let sweep = |days: u64| desk.kept.sweep_at(start + Duration::from_secs(days * DAY));
        assert_eq!(sweep(4000), 0, "the document is there");
        // On a disk that is not plugged in for some months.
        std::fs::rename(desk.path("paper"), desk.path("away")).unwrap();
        assert_eq!((sweep(4001), sweep(4180)), (0, 0));
        std::fs::rename(desk.path("away"), desk.path("paper")).unwrap();
        assert_eq!(sweep(4300), 0, "it is back");
        std::fs::remove_dir_all(desk.path("paper")).unwrap();
        assert_eq!((sweep(4301), sweep(4480), sweep(4481)), (0, 0, 1));
    }

    #[test]
    fn a_folder_without_work_goes_after_a_day_and_work_without_a_note_stays() {
        let desk = Desk::new();
        desk.place("paper").prepare().unwrap();
        let unknown = desk.path("data/kept/unknown");
        std::fs::create_dir_all(&unknown).unwrap();
        std::fs::write(unknown.join("document.md.recovery"), "Work.").unwrap();
        assert_eq!(desk.kept.sweep(), 0);
        assert_eq!(desk.kept.sweep_at(SystemTime::now() + Duration::from_secs(400 * DAY)), 1);
        assert!(unknown.exists());
        desk.keep("paper");
        desk.place("paper").tidy();
        assert_eq!(copies(desk.place("paper").path()).len(), 1, "work is never tidied away");
    }
}
