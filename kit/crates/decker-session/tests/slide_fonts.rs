//! The font of slides: Fira Sans in a new presentation, with the formulas that go with it, and
//! nothing changed in a presentation that does not name it.
//!
//! The names of the fonts are read in the PDF, which carries the letters each page uses.

use std::path::Path;

use decker_session::{create_presentation, OpenPresentation, PdfChoices, SlidesPages, PRESENTATION_FILE};
use decker_typeset::Engine;

/// The names of the fonts a PDF carries: each is written `/FontName /ABCDEF+FiraSans-Bold`, six
/// letters being the mark of a font of which only the letters used are there.
fn fonts_of(pdf: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(pdf);
    let after = text.split("/FontName /").skip(1);
    let names = after.filter_map(|rest| rest.split(|c: char| c.is_whitespace() || c == '/').next());
    let mut names: Vec<String> = names.map(|name| name.split('+').next_back().unwrap_or(name).to_string()).collect();
    names.sort();
    names.dedup();
    names
}

/// The elements the talks of these tests have on their slide: words, a formula and a table.
const ELEMENTS: &str = r#"
[[slides]]
layout = "Title and content"

[[slides.elements]]
type = "text"
rect = [50.0, 100.0, 800.0, 100.0]
placeholder = "body1"

[[slides.elements.paragraphs]]
text = "The viscosity $nu$ of *water* is $10^(-6)$"

[[slides.elements]]
type = "formula"
rect = [50.0, 250.0, 800.0, 80.0]
source = "cal(L) = integral x dif x"

[[slides.elements]]
type = "table"
rect = [50.0, 350.0, 400.0, 100.0]
header_rows = 1
columns = [{ align = "Left" }]
rows = [["Series"], ["B"]]
"#;

/// The fonts of the PDF of a talk in a folder, after `change` has changed its file.
fn fonts_after(place: &Path, change: impl Fn(String) -> String) -> Vec<String> {
    let file = place.join(PRESENTATION_FILE);
    let text = std::fs::read_to_string(&file).expect("the file is there");
    std::fs::write(&file, change(text)).expect("written");
    let (mut open, _) = OpenPresentation::open(place, "Ana").expect("the presentation opens");
    let engine = Engine::new();
    let delta = open.refresh(&engine);
    assert!(delta.diagnostics.is_empty(), "{:?}", delta.diagnostics);
    fonts_of(&open.pdf(&engine, SlidesPages::Clicks, &PdfChoices::default()).expect("a PDF").pdf)
}

#[test]
fn a_new_presentation_is_in_fira_sans_and_the_pdf_carries_it() {
    let place = tempfile::tempdir().expect("a folder");
    create_presentation(place.path(), "Tides", "Plain").expect("made");
    let fonts = fonts_after(place.path(), |text| text + ELEMENTS);
    let has = |name: &str| fonts.iter().any(|font| font.starts_with(name));
    for name in ["FiraSans-Regular", "FiraSans-SemiBold", "FiraSans-Italic", "FiraMath-Regular"] {
        assert!(has(name), "{name} is not among {fonts:?}");
    }
    // The script L and the nu, which Fira Math lacks or draws like a v.
    assert!(has("NewCMMath"), "{fonts:?}");
    // The foot, the table, the title: nothing is left in the font of papers.
    assert!(!has("LibertinusSerif"), "{fonts:?}");
}

#[test]
fn arabic_is_printed_with_the_font_that_comes_with_decker() {
    let place = tempfile::tempdir().expect("a folder");
    create_presentation(place.path(), "Tides", "Plain").expect("made");
    // No diagnostic either: no font of the computer is used.
    let fonts = fonts_after(place.path(), |text| text + &ELEMENTS.replace("The viscosity", "**مرحبا** معادلات"));
    for name in ["NotoNaskhArabic-Regular", "NotoNaskhArabic-Bold"] {
        assert!(fonts.iter().any(|font| font.starts_with(name)), "{name} is not among {fonts:?}");
    }

    let engine = Engine::new();
    let document = decker_doc::format::read("معادلات\n", &std::collections::BTreeSet::new()).expect("a document");
    let done = decker_typeset::typeset(&engine, &document, &decker_typeset::Files::none(), &Default::default());
    let pdf = done.expect("typeset").compiled.pdf("", None).expect("a PDF");
    // The number of the page is in the font of the text.
    assert_eq!(fonts_of(&pdf), ["LibertinusSerif-Regular", "NotoNaskhArabic-Regular"]);
}

#[test]
fn a_presentation_that_names_no_font_keeps_the_one_it_had() {
    let place = tempfile::tempdir().expect("a folder");
    create_presentation(place.path(), "Tides", "Plain").expect("made");
    let fonts = fonts_after(place.path(), |text| text.replace("font = \"Fira Sans\"\n", "") + ELEMENTS);
    assert!(fonts.iter().any(|font| font.starts_with("LibertinusSerif")), "{fonts:?}");
    assert!(!fonts.iter().any(|font| font.starts_with("Fira")), "{fonts:?}");
}
