//! A new document made from another one, the template: its text, its look and the files beside it.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::Document;
use decker_layout::{Layout, Starting};
use decker_text::{InlineKind, Text};

use crate::folder::{Folder, FolderError};

/// The word in the title of a template that the new title takes the place of: `TITLE, variant B`.
const TITLE: &str = "TITLE";

/// The folder of the chapters, which the first save writes itself.
const CHAPTERS: &str = "chapters";

/// Makes a new document in the folder `path` from the one in the folder `model`.
///
/// The title takes the place of the word TITLE in that of the template, or of all of it. When the template is in the
/// person's language, or says none, the document has their own form of it (`en-GB`); when it is on A4 or on letter paper, it has the
/// paper of their country.
///
/// ```
/// use decker_session::{create_from, Folder};
///
/// let home = tempfile::tempdir()?;
/// let (model, path) = (home.path().join("model"), home.path().join("run"));
/// Folder::create(&model, "TITLE, lab report")?;
/// std::fs::write(model.join("values.toml"), "")?;
/// create_from(&model, &path, "Run 2", &decker_layout::starting_for("en-GB"))?;
/// let made = Folder::at(&path).read(&Default::default())?;
/// assert_eq!((made.meta.title.to_plain().as_str(), made.meta.language.as_str()), ("Run 2, lab report", "en-GB"));
/// assert!(path.join("values.toml").is_file());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`FolderError::Taken`] when there is a document already, or [`FolderError`] when the template cannot be read or the
/// document written.
pub fn create_from(model: &Path, path: &Path, title: &str, starting: &Starting) -> Result<(), FolderError> {
    let model = Folder::at(model);
    let mut document = model.read(&BTreeSet::new())?;
    // It says when there is a document already, and gives the paper of the country.
    let folder = Folder::create_with(path, title, starting)?;
    let plain = folder.read(&BTreeSet::new())?;
    document.meta.title = titled(&document, title);
    if document.meta.language.is_empty() || short(&document.meta.language) == short(&starting.language) {
        document.meta.language.clone_from(&starting.language);
    }
    let usual = ["en-GB", "en-US"].map(|locale| decker_layout::newest_base(decker_layout::starting_for(locale).base));
    let page = &mut document.layout.page;
    let is_like = |base: &Layout| (base.page.width, base.page.height) == (page.width, page.height);
    if usual.into_iter().flatten().any(is_like) {
        (page.width, page.height) = (plain.layout.page.width, plain.layout.page.height);
    }
    let main = model.file().file_name().unwrap_or_default().to_os_string();
    copy_beside(model.path(), folder.path(), &[main.as_os_str(), CHAPTERS.as_ref()])
        .map_err(|source| FolderError::Io { path: folder.path().display().to_string(), source })?;
    folder.save(&document)
}

/// The language without its country.
fn short(language: &str) -> &str {
    language.split('-').next().unwrap_or(language)
}

/// The title of the new document.
fn titled(template: &Document, title: &str) -> Text {
    let mut inlines = template.meta.title.clone().into_inlines();
    for inline in &mut inlines {
        if let InlineKind::Run(run) = &mut inline.kind {
            if run.text.contains(TITLE) {
                run.text = run.text.replacen(TITLE, title, 1);
                return Text::from_inlines(inlines);
            }
        }
    }
    Text::plain(title)
}

/// Copies what is in a folder but for `without`, and for hidden files. A file from an installed decker may be read-only: it
/// is read and written, so that the copy is not.
fn copy_beside(from: &Path, to: &Path, without: &[&std::ffi::OsStr]) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)?.flatten() {
        let name = entry.file_name();
        if without.contains(&name.as_os_str()) || name.to_string_lossy().starts_with('.') {
            continue;
        }
        let target = to.join(&name);
        if entry.path().is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_beside(&entry.path(), &target, &[])?;
        } else {
            std::fs::write(&target, std::fs::read(entry.path())?)?;
        }
    }
    Ok(())
}
