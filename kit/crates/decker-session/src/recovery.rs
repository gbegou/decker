//! The recovery copies of a document or a presentation: its text as it was a moment ago, in a
//! hidden file beside it, for when the program stops before a save.
//!
//! `document.md` has its copy in `.document.md.recovery`. A copy that an earlier run left, and
//! that the person has not answered for when this run needs the name, gets a number:
//! `.document.md.2.recovery`. `decker-container` knows these names too: a working folder that
//! holds such work is never removed.

use std::path::{Path, PathBuf};

use crate::folder::{Folder, FolderError};
use crate::put_whole::put_whole;

impl Folder {
    /// Writes a text as the recovery copy: what a document and a presentation share.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when it cannot be written.
    pub fn keep_recovery_text(&self, text: &str) -> Result<(), FolderError> {
        let copy = self.recovery_copy();
        // Written every few seconds: it does not wait for the disk.
        put_whole(&copy, text.as_bytes(), false).map_err(|source| self.io(&copy, source))
    }

    /// Writes the recovery copy before a save that touches several files, and waits until the disk
    /// has it: a save that is stopped half way is made whole from it.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when it cannot be written. It is said of the document: the person never
    /// heard of the copy, and it is the document that is not saved.
    pub(crate) fn keep_recovery_surely(&self, text: &str) -> Result<(), FolderError> {
        put_whole(&self.recovery_copy(), text.as_bytes(), true).map_err(|source| self.io(self.file(), source))
    }

    /// The latest recovery copy that differs from what is saved, and its text: the work an
    /// earlier run did not save. The others wait for the next opening. `is_saved` says whether a
    /// text is the one that was just read from the disk.
    pub(crate) fn recovery(&self, is_saved: impl Fn(&str) -> bool) -> Option<(PathBuf, String)> {
        let mut found = Vec::new();
        for copy in self.recovery_copies() {
            let Ok(text) = std::fs::read_to_string(&copy) else { continue };
            if !is_saved(&text) {
                let written = std::fs::metadata(&copy).and_then(|data| data.modified()).ok();
                found.push((written, copy, text));
            } else {
                // It was saved after all: later, it would differ from the file and be taken for work.
                let _ = std::fs::remove_file(&copy);
            }
        }
        found.into_iter().max_by_key(|(written, ..)| *written).map(|(_, copy, text)| (copy, text))
    }

    /// Removes the recovery copy of this run, if there is one.
    pub fn forget_recovery(&self) {
        // Nothing to do about a failure: the copy is looked at again at the next opening.
        let _ = std::fs::remove_file(self.recovery_copy());
    }

    /// Where this run keeps its recovery copy: `document.md` gives `.document.md.recovery`. The
    /// dot hides it in file listings.
    pub(crate) fn recovery_copy(&self) -> PathBuf {
        self.file().with_file_name(format!(".{}.recovery", self.name()))
    }

    /// Gives a copy of an earlier run a name of its own, when it has the one this run writes
    /// under. Gives where it is now.
    pub(crate) fn set_recovery_aside(&self, copy: &Path) -> Result<PathBuf, FolderError> {
        if copy != self.recovery_copy() || !copy.exists() {
            return Ok(copy.to_path_buf());
        }
        let numbered = |number: u32| self.file().with_file_name(format!(".{}.{number}.recovery", self.name()));
        let free = (2..).map(numbered).find(|path| !path.exists()).unwrap_or_else(|| copy.to_path_buf());
        std::fs::rename(copy, &free).map_err(|source| self.io(copy, source))?;
        Ok(free)
    }

    /// Every recovery copy of the file, this run's and those with a number.
    fn recovery_copies(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(self.path()) else { return Vec::new() };
        let start = format!(".{}.", self.name());
        let is_copy = |entry: &std::fs::DirEntry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(end) = name.strip_prefix(&start) else { return false };
            let number = end.strip_suffix(".recovery").unwrap_or_default();
            end == "recovery" || (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        };
        entries.flatten().filter(is_copy).map(|entry| entry.path()).collect()
    }

    /// The name of the file of the text.
    fn name(&self) -> String {
        self.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a folder offers.
    fn recovery(folder: &Folder) -> Option<(PathBuf, String)> {
        let saved = folder.read_text().expect("the text");
        folder.recovery(|text| text == saved)
    }

    /// A folder with a saved text.
    fn saved(place: &tempfile::TempDir, text: &str) -> Folder {
        let folder = Folder::at(place.path());
        folder.save_text(text).expect("it is saved");
        folder
    }

    #[test]
    fn a_recovery_copy_is_found_until_the_document_is_saved() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = saved(&place, "Saved.\n");
        let found = || recovery(&folder).map(|(_, text)| text);
        assert_eq!(found(), None);
        folder.keep_recovery_text("Saved.\nAnd more.\n").expect("the copy is written");
        assert_eq!(found().as_deref(), Some("Saved.\nAnd more.\n"));
        // A copy that says the same as the file is no work to recover.
        folder.keep_recovery_text("Saved.\n").expect("the copy is written");
        assert_eq!(found(), None);
        folder.keep_recovery_text("Unsaved.\n").expect("the copy is written");
        folder.save_text("Saved again.\n").expect("it is saved");
        assert_eq!(found(), None);
    }

    #[test]
    fn a_copy_nobody_answered_for_is_set_aside_and_offered_until_it_is_saved() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = saved(&place, "Saved.\n");
        folder.keep_recovery_text("Of the first run.\n").expect("written");
        let (copy, _) = recovery(&folder).expect("it is offered");
        let aside = folder.set_recovery_aside(&copy).expect("set aside");
        assert_ne!(aside, copy);
        assert_eq!(folder.set_recovery_aside(&aside).expect("nothing to do"), aside);
        assert_eq!(recovery(&folder), Some((aside.clone(), "Of the first run.\n".to_string())));
        // The one of the second run is later: it is offered first, and the other waits.
        std::thread::sleep(std::time::Duration::from_millis(20));
        folder.keep_recovery_text("Of the second run.\n").expect("written");
        assert_eq!(recovery(&folder).map(|(_, text)| text).as_deref(), Some("Of the second run.\n"));
        folder.save_text("Of the first run.\n").expect("saved");
        assert_eq!(recovery(&folder), None);
        folder.save_text("Something later.\n").expect("saved");
        assert_eq!(recovery(&folder), None, "what was saved once is not offered as lost work");
        assert!(!aside.exists());
    }
}
