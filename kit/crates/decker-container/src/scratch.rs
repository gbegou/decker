//! A folder of the area for the time of a task: to read a version beside the work, say.

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::area::Area;
use crate::error::ContainerError;
use crate::working::lock;

/// An empty folder of the [`Area`], removed with all it holds when this is dropped. The area is
/// the person's own, where the system's temporary folder can be read by others.
///
/// ```
/// use decker_container::{Area, Scratch};
///
/// let home = tempfile::tempdir()?;
/// let area = Area::at(home.path());
/// let scratch = Scratch::new(&area)?;
/// std::fs::write(scratch.folder().join("note.txt"), "words")?;
/// assert_eq!(area.sweep(), 0, "it is in use");
/// let folder = scratch.folder().to_path_buf();
/// drop(scratch);
/// assert!(!folder.exists());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct Scratch {
    /// Its place in the area, with the lock.
    root: PathBuf,
    /// The empty folder in it.
    tree: PathBuf,
    /// Says that it is in use, so that [`Area::sweep`] leaves it. Taken out before the folder is
    /// removed: Windows removes no folder with an open file in it.
    lock: Option<File>,
}

impl Scratch {
    /// Makes one.
    ///
    /// # Errors
    ///
    /// [`ContainerError::Io`] when the area cannot be written.
    pub fn new(area: &Area) -> Result<Scratch, ContainerError> {
        let root = area.scratch("scratch");
        let tree = root.join("files");
        std::fs::create_dir_all(&root).map_err(|error| ContainerError::io(&root, error))?;
        let lock = Some(lock(&root, &tree)?);
        // Made from here on, it is removed whatever fails.
        let scratch = Scratch { root, tree, lock };
        std::fs::create_dir(&scratch.tree).map_err(|error| ContainerError::io(&scratch.tree, error))?;
        Ok(scratch)
    }

    /// The folder.
    pub fn folder(&self) -> &Path {
        &self.tree
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(self.lock.take());
        // Left behind, it is swept when a file is opened.
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
