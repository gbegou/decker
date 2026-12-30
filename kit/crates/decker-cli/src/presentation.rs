//! Presentations at the command line: `decker typeset`, `decker check` and `decker export` on a folder
//! that holds a `presentation.toml` rather than a `document.md`.
//!
//! The presentation is opened as decker Stage opens it, by its session
//! ([`OpenPresentation`]), so that the command line and the app read the folder, mend
//! the bibliography, set aside what Typst refuses and report it the same way.

use std::path::Path;

use decker_session::{CopyOf, OpenPresentation, SlidesPages};
use decker_typeset::slides;

/// Opens the presentation at a path (its folder or its file). The recovery copy, if
/// any, is not used: the command works on what is saved.
///
/// # Errors
///
/// A message for the terminal when the file cannot be read or is not a presentation.
pub fn open(path: &Path) -> Result<OpenPresentation, String> {
    OpenPresentation::open(path, "").map(|(open, _)| open).map_err(|error| error.to_string())
}

/// The Typst source of a PDF of a presentation, for `--typst`.
///
/// # Errors
///
/// A sentence: there is no such edition, or no slide in it.
pub fn source(open: &OpenPresentation, pages: SlidesPages, copied: CopyOf<'_>) -> Result<String, String> {
    let printed = open.for_file(pages.audience(), copied)?;
    let (_, options) = open.export_options(&printed, pages);
    Ok(slides::write(printed.with_names(), &options).source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_typeset::Engine;
    use std::path::PathBuf;

    /// The sample presentation of the typesetter's tests.
    fn sample() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk")
    }

    #[test]
    fn the_sample_is_read_with_its_companions_and_typeset() {
        let mut opened = open(&sample()).unwrap();
        assert!(opened.companions().notations.is_some());
        let delta = opened.refresh(&Engine::new());
        assert!(delta.diagnostics.is_empty(), "{:?}", delta.diagnostics);
        let made = opened.pdf(&Engine::new(), SlidesPages::Clicks, &decker_session::PdfChoices::default()).unwrap();
        assert_eq!(made.pages, 5);
        assert!(made.pdf.starts_with(b"%PDF"));
        assert_eq!(made.notes, "# 1\n\nStart with the photograph.\n");
        assert!(source(&opened, SlidesPages::Slides, CopyOf::default()).unwrap().contains("slides.presentation"));
    }
}
