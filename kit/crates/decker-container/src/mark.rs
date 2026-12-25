//! What tells a file or a folder that was renamed from a copy of it: the number its disk gives it.
//!
//! A rename changes the name of a file and nothing else; a copy is another file, and the disk
//! gives it another number (an inode on Linux and macOS, a file index on Windows). The date of
//! creation alone does not do: on macOS a copy has the date of its original, whether the Finder
//! or a program made it.
//!
//! The number alone does not do either: Linux disks give the number of a deleted file to the
//! next one made. That one has a later date of creation, so both must agree.
//!
//! The number of the disk is not looked at. Linux and macOS give disks their numbers as they
//! find them, and a file would no longer be itself after the restart that follows a power cut.
//!
//! Some places have no lasting numbers: some network shares, memory cards. There the marks of
//! one file differ from one day to the next. A mark that does not match only means "not known to
//! be the same": the work stays with the name the file had, and is offered there.

use std::fs::File;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// What a file or a folder keeps when it is renamed on its disk, and a copy of it does not have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark {
    /// The number the disk gives the file; `None` when the system does not say.
    number: Option<u64>,
    /// When the file was made, in nanoseconds since 1970; `None` when the system does not say.
    born: Option<u128>,
}

impl Mark {
    /// The mark of a file or a folder; an empty one, which is that of no file, when it cannot be
    /// read.
    pub(crate) fn of(path: &Path) -> Mark {
        let Ok(file) = open(path) else { return Mark::default() };
        let made = file.metadata().and_then(|data| data.created()).ok();
        let born = made.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|since| since.as_nanos());
        Mark { number: number_of(&file), born }
    }

    /// Whether two marks are known to be those of one file. What the system did not say is
    /// never taken for the same.
    pub(crate) fn is_same_file(self, other: Mark) -> bool {
        self.number.is_some() && self.number == other.number && self.born.is_some() && self.born == other.born
    }
}

/// Opens a file or a folder, to ask the system about it.
#[cfg(not(windows))]
fn open(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

/// Opens a file or a folder, to ask the system about it. Windows opens a folder only for who says
/// that it may be one.
#[cfg(windows)]
fn open(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_FLAG_BACKUP_SEMANTICS`, by the name Windows gives it.
    const MAY_BE_A_FOLDER: u32 = 0x0200_0000;
    File::options().read(true).custom_flags(MAY_BE_A_FOLDER).open(path)
}

/// The number the disk gives a file: its inode.
#[cfg(unix)]
fn number_of(file: &File) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(file.metadata().ok()?.ino())
}

/// The number the disk gives a file: its index. The standard library does not give it yet.
#[cfg(windows)]
fn number_of(file: &File) -> Option<u64> {
    Some(winapi_util::file::information(file).ok()?.file_index())
}

/// No number on other systems.
#[cfg(not(any(unix, windows)))]
fn number_of(_file: &File) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_file_keeps_its_mark_and_a_copy_has_its_own() {
        let home = tempfile::tempdir().unwrap();
        let [file, renamed, copy] = ["paper.dkw", "renamed.dkw", "copy.dkw"].map(|name| home.path().join(name));
        std::fs::write(&file, "words").unwrap();
        let mark = Mark::of(&file);
        std::fs::copy(&file, &copy).unwrap();
        assert!(!mark.is_same_file(Mark::of(&copy)));
        std::fs::rename(&file, &renamed).unwrap();
        assert!(mark.is_same_file(Mark::of(&renamed)), "{mark:?} {:?}", Mark::of(&renamed));
        std::fs::write(&renamed, "other words").unwrap();
        assert!(mark.is_same_file(Mark::of(&renamed)), "a change in its place is no other file");
    }

    #[test]
    fn a_renamed_folder_keeps_its_mark_whatever_is_written_in_it_and_a_copy_has_its_own() {
        let home = tempfile::tempdir().unwrap();
        let [folder, renamed, copy] = ["paper", "renamed", "copy"].map(|name| home.path().join(name));
        for made in [&folder, &copy] {
            std::fs::create_dir(made).unwrap();
            std::fs::write(made.join("document.md"), "words").unwrap();
        }
        let mark = Mark::of(&folder);
        assert!(mark.is_same_file(Mark::of(&folder)), "{mark:?}");
        assert!(!mark.is_same_file(Mark::of(&copy)));
        std::fs::rename(&folder, &renamed).unwrap();
        // As decker saves: the file is another one, the folder is not.
        std::fs::write(renamed.join("new"), "other words").unwrap();
        std::fs::rename(renamed.join("new"), renamed.join("document.md")).unwrap();
        assert!(mark.is_same_file(Mark::of(&renamed)), "{mark:?} {:?}", Mark::of(&renamed));
    }

    #[test]
    fn a_file_with_the_date_of_another_or_with_its_number_is_not_that_file() {
        let mark = Mark { number: Some(7), born: Some(1_000) };
        assert!(mark.is_same_file(mark));
        // A copy made on macOS; a file made on Linux after the other was deleted.
        assert!(!mark.is_same_file(Mark { number: Some(8), ..mark }));
        assert!(!mark.is_same_file(Mark { born: Some(2_000), ..mark }));
    }

    #[test]
    fn what_the_system_does_not_say_is_not_the_same() {
        assert!(!Mark::default().is_same_file(Mark::default()));
        assert!(!Mark::of(Path::new("not there")).is_same_file(Mark::of(Path::new("not there"))));
        let dated = Mark { number: None, born: Some(1_000) };
        assert!(!dated.is_same_file(dated));
        // The note of an earlier decker has no mark, and is still read.
        let note = r#"{"source": "a.dkw", "tree": "a", "opened": null, "born": 12, "quick": 1, "content": 2}"#;
        assert!(!serde_json::from_str::<crate::working::Note>(note).unwrap().mark.is_same_file(dated));
    }
}
