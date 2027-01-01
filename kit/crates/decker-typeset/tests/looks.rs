//! Options of the layout that change how things look: the first line after a heading, the names of captions, the
//! font of formulas.

use decker_doc::format::read;
use decker_doc::{Document, Part, Position};
use decker_science::values::Values;
use decker_typeset::{typeset, Engine, Files, Geometry, Options, Typeset};
use std::sync::Arc;

fn done(header: &str, text: &str) -> (Document, Typeset) {
    let document = read(&format!("+++\n{header}+++\n\n{text}"), &[].into()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    (document, done)
}

/// How far each paragraph starts from the first heading, in points.
fn starts(header: &str) -> Vec<f64> {
    let text = "# Tides\n\nFirst.\n\nSecond.\n\n$$ a $$\n\nAfter the formula.\n\n## The moon\n\nThird.\n";
    let (document, done) = done(header, text);
    let geometry = Geometry::read(&done.compiled, &done.written);
    let start = |rank: usize| {
        let position = Position { block: document.blocks()[rank].id, part: Part::Body, offset: 0 };
        geometry.caret(&position).expect("a place on the page").x
    };
    [1, 2, 4, 6].map(|rank| (start(rank) - 70.87).round()).to_vec()
}

#[test]
fn the_first_paragraph_after_a_heading_is_pushed_in_as_the_language_wants() {
    let layout = |language: &str, first: &str| {
        format!("language = \"{language}\"\n[layout.text]\nindent = \"20pt\"\nindent_first = \"{first}\"\n")
    };
    assert_eq!(starts(&layout("en", "auto")), [0.0, 20.0, 0.0, 0.0]);
    assert_eq!(starts(&layout("fr", "auto")), [20.0, 20.0, 0.0, 20.0]);
    assert_eq!(starts(&layout("en", "always")), [20.0, 20.0, 0.0, 20.0]);
    assert_eq!(starts(&layout("fr", "never")), [0.0, 20.0, 0.0, 0.0]);
    assert_eq!(starts("language = \"fr\"\n"), [0.0; 4], "nothing is pushed in without an indent");
}

#[test]
fn appendices_have_a_dot_after_their_number_when_the_sections_have_one() {
    let text = "# Tides\n\n## The moon\n\n# Data {.appendix}\n\n## Buoys\n";
    let printed = |pattern: &str| {
        let (_, done) = done(&format!("[layout.headings]\nnumbering = \"{pattern}\"\n"), text);
        done.compiled.page_text(0).unwrap_or_default().replace('\u{a0}', " ")
    };
    let (dot, none) = (printed("1.1."), printed("1.1"));
    assert!(dot.contains("1.1. ") && dot.contains("A.1. "), "{dot}");
    assert!(none.contains("A.1 ") && !none.contains("A.1."), "{none}");
}

#[test]
fn the_name_of_a_caption_can_be_bold_or_in_small_capitals() {
    let table = "| a |\n|---|\n| b |\n\n: Depths. {#tbl:one}\n\nSee [@tbl:one].\n";
    let fonts = |style: &str| {
        let (_, done) = done(&format!("[layout.captions]\nname_style = \"{style}\"\n"), table);
        assert!(done.compiled.page_text(0).unwrap_or_default().contains("Depths."));
        done.compiled.svg(0).unwrap_or_default()
    };
    assert_ne!(fonts("plain"), fonts("bold"));
    assert_ne!(fonts("plain"), fonts("small-caps"));
}

#[test]
fn formulas_are_in_the_font_chosen_and_in_that_of_decker_without_it() {
    let formula = |font: &str| {
        let (_, done) = done(&format!("[layout.text]\nmath_font = \"{font}\"\n"), "$$ integral x $$\n");
        (done.compiled.svg(0).unwrap_or_default(), done.compiled.warnings.len())
    };
    assert_ne!(formula("Fira Math").0, formula("").0);
    assert_eq!((formula("Fira Math").1, formula("").1), (0, 0));
    // A font that is nowhere is told, and decker's is used.
    assert_eq!(formula("No Such Math"), (formula("").0, 1));
}

#[test]
fn a_unit_stays_on_one_line_in_a_table() {
    // Three columns that share a line too short for them.
    let long = "a rather long description of what was measured there";
    let text = format!(
        "| Quantity | Value (W/(m^2^ K)) | Unit |\n|---|---|---|\n| {long} {long} | {long} | W/(m² K) |\n\
         | {long} | {long} {long} | kg m^-3^ |\n"
    );
    let (document, done) = done("[layout.page]\nwidth = \"14cm\"\nheight = \"20cm\"\n", &text);
    let geometry = Geometry::read(&done.compiled, &done.written);
    let height = |row: usize, column: usize, offset: usize| {
        let position = Position { block: document.blocks()[0].id, part: Part::Cell { row, column }, offset };
        geometry.caret(&position).expect("a place on the page").top
    };
    // From after the first letter of the unit to its last; a raised letter is a little higher.
    for (row, column, from, to) in [(0, 1, 8, 14), (1, 2, 1, 7), (2, 2, 1, 5)] {
        let apart = (height(row, column, from) - height(row, column, to)).abs();
        assert!(apart < 5.0, "row {row}, column {column}: {apart}");
    }
}

#[test]
fn the_title_of_a_list_is_as_far_below_the_text_as_that_of_a_section() {
    let space = |title: &str| {
        let (document, done) = done("", &format!("Before.\n\n{title}\n\n# The moon\n\nAfter.\n"));
        let geometry = Geometry::read(&done.compiled, &done.written);
        let place = |rank: usize| geometry.block(document.blocks()[rank].id).expect("on a page").boxes[0];
        let (text, next) = (place(0), place(1));
        next.top - text.bottom
    };
    let (list, section) = (space("::: {.contents}\n:::"), space("# Tides"));
    assert!((list - section).abs() < 4.0, "{list} against {section}");
}

#[test]
fn the_letter_of_a_variant_in_a_title_is_in_the_font_of_the_title() {
    let (values, wrong) = Values::parse("[values]\nvariant = \"B\"\n").expect("values");
    assert!(wrong.is_empty(), "{wrong:?}");
    let options = Options { values: Arc::new(values), ..Options::default() };
    // The same page as with the letter typed in the title, and in a heading.
    let page = |letter: &str| {
        let text = format!("+++\ntitle = \"Exam {letter}\"\n+++\n\n# Paper {letter}\n\nTides.\n");
        let document = read(&text, &[].into()).expect("a document");
        let done = typeset(&Engine::new(), &document, &Files::none(), &options).expect("typeset");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        done.compiled.svg(0).unwrap_or_default()
    };
    let printed = page("$val.variant$");
    assert!(!printed.is_empty());
    assert!(printed == page("B"), "the letter is not that of the title");
    assert!(printed != page("$\"B\"$"), "a word in a formula is in the font of formulas");
}
