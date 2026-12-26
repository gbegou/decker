//! One window for a document that is a folder, as for a file.
//!
//! Two windows with the same folder would each ask about what the other saves, and the second would
//! be offered the unsaved work of the first as that of a crash: dropping it there would remove the
//! only copy of it. So the text a window has open is locked, with the system's file locks:
//!
//! ```text
//! locks/3fa9c1d2e47b8a10      locked while /home/ana/thesis/document.md is open
//! kept/3fa9c1d2e47b8a10/      its unsaved work, if any (`kept.rs`)
//! ```
//!
//! **The lock is on this computer, and not in the folder.** One in the folder would be carried to the
//! other computers by a synchronizer, late, and would stay there after a crash: nobody could tell a
//! colleague who is writing from a computer that was switched off. The system takes this one back
//! when the program ends, however it ends, so there is no old lock to look after; the empty file says
//! nothing by itself. Between two computers, what protects the work is that a version of someone else is
//! never written over without asking.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::error::ContainerError;
use crate::working::{lock_file, Lock};

/// The name of the folder of the lock files, in the data folder of decker.
const FOLDER: &str = "locks";

/// How long a lock file stays without its document being opened. Whoever opens one at the very moment
/// it is removed has no lock, so they are not removed sooner: they are empty.
const KEPT: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The right to be the only window with a text, until this value is dropped.
#[derive(Debug)]
pub struct Held {
    /// The lock; `None` when this computer could not make one.
    _lock: Option<Lock>,
}

/// How often, and how far apart, a lock is asked for. Who looks whether a text is open takes its lock for
/// an instant, and the page of a browser that is loaded again opens its document while it is being closed.
const TRIES: (u32, Duration) = (5, Duration::from_millis(50));

/// The lock file of the text whose unsaved work is in `place`.
fn file_of(place: &Path) -> PathBuf {
    folder_beside(place.parent().unwrap_or(place)).join(place.file_name().unwrap_or_default())
}

/// The folder of the lock files, beside that of the unsaved work.
fn folder_beside(kept: &Path) -> PathBuf {
    kept.with_file_name(FOLDER)
}

/// Locks the text whose unsaved work is in `place`. `shown` is what the person calls it.
pub(crate) fn hold(place: &Path, shown: &Path) -> Result<Held, ContainerError> {
    let file = file_of(place);
    let made = file.parent().map_or(Ok(()), std::fs::create_dir_all);
    let lock =
        made.map_err(|error| ContainerError::io(&file, error)).and_then(|()| patiently(|| lock_file(&file, shown)));
    match lock {
        Ok(lock) => {
            lock.touch();
            Ok(Held { _lock: Some(lock) })
        }
        Err(busy @ ContainerError::Busy { .. }) => Err(busy),
        // A data folder that cannot be written keeps nobody from their document.
        Err(error) => {
            log::warn!("{} is opened without a lock: {error}", shown.display());
            Ok(Held { _lock: None })
        }
    }
}

/// Asks for a lock again for a moment, when it is taken.
fn patiently(ask: impl Fn() -> Result<Lock, ContainerError>) -> Result<Lock, ContainerError> {
    for _ in 1..TRIES.0 {
        match ask() {
            Err(ContainerError::Busy { .. }) => std::thread::sleep(TRIES.1),
            answered => return answered,
        }
    }
    ask()
}

/// Whether a window has the text whose unsaved work is in `place`.
pub(crate) fn is_held(place: &Path) -> bool {
    let file = file_of(place);
    file.exists() && matches!(lock_file(&file, place), Err(ContainerError::Busy { .. }))
}

/// Removes the lock files of documents that were not opened for a year. `kept` is the folder of the unsaved work.
pub(crate) fn sweep(kept: &Path, now: SystemTime) {
    for entry in std::fs::read_dir(folder_beside(kept)).into_iter().flatten().flatten() {
        let path = entry.path();
        let opened = entry.metadata().and_then(|data| data.modified()).ok();
        let is_old = opened.and_then(|opened| now.duration_since(opened).ok()).is_some_and(|age| age > KEPT);
        if is_old && !matches!(lock_file(&path, &path), Err(ContainerError::Busy { .. })) {
            // Nothing to do about a failure: it is tried again at the next run.
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Area, KeptWork, Waiting};

    /// A folder with a document, and the kept work of a computer.
    fn desk() -> (tempfile::TempDir, KeptWork, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let kept = KeptWork::beside(&Area::at(&home.path().join("data/open")));
        let text = home.path().join("paper/document.md");
        std::fs::create_dir_all(home.path().join("paper")).unwrap();
        std::fs::write(&text, "Saved.").unwrap();
        (home, kept, text)
    }

    #[test]
    fn a_text_has_one_window_however_it_is_named_and_the_folder_shows_nothing_of_it() {
        let (home, kept, text) = desk();
        let held = kept.hold(&text, &text).unwrap();
        let again = home.path().join("paper/../paper/document.md");
        let refused = kept.hold(&again, Path::new("My paper")).unwrap_err().to_string();
        assert!(refused.starts_with("My paper is already open"), "{refused}");
        // A chapter has a window of its own beside that of the whole.
        assert!(kept.hold(&home.path().join("paper/tank.md"), &text).is_ok());
        assert_eq!(std::fs::read_dir(home.path().join("paper")).unwrap().count(), 1);
        drop(held);
        assert!(kept.hold(&again, &text).is_ok());
    }

    #[test]
    fn the_unsaved_work_of_an_open_window_is_neither_taken_nor_said_to_be_left() {
        let (home, kept, text) = desk();
        let held = kept.hold(&text, &text).unwrap();
        let mut place = kept.place_of(&text).unwrap();
        place.prepare().unwrap();
        std::fs::write(place.path().join("document.md.recovery"), "Work.").unwrap();
        let area = Area::at(&home.path().join("data/open"));
        assert_eq!(Waiting::all(&area), []);
        // The folder is renamed under the window, and opened under its new name.
        std::fs::rename(home.path().join("paper"), home.path().join("renamed")).unwrap();
        let renamed = kept.place_of(&home.path().join("renamed/document.md")).unwrap();
        assert!(renamed.moved().is_some() && !renamed.take_moved());
        drop(held);
        assert_eq!(Waiting::all(&area).len(), 1);
        assert!(renamed.take_moved());
    }

    #[test]
    fn a_computer_that_cannot_lock_opens_the_document_all_the_same() {
        let (home, kept, text) = desk();
        std::fs::write(home.path().join("data"), "A file in the place of the data folder.").unwrap();
        assert!(kept.hold(&text, &text).is_ok());
        assert!(kept.hold(&text, &text).is_ok());
    }

    #[test]
    fn a_lock_file_goes_after_a_year_and_never_under_a_window() {
        let (home, kept, text) = desk();
        let held = kept.hold(&text, &text).unwrap();
        let root = home.path().join("data/kept");
        let count = || std::fs::read_dir(root.with_file_name(FOLDER)).unwrap().count();
        let later = SystemTime::now() + KEPT + Duration::from_secs(60);
        sweep(&root, later);
        assert_eq!(count(), 1);
        drop(held);
        sweep(&root, SystemTime::now());
        assert_eq!(count(), 1);
        sweep(&root, later);
        assert_eq!(count(), 0);
    }
}
