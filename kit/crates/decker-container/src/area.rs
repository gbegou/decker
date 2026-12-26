//! The place where the working folders of open files are kept, and the care of the old ones.
//!
//! A person's working folders live in one folder of their own (`open/` in the data folder of
//! decker; `DECKER_SETTINGS_FOLDER/open` when that variable is set, which is how the tests keep
//! away from the person's real ones). Each file that is open has a folder there named after
//! a number made of the full path of the file, so that the same file is always found in the
//! same place, and two files of the same name in different places do not meet:
//!
//! ```text
//! open/
//!   3fa9c1d2e47b8a10/        the file /home/ana/Thèse.dkw
//!     lock                   held while the file is open (see `working.rs`)
//!     work.json              what the folder held when the file was last read or written
//!     Thèse/                 the working folder: what the session opens
//! ```

use std::path::{Path, PathBuf};

use crate::stamp::bytes_stamp;
use crate::working::{read_note, unsaved};

/// The name of the folder of the working folders, in the data folder of decker.
const FOLDER: &str = "open";

/// The name of the lock file in the folder of a file that is open.
pub(crate) const LOCK_FILE: &str = "lock";

/// The place where working folders are kept.
#[derive(Debug, Clone)]
pub struct Area {
    /// The folder.
    root: PathBuf,
}

impl Area {
    /// The place of this person on this computer: `open/` in the data folder of decker
    /// (`~/.local/share/decker` on Linux, `~/Library/Application Support/decker` on macOS,
    /// `%LOCALAPPDATA%\decker` on Windows: a folder that is not copied from one computer to
    /// another, since working folders belong to the computer they were made on). The
    /// variable `DECKER_SETTINGS_FOLDER`, when set and not empty, names the folder `open/` is
    /// in instead.
    pub fn standard() -> Area {
        if let Some(folder) = std::env::var_os("DECKER_SETTINGS_FOLDER").filter(|folder| !folder.is_empty()) {
            return Area::at(&PathBuf::from(folder).join(FOLDER));
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let base = if cfg!(target_os = "windows") {
            std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")).map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            home.map(|home| home.join("Library").join("Application Support"))
        } else {
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|home| home.join(".local/share")))
        };
        // Without a home folder the system's temporary folder is the best there is.
        Area::at(&base.unwrap_or_else(std::env::temp_dir).join("decker").join(FOLDER))
    }

    /// An area in a given folder: what the tests use.
    pub fn at(root: &Path) -> Area {
        Area { root: root.to_path_buf() }
    }

    /// The folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of the file `source`, which must be a full path: the same file always
    /// has the same one.
    pub(crate) fn folder_of(&self, source: &Path) -> PathBuf {
        self.root.join(name_for(source))
    }

    /// A new folder for something that is not tied to a file: a private copy to look at, or
    /// what a new file is made in before it is packed. The number is that of the program
    /// and of the call, so that two never meet.
    pub(crate) fn scratch(&self, word: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        /// How many scratch folders this program made.
        static MADE: AtomicU64 = AtomicU64::new(0);
        self.root.join(format!("{word}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)))
    }

    /// Removes the working folders nobody needs: those of files that were closed cleanly
    /// but whose folder a crash left behind, private copies, half-made ones. **A folder
    /// that holds work not saved in its file is never touched**, nor one that is open
    /// (its lock is held). Called when a file is opened; it costs a look at each folder.
    ///
    /// Returns how many folders it removed.
    pub fn sweep(&self) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.root) else { return 0 };
        let removed = entries.flatten().filter(|entry| entry.path().is_dir() && forget_if_idle(&entry.path())).count();
        log::debug!("{removed} idle working folders removed from {}", self.root.display());
        removed
    }
}

/// The name of the folder of a file, given by its full path: a number made of it, the same each
/// time. `open/` and `kept/` (`kept.rs`) both name their folders so.
pub(crate) fn name_for(source: &Path) -> String {
    let mut key = source.to_string_lossy().into_owned();
    // Windows does not tell `C:\Docs\A.dkw` from `c:\docs\a.dkw`.
    if cfg!(target_os = "windows") {
        key = key.to_lowercase();
    }
    format!("{:016x}", bytes_stamp(key.as_bytes()))
}

/// Whether a folder of the area is of no file: a private copy, or what a command makes something in.
pub(crate) fn is_view_or_scratch(root: &Path) -> bool {
    let name = root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    name.starts_with("view-") || name.starts_with("scratch-")
}

/// Removes the folder of a file when nobody uses it and it holds nothing unsaved. Says
/// whether it did.
fn forget_if_idle(root: &Path) -> bool {
    let Ok(lock) = std::fs::File::options().write(true).open(root.join(LOCK_FILE)) else {
        // No lock file: a folder that was never finished being made.
        return !root.join(crate::working::NOTE_FILE).exists() && std::fs::remove_dir_all(root).is_ok();
    };
    if lock.try_lock().is_err() {
        return false;
    }
    let idle = if is_view_or_scratch(root) {
        true
    } else {
        match read_note(root) {
            Some(note) => {
                let tree = root.join(&note.tree);
                !tree.is_dir() || !unsaved(&tree, &note).unwrap_or(true)
            }
            // No note: it was never finished being unpacked, so no work was ever in it.
            None => true,
        }
    };
    // Given back, and not only closed: see `Lock` in `working.rs`.
    let _ = lock.unlock();
    // A folder cannot be removed on Windows while a file in it is open.
    drop(lock);
    idle && std::fs::remove_dir_all(root).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_file_always_has_the_same_folder_and_others_do_not_meet() {
        let area = Area::at(Path::new("/somewhere/open"));
        let one = area.folder_of(Path::new("/home/ana/Thèse.dkw"));
        assert_eq!(one, area.folder_of(Path::new("/home/ana/Thèse.dkw")));
        assert_ne!(one, area.folder_of(Path::new("/home/ben/Thèse.dkw")));
        assert_ne!(area.scratch("view"), area.scratch("view"));
    }
}
