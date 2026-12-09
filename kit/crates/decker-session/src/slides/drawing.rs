//! The drawings of a document: made in its folder, and found there to be edited.
//!
//! A drawing is a presentation of one slide in a folder of the document whose name
//! ends in `.drawing` (see `decker_doc::Picture::is_drawing`). It is edited in a
//! session of its own, a [`crate::SlideSession`] opened on that folder, exactly as decker
//! Stage edits a presentation: the same commands, the same undo, the same saving.
//!
//! How it goes with the document:
//!
//! - **Making one.** [`create_drawing`] writes a new, empty drawing in `figures/` and
//!   gives its path; the window then puts a figure that names it in the document, as
//!   it does for a picture. Undoing that removes the figure; the drawing's folder stays,
//!   as a picture taken into the folder stays.
//! - **Undo.** While a drawing is edited, undo and redo are the drawing's own. They do
//!   not reach the document, and the document's do not reach the drawing.
//! - **Saving.** The drawing is saved in its own file when its editing is done (and at
//!   each Save while it is edited), whether the document is saved or not: a drawing
//!   is a file of the folder, as a picture is. The document's pages are then typeset
//!   again ([`crate::Request::Refresh`]) and show it.

use std::path::{Component, Path, PathBuf};

use decker_doc::{is_drawing, DRAWING_ENDING};
use decker_slides::{format, new_drawing, DRAWING_SIZE};

use crate::folder::{Folder, FolderError, PRESENTATION_FILE};

/// The folder of a document where new drawings go, as pictures do.
const DRAWINGS_FOLDER: &str = "figures";

/// Makes a new, empty drawing in the folder of a document (in `figures/`, named
/// `drawing-1.drawing`, or the first number free) and gives its path as a figure names
/// it.
///
/// ```
/// use decker_session::{create_drawing, Folder};
///
/// let home = tempfile::tempdir()?;
/// let folder = Folder::create(&home.path().join("paper"), "On pumps")?;
/// assert_eq!(create_drawing(&folder)?, "figures/drawing-1.drawing");
/// assert_eq!(create_drawing(&folder)?, "figures/drawing-2.drawing");
/// assert!(home.path().join("paper/figures/drawing-1.drawing/presentation.toml").exists());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`FolderError::Io`] when the drawing's folder or its file cannot be written.
pub fn create_drawing(folder: &Folder) -> Result<String, FolderError> {
    let drawings = folder.path().join(DRAWINGS_FOLDER);
    let mut number = 1;
    let name = loop {
        let name = format!("drawing-{number}{DRAWING_ENDING}");
        if !drawings.join(&name).exists() {
            break name;
        }
        number += 1;
    };
    let path = drawings.join(&name);
    let io = |source| FolderError::Io { path: path.display().to_string(), source };
    std::fs::create_dir_all(&path).map_err(io)?;
    let file = path.join(PRESENTATION_FILE);
    let text = format::write(&new_drawing(DRAWING_SIZE))
        .map_err(|source| FolderError::Slides { path: file.display().to_string(), source })?;
    Folder::of_presentation(&path).save_text(&text)?;
    Ok(format!("{DRAWINGS_FOLDER}/{name}"))
}

/// The folder of a drawing of a document, from the path its figure names; `None` when
/// the path is not a drawing's, would leave the document's folder, or names nothing.
pub fn drawing_folder(folder: &Folder, source: &str) -> Option<PathBuf> {
    let inside = Path::new(source);
    let plain = inside.components().all(|part| matches!(part, Component::Normal(_)));
    if !plain || !is_drawing(source) {
        return None;
    }
    let path = folder.path().join(inside);
    path.join(PRESENTATION_FILE).is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OpenPresentation;

    #[test]
    fn a_new_drawing_opens_as_a_presentation_of_one_slide_of_its_size() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = Folder::create(&home.path().join("paper"), "On pumps").expect("made");
        let source = create_drawing(&folder).expect("made");
        let path = drawing_folder(&folder, &source).expect("found");
        let (open, recovery) = OpenPresentation::open(&path, "Ana").expect("opened");
        assert!(recovery.is_none());
        assert_eq!(open.presentation().slides().len(), 1);
        assert_eq!(open.presentation().settings.size, DRAWING_SIZE);
    }

    #[test]
    fn only_a_drawing_inside_the_document_is_found() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = Folder::create(&home.path().join("paper"), "On pumps").expect("made");
        let source = create_drawing(&folder).expect("made");
        assert!(drawing_folder(&folder, &source).is_some());
        assert!(drawing_folder(&folder, "figures/none.drawing").is_none());
        assert!(drawing_folder(&folder, "../paper/figures/drawing-1.drawing").is_none());
        assert!(drawing_folder(&folder, "document.md").is_none());
    }
}
