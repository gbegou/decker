//! Where a document lives: a folder, or a file.

use std::path::{Path, PathBuf};

use crate::kind::Kind;

/// Where a document or a presentation lives, as the person named it. This is the thin layer
/// that sits around the session: the session works on a folder, always; for a file, the
/// folder is its working folder (see [`crate::Working`]), and everything that takes a path
/// from a person (the host, the command line, the Python package) asks `Home` first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Home {
    /// A folder (or a file inside one, such as `document.md`): the session opens it as it is.
    Folder(PathBuf),
    /// A `.dkw` or `.dks` file: a zip of the folder.
    File {
        /// The file.
        path: PathBuf,
        /// What its ending says it holds. The file's own first entry has the last word.
        kind: Kind,
    },
}

impl Home {
    /// What a path names. A path that ends in `.dkw` or `.dks` is a file, there or not
    /// yet; a path that is a folder, or has any other ending, is a folder (for a file
    /// that is there, which holds a decker archive anyway, see below).
    ///
    /// A file with another ending is a file all the same when it holds a decker archive:
    /// a person may have renamed it, or a mail program changed its name.
    ///
    /// ```
    /// use decker_container::{Home, Kind};
    /// use std::path::Path;
    ///
    /// assert!(matches!(Home::of(Path::new("Thèse.dkw")), Home::File { kind: Kind::Document, .. }));
    /// assert!(matches!(Home::of(Path::new("talk.dks")), Home::File { kind: Kind::Presentation, .. }));
    /// assert!(matches!(Home::of(Path::new("paper")), Home::Folder(_)));
    /// assert!(matches!(Home::of(Path::new("paper/document.md")), Home::Folder(_)));
    /// ```
    pub fn of(path: &Path) -> Home {
        if let Some(kind) = Kind::of_path(path) {
            return Home::File { path: path.to_path_buf(), kind };
        }
        if path.is_file() {
            if let Ok(kind) = crate::zipped::peek(path) {
                return Home::File { path: path.to_path_buf(), kind };
            }
        }
        Home::Folder(path.to_path_buf())
    }

    /// The path the person named.
    pub fn path(&self) -> &Path {
        match self {
            Home::Folder(path) | Home::File { path, .. } => path,
        }
    }

    /// Whether it is a file.
    pub fn is_file(&self) -> bool {
        matches!(self, Home::File { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_decker_file_is_still_a_file() {
        let place = tempfile::tempdir().expect("a place");
        let packed = place.path().join("report.dkw");
        let folder = place.path().join("report");
        std::fs::create_dir(&folder).expect("a folder");
        std::fs::write(folder.join("document.md"), "Words.\n").expect("text");
        crate::pack(&folder, &packed, Kind::Document).expect("packed");
        let renamed = place.path().join("report.zip.bak");
        std::fs::rename(&packed, &renamed).expect("renamed");
        assert!(matches!(Home::of(&renamed), Home::File { kind: Kind::Document, .. }));
        assert!(matches!(Home::of(&folder), Home::Folder(_)));
        assert!(!Home::of(&folder.join("document.md")).is_file());
    }
}
