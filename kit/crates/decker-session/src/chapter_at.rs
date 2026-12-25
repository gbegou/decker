//! The document of a chapter, from the file of the chapter: what opening `chapters/tank.md` needs.
//!
//! The header of the file says where the text of its document is. A chapter somebody wrote by hand
//! may have no header: the folders above are then looked at for a document that names it.

use std::path::{Component, Path, PathBuf};

use decker_doc::format::{join, main_of_chapter, ChapterFault};
use decker_doc::same_file_key;

use crate::folder::{is_presentation, DOCUMENT_FILE};

/// How many folders above that of a chapter are looked at for its document.
const ABOVE: usize = 4;

/// A chapter kept in a file of its own, and where its document is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterAt {
    /// The file of the text of the whole document.
    pub main: PathBuf,
    /// The file of the chapter, from the folder of the document: `chapters/tank.md`.
    pub file: String,
}

impl ChapterAt {
    /// The chapter a path is that of; `None` when it is no such file, but a document or anything
    /// else. Whether the document still names it is not looked at when its header says whose it is:
    /// opening it says so.
    ///
    /// ```
    /// use decker_session::ChapterAt;
    ///
    /// let home = tempfile::tempdir()?;
    /// let chapter = home.path().join("chapters/tank.md");
    /// std::fs::create_dir(home.path().join("chapters"))?;
    /// std::fs::write(&chapter, "+++\nmain = \"../document.md\"\n+++\n\n# The tank\n")?;
    /// let found = ChapterAt::of(&chapter).expect("a chapter");
    /// assert_eq!((found.main, found.file.as_str()), (home.path().join("document.md"), "chapters/tank.md"));
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub fn of(path: &Path) -> Option<ChapterAt> {
        let is_text = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("md"));
        if !is_text || !path.is_file() || is_presentation(path) {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let folder = path.parent()?;
        if let Some(main) = main_of_chapter(&text) {
            let main = without_steps_back(&folder.join(main));
            let file = below(main.parent()?, path)?;
            return Some(ChapterAt { main, file });
        }
        // `document.md` is the text of a document, not one of its chapters.
        if path.file_name().is_some_and(|name| name == DOCUMENT_FILE) {
            return None;
        }
        folder.ancestors().take(ABOVE).find_map(|above| {
            let (main, file) = (above.join(DOCUMENT_FILE), below(above, path)?);
            names(&main, &file).then_some(ChapterAt { main, file })
        })
    }

    /// The path of the file of the chapter.
    pub fn path(&self) -> PathBuf {
        let folder = self.main.parent().unwrap_or(Path::new("."));
        // Name by name, for the separators of the system.
        self.file.split('/').fold(folder.to_path_buf(), |path, name| path.join(name))
    }
}

/// Whether the text of a document names this file as that of a chapter.
fn names(main: &Path, file: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(main) else { return false };
    let mut found = false;
    join(&text, |name| {
        found |= same_file_key(name) == same_file_key(file);
        Err(ChapterFault::NotFound)
    });
    found
}

/// The name of a file from a folder it is in, with `/` on every system.
fn below(folder: &Path, path: &Path) -> Option<String> {
    let inside = path.strip_prefix(folder).ok()?;
    let names: Vec<_> = inside.iter().map(|name| name.to_string_lossy()).collect();
    Some(names.join("/"))
}

/// A path without its `..`: `thesis/chapters/../document.md` is `thesis/document.md`. The names
/// are taken as they are written, so that the document has the path the person knows.
fn without_steps_back(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}
