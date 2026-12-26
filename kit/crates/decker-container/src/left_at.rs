//! Where each document was left, kept on this computer.
//!
//! The next opening offers to go on from there. The place is in `left/`, beside `open/` and
//! `kept/` in the data folder of decker, and never in the document: a co-author has a place of
//! their own, and a copy made for an anonymous review must not say what its author was working on.
//!
//! There is a small file for each document, named by the same number of its full path as in
//! `kept/` (`kept.rs`). What is in it is the affair of who writes it. A document that was renamed
//! has no place until it is closed again: nothing is lost with it that is worth a search.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::area::{name_for, Area};
use crate::full_path::existing_path;

/// The name of the folder of the places, in the data folder of decker.
const FOLDER: &str = "left";

/// How long a place is kept without the document being closed again: after a year, nobody
/// remembers what they were at.
const KEPT: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The places where documents were left: see the top of this file.
#[derive(Debug, Clone)]
pub struct LeftPlaces {
    /// The folder.
    root: PathBuf,
}

impl LeftPlaces {
    /// The places beside the working folders.
    pub fn beside(area: &Area) -> LeftPlaces {
        LeftPlaces { root: area.root().with_file_name(FOLDER) }
    }

    /// The file of the place of a document: the same one however its path is written.
    fn file_of(&self, document: &Path) -> PathBuf {
        let path = existing_path(document).unwrap_or_else(|_| document.to_path_buf());
        self.root.join(format!("{}.json", name_for(&path)))
    }

    /// Where a document was left; `None` when that is not known.
    pub fn of<T: DeserializeOwned>(&self, document: &Path) -> Option<T> {
        serde_json::from_slice(&std::fs::read(self.file_of(document)).ok()?).ok()
    }

    /// Notes where a document is left, never leaving half a file.
    ///
    /// # Errors
    ///
    /// What the system says when it cannot be written.
    pub fn note<T: Serialize>(&self, document: &Path, place: &T) -> std::io::Result<()> {
        let file = self.file_of(document);
        std::fs::create_dir_all(&self.root)?;
        let half = file.with_extension(std::process::id().to_string());
        std::fs::write(&half, serde_json::to_vec(place)?)?;
        std::fs::rename(&half, file)
    }

    /// Removes the places noted more than a year ago. Called once per run of decker.
    pub fn sweep(&self) {
        self.sweep_at(SystemTime::now());
    }

    /// Does the work of [`LeftPlaces::sweep`], at a given time.
    fn sweep_at(&self, now: SystemTime) {
        for entry in std::fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let written = entry.metadata().and_then(|data| data.modified()).ok();
            if written.and_then(|written| now.duration_since(written).ok()).is_some_and(|age| age > KEPT) {
                // Nothing to do about a failure: it is tried again at the next run.
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_found_again_by_its_document_only_and_for_a_year() {
        let home = tempfile::tempdir().unwrap();
        let document = home.path().join("document.md");
        std::fs::write(&document, "Waves.").unwrap();
        let places = LeftPlaces::beside(&Area::at(&home.path().join("data/open")));
        assert_eq!(places.of::<String>(&document), None);
        places.note(&document, &"Methods").unwrap();
        places.note(&document, &"Results").unwrap();
        assert_eq!(places.of::<String>(&document).as_deref(), Some("Results"));
        assert_eq!(places.of::<String>(&home.path().join("./document.md")).as_deref(), Some("Results"));
        assert_eq!(places.of::<String>(&home.path().join("other.md")), None);
        assert_eq!(std::fs::read_dir(home.path().join("data/left")).unwrap().count(), 1);

        places.sweep();
        assert!(places.of::<String>(&document).is_some());
        places.sweep_at(SystemTime::now() + KEPT + Duration::from_secs(60));
        assert_eq!(places.of::<String>(&document), None);
    }
}
