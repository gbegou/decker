//! The words of formulas in the PDF, and PDF/UA, which refuses a formula without any.

use std::collections::BTreeSet;

use decker_slides::{Container, ElementAttrs, ElementKind, Formula, Presentation, Rect, SlideAttrs, Video};
use decker_typeset::slides::typeset as typeset_slides;
use decker_typeset::{typeset, ByParts, Engine, Files, Options, PdfRequest};

use crate::common::everything;

/// Formulas in the text, a heading, a note and a table, displayed with a number and without; one
/// has words of its own.
const SOURCE: &str = "+++\ntitle = \"Tides\"\n[layout.headings]\nchapters = true\n+++\n\n\
    # The angle $theta$\n\nThe depth $h/2$.^[Or $k^2$.]\n\n$$ sqrt(h) $$ {#eq:one}\n\n\
    $$ E = m c^2 $$ {.unnumbered alt=\"energy is mass\"}\n\n# Waves\n\n\
    $$ omega^3 $$ {alt=\"the cube\"}\n\n| a | b |\n|---|---|\n| $x_1$ | 2 |\n";

/// What an accessible PDF asks for.
const ACCESSIBLE: PdfRequest =
    PdfRequest { standard: "ua-1", tagged: true, pages: None, metadata: None, now: None, symbols: None };

#[test]
fn every_formula_of_a_document_has_words_and_the_file_is_pdf_ua() {
    let document = decker_doc::format::read(SOURCE, &BTreeSet::new()).expect("a document");
    for way in [ByParts::Never, ByParts::Always] {
        let options = Options { by_parts: way, ..Options::default() };
        let done = typeset(&Engine::new(), &document, &Files::none(), &options).expect("pages");
        let request = PdfRequest { metadata: Some(&document.meta.written()), ..ACCESSIBLE };
        let pdf = everything(&done.compiled.pdf_as(&request).expect("PDF/UA"));
        for words in ["theta", "h over 2", "k squared", "square root of h", "energy is mass", "the cube", "x sub 1"] {
            assert!(pdf.contains(words), "{words}, {way:?}");
        }
        // Words of one's own take the place of decker's.
        assert!(!pdf.contains("E equals") && !pdf.contains("cubed"));
        // The pages are as they were, for the window and for a file without tags.
        let untagged = done.compiled.pdf_as(&PdfRequest { tagged: false, ..PdfRequest::default() }).expect("a PDF");
        assert!(!everything(&untagged).contains("square root"));
    }
}

#[test]
fn the_formulas_of_slides_have_words() {
    let mut presentation = Presentation::new();
    presentation.meta.title = decker_text::Text::plain("Waves");
    let slide = presentation.push_slide(SlideAttrs::default());
    for (source, alt) in [("a/b", ""), ("E = m c^2", "energy is mass")] {
        let formula = Formula { source: source.into(), alt: alt.into(), ..Formula::default() };
        let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 200.0, 80.0), ..ElementAttrs::default() };
        presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Formula(formula));
    }
    // Sections and titles go down one level at a time, whatever the slides start.
    let starts = |section: Option<&str>, subsection: Option<&str>| SlideAttrs {
        section: section.map(String::from),
        subsection: subsection.map(String::from),
        ..SlideAttrs::default()
    };
    presentation.push_slide(starts(None, Some("Alone")));
    presentation.push_slide(starts(Some("Tides"), Some("Spring")));
    let done = typeset_slides(&Engine::new(), &presentation, &Files::none(), &Default::default()).expect("pages");
    let pdf = everything(&done.compiled.pdf("ua-1", None).expect("PDF/UA"));
    assert!(pdf.contains("a over b") && pdf.contains("energy is mass") && !pdf.contains("equals"));
}

/// Typst says "missing alt text" without a place, and the person can describe neither.
#[test]
fn a_panel_with_a_label_and_the_picture_of_a_video_are_described() {
    let files = || Files::none().with("tank.png", include_bytes!("samples/tank.png").to_vec());
    let text =
        "+++\ntitle = \"T\"\n+++\n\n::: {#fig:two .subfigures}\n![From the side](tank.png){#fig:a alt=\"A tank\"}\n\
                ![Again](tank.png){alt=\"The same\"}\n\nTwo.\n:::\n\nSee @fig:a.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &files(), &Options::default()).expect("pages");
    let request = PdfRequest { metadata: Some(&document.meta.written()), ..ACCESSIBLE };
    let pdf = everything(&done.compiled.pdf_as(&request).expect("PDF/UA"));
    assert!(pdf.contains("From the side") && pdf.contains("A tank"));

    let mut presentation = Presentation::new();
    presentation.meta.title = decker_text::Text::plain("Waves");
    let slide = presentation.push_slide(SlideAttrs::default());
    let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 200.0, 80.0), ..ElementAttrs::default() };
    let video = Video { source: "wave.mp4".into(), poster: Some("tank.png".into()), ..Video::default() };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Video(video));
    let done = typeset_slides(&Engine::new(), &presentation, &files(), &Default::default()).expect("pages");
    done.compiled.pdf("ua-1", None).expect("PDF/UA");
}

/// An entry of the contents put in anything more than its own element is no entry for PDF/UA.
#[test]
fn a_thesis_with_its_contents_is_pdf_ua() {
    let text = "+++\ntitle = \"T\"\n[layout.headings]\nchapters = true\n+++\n\n::: {.contents}\n:::\n\n\
                # One\n\nA.\n\n## Under\n\nB.\n\n# Two\n\nC.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("pages");
    let request = PdfRequest { metadata: Some(&document.meta.written()), ..ACCESSIBLE };
    done.compiled.pdf_as(&request).expect("PDF/UA");
}
