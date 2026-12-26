//! A whole presentation, from its folder to pages.
//!
//! The sample `tests/samples/talk/` (a theme with a footer, layouts, builds, every kind
//! of element, notations and a bibliography) is read, typeset one page a slide and one
//! page a click, and its PDFs are left in the build folder (`target/samples/`) to be
//! looked at.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::path::{Path, PathBuf};

use decker_slides::format;
use decker_typeset::slides::{self, Options, Pages};
use decker_typeset::{Engine, Files};

/// The folder of the sample.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/talk")
}

/// Reads the sample, with what its notations and bibliography give the texts.
fn sample() -> (decker_slides::Presentation, decker_typeset::Options) {
    let read = |name: &str| std::fs::read_to_string(folder().join(name)).expect("the sample is there");
    let set = decker_science::NotationSet::load(&folder()).expect("the notations are read").expect("there are some");
    let acronyms = set.acronym_names().into_iter().collect();
    let presentation = format::read(&read(format::FILE_NAME), &acronyms).expect("the sample is a presentation");
    let texts =
        decker_typeset::Options::default().with_notations(&set, "en").with_bibliography(&read("references.bib"));
    (presentation, texts)
}

/// Typesets the sample, checks nothing was set aside, and leaves the PDF to look at.
fn typeset(pages: Pages, name: &str) -> slides::Typeset {
    let (presentation, texts) = sample();
    let options = Options { texts, pages, ..Options::default() };
    let typeset = slides::typeset(&Engine::new(), &presentation, &Files::folder(&folder()), &options)
        .unwrap_or_else(|errors| panic!("{errors:?}\n{}", slides::write(&presentation, &options).source));
    assert!(typeset.failed.is_empty(), "{:?}", typeset.diagnostics(&presentation));
    assert_eq!(typeset.notations_problem, None);
    assert_eq!(typeset.preamble_problem, None);
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/samples");
    std::fs::create_dir_all(&out).expect("the build folder can be written");
    std::fs::write(out.join(name), typeset.compiled.pdf("", None).expect("a PDF")).expect("saved");
    typeset
}

#[test]
fn the_sample_presentation_is_typeset_one_page_a_slide() {
    let typeset = typeset(Pages::Slides, "talk.pdf");
    assert_eq!(typeset.compiled.page_count(), 3);
    assert_eq!(typeset.compiled.page_size(0), Some((960.0, 540.0)));
    let source = &typeset.written.source;
    assert!(source.contains("#decker.acronym(\"cfd\", form: \"auto\")"), "{source}");
    assert!(source.contains("#cite(<knuth1984>"), "{source}");
    // The footer of the theme, with the number of each slide; not on the title slide,
    // whose layout hides the theme's elements.
    assert!(source.contains("Tides — 2 \\/ 3") || source.contains("Tides — 2 / 3"), "{source}");
    assert!(!source.contains("— 1 / 3"), "{source}");
    for page in 0..3 {
        assert!(typeset.compiled.svg(page).is_some_and(|svg| svg.starts_with("<svg")));
    }
}

#[test]
fn the_sample_presentation_is_typeset_one_page_a_click() {
    let typeset = typeset(Pages::Clicks, "talk-clicks.pdf");
    // The second slide takes two clicks: three pages; the others one each.
    assert_eq!(typeset.compiled.page_count(), 5);
    let clicks: Vec<Option<u32>> = typeset.written.pages.iter().map(|page| page.click).collect();
    assert_eq!(clicks, [Some(0), Some(0), Some(1), Some(2), Some(0)]);
}

#[test]
fn every_element_of_the_sample_has_a_frame_on_its_page() {
    let (presentation, _) = sample();
    for slide in presentation.slides() {
        let frames = slides::frames(&presentation, slide.id, None);
        let ids: Vec<_> = slide.elements.iter().flat_map(decker_slides::Element::ids).collect();
        let framed: Vec<_> = frames.iter().map(|frame| frame.element).collect();
        assert_eq!(framed, ids);
        // A click at the center of an element of the slide finds it, or one in front.
        for frame in frames.iter().filter(|frame| frame.group.is_none()) {
            let centre = decker_slides::Point {
                x: frame.rect.x + frame.rect.width / 2.0,
                y: frame.rect.y + frame.rect.height / 2.0,
            };
            assert!(slides::hit(&frames, centre).is_some());
        }
    }
}

/// The horizontal scale of the black square of a drawing in a box of 400 by 300 points, under a title.
fn scale_under(title: &str) -> f64 {
    let source = format!("{title}\\n\\n#rect(width: 200pt, height: 100pt, fill: black)");
    let text = format!(
        "[[slides]]\n\n[[slides.elements]]\ntype = \"typst\"\nrect = [10.0, 10.0, 400.0, 300.0]\nsource = \"{source}\"\n"
    );
    let presentation = format::read(&text, &Default::default()).expect("a presentation");
    let typeset = slides::typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
    let svg = typeset.compiled.svg(0).expect("a page");
    // Typst writes the scale as the first number of a matrix.
    let scales = svg.split("matrix(").skip(1).filter_map(|rest| rest.split([' ', ',']).next()?.parse::<f64>().ok());
    scales.fold(1.0, f64::min)
}

#[test]
fn the_long_title_of_a_drawing_takes_lines_and_does_not_shrink_it() {
    assert!((scale_under("Short") - 1.0).abs() < 1e-6);
    let long = "Employment of workers with a degree grew at two to three percent a year. ".repeat(3);
    assert!((scale_under(&long) - 1.0).abs() < 1e-6, "{}", scale_under(&long));
    // A drawing too wide is still made to fit.
    assert!(scale_under("#rect(width: 800pt)") < 0.6);
}
