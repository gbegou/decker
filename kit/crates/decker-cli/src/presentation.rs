//! Presentations at the command line: `decker typeset` and `decker check` on a folder
//! that holds a `presentation.toml` rather than a `document.md`.
//!
//! The presentation is opened as decker Stage opens it, by its session
//! ([`OpenPresentation`]), so that the command line and the app read the folder, mend
//! the bibliography, set aside what Typst refuses and report it the same way.

use std::path::Path;

use decker_session::{OpenPresentation, SlidesPdf};
use decker_typeset::slides::{self, Options, Pages};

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
pub fn source(open: &OpenPresentation, of: SlidesPdf) -> String {
    let presentation = open.presentation();
    let texts = open.companions().options(&presentation.meta.language);
    let (pages, output) = of.typesetting();
    slides::write(presentation, &Options { texts, pages, output, ..Options::default() }).source
}

/// How many pages a PDF of the presentation has: one a slide, or one a click, of the
/// slides of its output.
pub fn page_count(open: &OpenPresentation, of: SlidesPdf) -> usize {
    let (pages, output) = of.typesetting();
    let slides = open.presentation().slides().iter();
    let made = slides.filter(|slide| output.is_none_or(|output| slide.attrs.visibility.is_in(output)));
    match pages {
        Pages::Slides | Pages::Layers => made.count(),
        // `as usize` widens the number of clicks, which always fits.
        Pages::Clicks => made.map(|slide| slide.last_step() as usize + 1).sum(),
    }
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
        assert_eq!(page_count(&opened, SlidesPdf::Talk), 5);
        assert!(opened.pdf(&Engine::new(), SlidesPdf::Talk).unwrap().starts_with(b"%PDF"));
        assert!(source(&opened, SlidesPdf::Handout).contains("slides.presentation"));
    }
}
