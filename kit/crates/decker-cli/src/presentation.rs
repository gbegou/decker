//! Presentations at the command line: `decker typeset` and `decker check` on a folder
//! that holds a `presentation.toml` rather than a `document.md`.
//!
//! There is no session for presentations yet: the folder is read here, with the
//! document's own reader of companions ([`Companions`]: the notations and the
//! bibliography, mended where Typst would refuse it), and typeset by
//! [`decker_typeset::slides`].

use std::path::{Path, PathBuf};

use decker_doc::Diagnostic;
use decker_session::{Companions, Folder};
use decker_slides::{format, Presentation};
use decker_typeset::slides::{self, Options, Pages, Typeset};
use decker_typeset::Engine;

/// The folder of a presentation, from what a person points at: the folder that holds a
/// `presentation.toml`, or that file itself. `None` when it is not a presentation's
/// (a document's, most likely).
pub fn folder_of(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        return path.join(format::FILE_NAME).is_file().then(|| path.to_path_buf());
    }
    let named = path.file_name().is_some_and(|name| name == format::FILE_NAME);
    // A file named without a folder is in the current one.
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    named.then(|| parent.to_path_buf())
}

/// A presentation read from its folder, with its companions.
pub struct Opened {
    /// Its folder.
    pub folder: Folder,
    /// The presentation.
    pub presentation: Presentation,
    /// Its notations and bibliography.
    pub companions: Companions,
}

/// Reads the presentation of a folder.
///
/// # Errors
///
/// A message for the terminal when the file cannot be read or is not a presentation.
pub fn open(folder: &Path) -> Result<Opened, String> {
    let folder = Folder::at(folder);
    let file = folder.path().join(format::FILE_NAME);
    let text = std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    // The notations come first: their acronyms are needed to read the texts.
    let mut companions = Companions::of(&folder);
    let presentation =
        format::read(&text, &companions.acronyms()).map_err(|error| format!("{}: {error}", file.display()))?;
    companions.read_bibliography(&folder, &presentation.meta.bibliography);
    Ok(Opened { folder, presentation, companions })
}

impl Opened {
    /// What the typesetter is told: the companions, and one page a slide or a click.
    pub fn options(&self, pages: Pages) -> Options {
        let texts = self.companions.options(&self.presentation.meta.language);
        Options { texts, pages, ..Options::default() }
    }

    /// Typesets the presentation.
    ///
    /// # Errors
    ///
    /// What Typst said, when it refused something that could not be set aside.
    pub fn typeset(&self, pages: Pages) -> Result<Typeset, String> {
        let files = self.companions.files(&self.folder);
        slides::typeset(&Engine::new(), &self.presentation, &files, &self.options(pages)).map_err(|errors| {
            let said: Vec<String> = errors.0.iter().map(|error| error.message.clone()).collect();
            format!("Typst could not typeset the presentation: {}", said.join("; "))
        })
    }

    /// What there is to say: what the companions said, then what the typesetting did.
    pub fn diagnostics(&self, typeset: &Typeset) -> Vec<Diagnostic> {
        let mut found: Vec<Diagnostic> = self.companions.diagnostics().cloned().collect();
        found.extend(typeset.diagnostics(&self.presentation));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample presentation of the typesetter's tests.
    fn sample() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk")
    }

    #[test]
    fn a_presentation_is_told_from_a_document_by_its_file() {
        assert_eq!(folder_of(&sample()), Some(sample()));
        assert_eq!(folder_of(&sample().join("presentation.toml")), Some(sample()));
        assert_eq!(folder_of(Path::new("presentation.toml")), Some(PathBuf::from(".")));
        let documents = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/science");
        assert_eq!(folder_of(&documents), None);
        assert_eq!(folder_of(&documents.join("document.md")), None);
    }

    #[test]
    fn the_sample_is_read_with_its_companions_and_typeset() {
        let opened = open(&sample()).unwrap();
        assert!(opened.companions.notations.is_some());
        let typeset = opened.typeset(Pages::Clicks).unwrap();
        assert_eq!(typeset.compiled.page_count(), 5);
        assert!(opened.diagnostics(&typeset).is_empty(), "{:?}", opened.diagnostics(&typeset));
    }
}
