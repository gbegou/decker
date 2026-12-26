//! Which version of a file is on the disk: what tells that another program wrote it.
//!
//! The date of a file is not enough. A system writes it with the ticks of its clock: 16 milliseconds
//! apart on Windows, up to two seconds on a USB stick or a shared folder. What someone else writes
//! in the tick the file was read or written in has the same date, often with the same length, and
//! would be written over without a question. So a version is also a number made from what the file
//! holds.
//!
//! Reading every file at each look would be long. A file whose date was seen a while ago already
//! ([`SETTLED`]) gets another one when it is written now: it is not read again until then. Before a
//! save it is read whatever its date says ([`Written::now`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use decker_container::bytes_stamp;

/// Longer than the ticks of the dates of any disk: those of FAT are two seconds apart. It is counted
/// from when the date was first seen here, not from the date: the clock of a shared folder may be
/// late.
const SETTLED: Duration = Duration::from_secs(3);

/// How many files are remembered; past that, they are read again.
const REMEMBERED: usize = 4096;

/// What was seen of the files, by their paths.
static SEEN: Mutex<BTreeMap<PathBuf, Seen>> = Mutex::new(BTreeMap::new());

/// What was last seen of a file.
#[derive(Debug, Clone, Copy)]
struct Seen {
    /// Its version.
    version: Written,
    /// When its date was first seen.
    since: Instant,
    /// When it was last read.
    read: Instant,
}

/// A version of a file. Two that differ tell that the file was written in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Written {
    /// When it was written, as the system says.
    modified: Option<SystemTime>,
    /// Its length.
    length: u64,
    /// The number of what it holds; `None` when it could not be read, or was not to be.
    holds: Option<u64>,
}

impl Written {
    /// The version of a file by its date and its length alone, for one nothing is ever written over;
    /// `None` when there is no file.
    pub fn dated(path: &Path) -> Option<Written> {
        let metadata = std::fs::metadata(path).ok()?;
        Some(Written { modified: metadata.modified().ok(), length: metadata.len(), holds: None })
    }

    /// The version of a file, for a look now and then; `None` when there is no file.
    pub fn of(path: &Path) -> Option<Written> {
        Written::seen_at(path, Instant::now(), false)
    }

    /// The version of a file, which is read whatever is known of it: before it is written over.
    pub fn now(path: &Path) -> Option<Written> {
        Written::seen_at(path, Instant::now(), true)
    }

    /// Whether the file held these bytes.
    pub fn is_of(&self, bytes: &[u8]) -> bool {
        self.holds == Some(bytes_stamp(bytes))
    }

    /// The version of a file looked at at a moment; `surely`, it is read in any case.
    fn seen_at(path: &Path, at: Instant, surely: bool) -> Option<Written> {
        let dated = Written::dated(path)?;
        let files = || SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        let known = files().get(path).copied();
        let known = known.filter(|seen| Written { holds: None, ..seen.version } == dated);
        let is_settled = |seen: &Seen| seen.read.saturating_duration_since(seen.since) >= SETTLED;
        if let Some(seen) = known.filter(|seen| !surely && is_settled(seen)) {
            return Some(seen.version);
        }
        let Ok(bytes) = std::fs::read(path) else {
            // Another program holds it for a moment: nothing says that it changed.
            return Some(known.map_or(dated, |seen| seen.version));
        };
        let version = Written { holds: Some(bytes_stamp(&bytes)), ..dated };
        let mut files = files();
        if files.len() >= REMEMBERED {
            files.clear();
        }
        files.insert(path.to_path_buf(), Seen { version, since: known.map_or(at, |seen| seen.since), read: at });
        Some(version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a file with a given date, as another program does in the same tick of the clock.
    fn write(path: &Path, text: &str, date: SystemTime) {
        std::fs::write(path, text).expect("written");
        let file = std::fs::File::options().write(true).open(path).expect("opened");
        file.set_modified(date).expect("dated");
    }

    #[test]
    fn a_change_in_the_same_tick_with_the_same_length_is_another_version() {
        let place = tempfile::tempdir().expect("a folder");
        let (path, date) = (place.path().join("document.md"), SystemTime::now());
        write(&path, "One.\n", date);
        let start = Instant::now();
        let first = Written::seen_at(&path, start, false).expect("there");
        assert!(first.is_of(b"One.\n"));
        write(&path, "Two.\n", date);
        assert_eq!(
            Written::dated(&path),
            Some(Written { holds: None, ..first }),
            "the date and the length say nothing"
        );
        let second = Written::seen_at(&path, start + SETTLED / 2, false).expect("there");
        assert!(second != first && second.is_of(b"Two.\n"));
        assert_eq!(Written::of(&place.path().join("none")), None);
    }

    #[test]
    fn a_file_whose_date_is_old_is_read_again_only_before_it_is_written_over() {
        let place = tempfile::tempdir().expect("a folder");
        let (path, date) = (place.path().join("refs.bib"), SystemTime::now());
        write(&path, "One.\n", date);
        let start = Instant::now();
        let first = Written::seen_at(&path, start, false);
        assert_eq!(Written::seen_at(&path, start + SETTLED, false), first);
        // Only a program that gives the file its old date back does this so late.
        write(&path, "Two.\n", date);
        assert_eq!(Written::seen_at(&path, start + 2 * SETTLED, false), first);
        assert_ne!(Written::seen_at(&path, start + 2 * SETTLED, true), first);
        write(&path, "Six.\n", date + Duration::from_secs(1));
        assert!(Written::seen_at(&path, start + 3 * SETTLED, false).expect("there").is_of(b"Six.\n"));
    }
}
