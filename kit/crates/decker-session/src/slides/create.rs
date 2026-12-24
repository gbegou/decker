//! A new presentation: a folder with a `presentation.toml` that holds a theme, its
//! usual layouts (`starter.rs`) and a title slide.

use std::path::Path;

use decker_slides::edit::{Command, Editor, Selection, Stamp};
use decker_slides::{format, Container, ElementKind, Presentation};
use decker_text::Text;

use super::starter::{dress, TITLE_LAYOUT};
use crate::folder::{Folder, FolderError, DOCUMENT_FILE, PRESENTATION_FILE};

/// Makes a new presentation in a folder, which is made if it is not there: a theme of
/// the name given, the usual layouts of that theme ("Title slide", "Title and content",
/// "Section"…), and a first slide with the title typed in its title.
///
/// ```
/// use decker_session::{create_presentation, OpenPresentation};
///
/// let home = tempfile::tempdir()?;
/// create_presentation(&home.path().join("talk"), "Why the sea rises", "Ocean")?;
/// let (open, _) = OpenPresentation::open(&home.path().join("talk"), "Ana")?;
/// assert_eq!(open.presentation().slides()[0].title(), "Why the sea rises");
/// assert_eq!(open.presentation().themes()[0].name, "Ocean");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`FolderError::Taken`] when the folder already holds a presentation or a document:
/// a new one never replaces one. [`FolderError::Io`] when the folder or the file cannot
/// be written.
pub fn create_presentation(path: &Path, title: &str, theme: &str) -> Result<Folder, FolderError> {
    create_presentation_with(path, title, theme, &decker_layout::starting_for(""))
}

/// [`create_presentation`] in the language of `starting` (what [`decker_layout::starting_for`]
/// says of the person's locale), as a new document is.
///
/// # Errors
///
/// Those of [`create_presentation`].
pub fn create_presentation_with(
    path: &Path,
    title: &str,
    theme: &str,
    starting: &decker_layout::Starting,
) -> Result<Folder, FolderError> {
    let folder = new_folder(path)?;
    let mut presentation = first(title, theme);
    presentation.meta.language.clone_from(&starting.language);
    let text = format::write(&presentation)
        .map_err(|source| FolderError::Slides { path: folder.file().display().to_string(), source })?;
    folder.save_text(&text)?;
    Ok(folder)
}

/// The folder of a new presentation, made if it is not there; an error when it already
/// holds a presentation or a document.
pub(super) fn new_folder(path: &Path) -> Result<Folder, FolderError> {
    for taken in [PRESENTATION_FILE, DOCUMENT_FILE] {
        if path.join(taken).exists() {
            return Err(FolderError::Taken { path: path.join(taken).display().to_string() });
        }
    }
    std::fs::create_dir_all(path).map_err(|source| FolderError::Io { path: path.display().to_string(), source })?;
    Ok(Folder::of_presentation(path))
}

/// The presentation a new one starts as.
fn first(title: &str, theme: &str) -> Presentation {
    let mut presentation = Presentation::new();
    presentation.meta.title = Text::plain(title);
    dress(&mut presentation, theme);
    add_title_slide(&mut presentation, title);
    presentation
}

/// Adds the first slide, with the title typed in its title: of the layout "Title slide", or
/// of the first layout when none is called so.
pub(super) fn add_title_slide(presentation: &mut Presentation, title: &str) {
    let first = presentation.layout(TITLE_LAYOUT).or_else(|| presentation.layouts().first());
    let layout = first.map(|layout| layout.name.clone());
    // The slide is added and its title typed as a person would, with the editor: its text
    // box then fills the title placeholder exactly as on any new slide.
    let mut editor = Editor::new(presentation, Stamp::default());
    let added = editor.run(Command::AddSlide { layout }, &Selection::Nothing);
    let Ok(added) = added else { return };
    let Some(Container::Slide(slide)) = added.selection.container(presentation) else { return };
    let title_box = presentation.slide(slide).and_then(|slide| {
        slide.elements.iter().find(
            |element| matches!(&element.kind, ElementKind::Text(text) if text.placeholder.as_deref() == Some("title")),
        )
    });
    if let Some(title_box) = title_box.map(|element| element.id) {
        let caret = Selection::caret(decker_slides::edit::Position::paragraph(title_box, 0, 0));
        // A title that cannot be typed leaves the slide empty, which is still a start.
        let _ = Editor::new(presentation, Stamp::default()).run(Command::Insert(Text::plain(title)), &caret);
    }
}
