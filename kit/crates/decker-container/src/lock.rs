//! A lock that a crash cannot leave behind: the system's own, on an empty file.
//!
//! The system takes it back when the program that has it ends, however it ends: there is no old lock to
//! look after, and the file says nothing by itself. It holds for the programs of one computer. It keeps
//! a `.dkw` or `.dks` file (`working.rs`) and a folder (`one_window.rs`) in one window.

use std::fs::File;
use std::path::Path;

use crate::area::LOCK_FILE;
use crate::error::ContainerError;

/// The lock of a working folder, held until this value is dropped.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Lock {
    /// Dates the lock file of today, for who removes those nobody used for long.
    pub(crate) fn touch(&self) {
        // Without the date, the file goes sooner, and is made again.
        let _ = self.0.set_modified(std::time::SystemTime::now());
    }
}

impl Drop for Lock {
    /// The lock is given back, not left to the closing of the file: a program that decker is starting at
    /// this very moment (a macro) has the file open too for an instant, and the lock with it.
    fn drop(&mut self) {
        // A disk without locks refuses, and has nothing to give back.
        let _ = self.0.unlock();
    }
}

/// Locks the file of a folder of the area.
pub(crate) fn lock(root: &Path, source: &Path) -> Result<Lock, ContainerError> {
    lock_file(&root.join(LOCK_FILE), source)
}

/// Locks a file, which is made when it is not there. `source` is what is open meanwhile.
pub(crate) fn lock_file(path: &Path, source: &Path) -> Result<Lock, ContainerError> {
    let file = File::options().create(true).write(true).truncate(false).open(path);
    let file = file.map_err(|error| ContainerError::io(path, error))?;
    match file.try_lock() {
        Ok(()) => Ok(Lock(file)),
        Err(std::fs::TryLockError::WouldBlock) => {
            log::warn!("refused: another program holds the lock {}", path.display());
            Err(ContainerError::Busy { path: source.display().to_string() })
        }
        // A file system that cannot lock (some network shares): the work goes on without.
        Err(std::fs::TryLockError::Error(error)) if error.kind() == std::io::ErrorKind::Unsupported => {
            log::warn!("the disk cannot lock {}: the file is opened without a lock", path.display());
            Ok(Lock(file))
        }
        Err(std::fs::TryLockError::Error(error)) => Err(ContainerError::io(path, error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_closed_can_be_opened_at_once_also_while_a_program_is_started() {
        let home = tempfile::tempdir().expect("a folder");
        let source = home.path().join("paper.dkw");
        let held = lock(home.path(), &source).expect("locked");
        assert!(lock(home.path(), &source).is_err());
        // What a program that is being started has until it runs: the same open file.
        let started = held.0.try_clone().expect("the same file");
        drop(held);
        assert!(lock(home.path(), &source).is_ok());
        drop(started);
    }
}
