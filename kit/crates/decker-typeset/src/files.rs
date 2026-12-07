//! The files a document reads while it is typeset: its pictures, its bibliography.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use typst::foundations::Bytes;

/// Where the files a document names are found.
///
/// A document names its files by their path from its own folder (`figures/tank.png`);
/// nothing outside that folder can be read.
#[derive(Debug, Default)]
pub struct Files {
    /// Files given with their content, by path.
    given: HashMap<String, Bytes>,
    /// The folder the other files are read from, if any.
    folder: Option<PathBuf>,
    /// The files already read from the folder, with when they were last changed: a
    /// picture is read once, not at every keystroke.
    ///
    /// A `Mutex` lets this be filled through a shared `&Files`: it lends its content to
    /// one user at a time.
    read: Mutex<HashMap<PathBuf, (SystemTime, Bytes)>>,
}

impl Files {
    /// No file at all.
    pub fn none() -> Files {
        Files::default()
    }

    /// The files of a folder: that of the document.
    pub fn folder(folder: &Path) -> Files {
        Files { folder: Some(folder.to_path_buf()), ..Files::default() }
    }

    /// Adds a file with its content. It is found before the files of the folder.
    #[must_use]
    pub fn with(mut self, path: &str, content: Vec<u8>) -> Files {
        self.given.insert(path.to_string(), Bytes::new(content));
        self
    }

    /// The content of a file, or `None` when there is no such file.
    pub(crate) fn read(&self, path: &Path) -> Option<Bytes> {
        // Paths are compared with `/` whatever the system.
        let name = path.to_string_lossy().replace('\\', "/");
        if let Some(bytes) = self.given.get(name.trim_start_matches('/')) {
            return Some(bytes.clone());
        }
        let folder = self.folder.as_ref()?;
        // Only plain names go down from the folder: `..` or a root would leave it.
        if !path.components().all(|part| matches!(part, Component::Normal(_))) {
            return None;
        }
        let file = folder.join(path);
        let changed = std::fs::metadata(&file).and_then(|metadata| metadata.modified()).ok()?;
        // A poisoned lock (another thread panicked while holding it) still holds a usable
        // table.
        let mut read = self.read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((when, bytes)) = read.get(&file) {
            if *when == changed {
                return Some(bytes.clone());
            }
        }
        let bytes = Bytes::new(std::fs::read(&file).ok()?);
        read.insert(file, (changed, bytes.clone()));
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_files_are_found_by_their_path() {
        let files = Files::none().with("figures/tank.png", vec![1, 2, 3]);
        assert_eq!(files.read(Path::new("figures/tank.png")).map(|bytes| bytes.len()), Some(3));
        assert!(files.read(Path::new("figures/other.png")).is_none());
    }

    #[test]
    fn a_folder_is_read_and_never_left() {
        let folder = std::env::temp_dir().join(format!("decker-typeset-files-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        std::fs::write(folder.join("inside/data.csv"), "1,2").unwrap();
        let files = Files::folder(&folder.join("inside"));
        assert_eq!(files.read(Path::new("data.csv")).map(|bytes| bytes.len()), Some(3));
        // Read again, from what was kept.
        assert_eq!(files.read(Path::new("data.csv")).map(|bytes| bytes.len()), Some(3));
        assert!(files.read(Path::new("../inside/data.csv")).is_none());
        assert!(files.read(&folder.join("inside/data.csv")).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
