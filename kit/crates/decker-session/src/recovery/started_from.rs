//! What the files of a document held when the unsaved work of a recovery copy started from them.
//!
//! Work that is taken back over a file that someone else changed since would undo what they did: it
//! is told by this, and the person is asked. It is written beside each copy, as
//! `document.md.recovery.held`: a number for each file, and nothing of what is in them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use decker_container::bytes_stamp;
use serde::{Deserialize, Serialize};

/// See the top of this file. The files are named from the folder of the text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartedFrom(BTreeMap<String, u64>);

impl StartedFrom {
    /// What these files hold now, those that can be read.
    pub fn now<'a>(folder: &Path, files: impl Iterator<Item = &'a String>) -> StartedFrom {
        StartedFrom(files.filter_map(|name| Some((name.clone(), stamp_of(&folder.join(name))?))).collect())
    }

    /// Notes what these files hold now, and leaves the others as they were noted.
    pub fn look_again(&mut self, folder: &Path, files: &[String]) {
        self.0.extend(StartedFrom::now(folder, files.iter()).0);
    }

    /// Where it is written for a copy.
    fn beside(copy: &Path) -> PathBuf {
        let mut name = copy.as_os_str().to_owned();
        name.push(".held");
        PathBuf::from(name)
    }

    /// Reads what goes with a copy; `None` when nobody noted it.
    pub fn of(copy: &Path) -> Option<StartedFrom> {
        serde_json::from_slice(&std::fs::read(StartedFrom::beside(copy)).ok()?).ok()
    }

    /// Writes it for a copy that is about to be written.
    pub fn note(&self, copy: &Path) -> std::io::Result<()> {
        if StartedFrom::of(copy).as_ref() == Some(self) {
            return Ok(());
        }
        crate::put_whole::put_whole(&StartedFrom::beside(copy), &serde_json::to_vec(self)?, false)
    }

    /// Removes a copy, and what goes with it.
    pub fn remove(copy: &Path) {
        // Nothing to do about a failure: the copy is looked at again at the next opening.
        let _ = std::fs::remove_file(copy);
        let _ = std::fs::remove_file(StartedFrom::beside(copy));
    }

    /// The files that hold something else now. One that is gone is no version of anybody.
    pub fn changed(&self, folder: &Path) -> Vec<String> {
        let is_other = |(name, then): &(&String, &u64)| stamp_of(&folder.join(name)).is_some_and(|now| now != **then);
        self.0.iter().filter(is_other).map(|(name, _)| name.clone()).collect()
    }
}

/// The stamp of what a file holds; `None` when it cannot be read.
fn stamp_of(file: &Path) -> Option<u64> {
    std::fs::read(file).ok().map(|bytes| bytes_stamp(&bytes))
}
