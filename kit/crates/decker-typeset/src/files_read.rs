//! Which files of the folder were read while typesetting, and of when: what tells that a picture was
//! replaced on the disk.
//!
//! What a document reads is known only once it is typeset: pictures, but also what its own Typst code
//! opens. So the run notes it here ([`Files::noted_in`](crate::Files::noted_in)), and whoever shows the pages
//! looks now and then whether one of these files is another one by now ([`FilesRead::changed`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// The date of each file read, by its path; `None` for one that was asked for and was not there.
type Dates = BTreeMap<PathBuf, Option<SystemTime>>;

/// The files that were read, each with the date it had. Shared by the runs, which may be on several
/// threads, and by the one who looks.
#[derive(Debug, Default)]
pub struct FilesRead(Mutex<Dates>);

impl FilesRead {
    /// Notes that a file was read, or was not there. The first date stays: a run that reads the new
    /// picture on one page may have kept another page made with the old one, and both are to be made again.
    pub(crate) fn note(&self, file: PathBuf, date: Option<SystemTime>) {
        self.dates().entry(file).or_insert(date);
    }

    /// Whether files are not the ones that were read any more: written again, gone, or come. Said once
    /// for each change.
    pub fn changed(&self) -> bool {
        let mut is_changed = false;
        for (file, date) in self.dates().iter_mut() {
            let now = date_of(file);
            is_changed |= now != *date;
            *date = now;
        }
        is_changed
    }

    /// What was noted, to note it again elsewhere.
    pub(crate) fn all(&self) -> Vec<(PathBuf, Option<SystemTime>)> {
        self.dates().iter().map(|(file, date)| (file.clone(), *date)).collect()
    }

    /// The table. A poisoned lock (another thread panicked while holding it) still holds a usable one.
    fn dates(&self) -> std::sync::MutexGuard<'_, Dates> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// When a file was last written; `None` when it is not there.
pub(crate) fn date_of(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|metadata| metadata.modified()).ok()
}
