//! Drawings that a Typst package refuses: Typst says so without a place in the source, and only
//! they are replaced by a box, in a document and on a slide.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::{BlockId, BlockKind, Document, Paragraph, Raw};
use decker_text::Text;
use decker_typeset::{slides, typeset, typeset_after, Engine, Files, Options};

/// A drawing of CeTZ with a line to a place.
fn drawing(to: &str) -> String {
    format!("#import \"@preview/cetz:0.5.2\": canvas, draw\n#canvas({{ draw.line((0, 0), {to}) }})")
}

/// A document of paragraphs with drawings among them, and the drawings' blocks.
fn drawings(places: &[&str]) -> (Document, Vec<BlockId>) {
    let mut document = Document::new();
    let mut drawings = Vec::new();
    for place in places {
        document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Words.") }));
        drawings.push(document.push(BlockKind::Raw(Raw { typst: drawing(place), latex: String::new() })));
    }
    (document, drawings)
}

#[test]
fn the_drawings_of_a_document_that_a_package_refuses_are_set_aside_alone() {
    let engine = Engine::new();
    let (document, blocks) = drawings(&["(1, 0)", "\"nowhere\"", "(1, 1)", "(1, 0, 0, 0, 0)"]);
    // With notations in use: they are not to blame, and stay.
    let options = Options { notations: Some("#let depth = $h$".into()), ..Options::default() };
    let done = typeset(&engine, &document, &Files::none(), &options).expect("typeset");
    let failed: Vec<BlockId> = done.failed.keys().copied().collect();
    assert_eq!(failed, [blocks[1], blocks[3]], "{:?}", done.failed);
    assert!(done.failed[&blocks[1]].contains("nowhere"), "{:?}", done.failed);
    assert_eq!(done.notations_problem, None);

    // Put right, it is drawn again. The blocks of a document made the same way have the same names.
    let (better, _) = drawings(&["(1, 0)", "(2, 0)", "(1, 1)", "(1, 0, 0, 0, 0)"]);
    let again = typeset_after(&engine, &better, &Files::none(), &options, Some(&done)).expect("typeset");
    assert_eq!(again.failed.keys().copied().collect::<Vec<_>>(), [blocks[3]], "{:?}", again.failed);
}

#[test]
fn a_drawing_of_a_slide_that_a_package_refuses_is_set_aside_alone() {
    let element = |typst: &str| {
        format!("[[slides.elements]]\ntype = \"typst\"\nrect = [40.0, 140.0, 300.0, 200.0]\nsource = '''{typst}'''\n\n")
    };
    let group = "[[slides.elements]]\ntype = \"group\"\nrect = [0.0, 0.0, 900.0, 500.0]\n\n";
    let inside = element(&drawing("\"nowhere\"")).replace("slides.elements", "slides.elements.elements");
    let text = format!(
        "title = \"T\"\nwidth = 960.0\nheight = 540.0\n\n[[slides]]\n\n{}{group}{inside}[[slides]]\n\n{}",
        element(&drawing("(1, 0)")),
        element(&drawing("(1, 1)")),
    );
    let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
    let done = slides::typeset(&Engine::new(), &presentation, &Files::none(), &slides::Options::default());
    let done = done.expect("typeset");
    assert_eq!(done.compiled.page_count(), 2);
    let said = done.diagnostics(&presentation);
    assert_eq!((done.failed.len(), said.len()), (1, 1), "{:?}", done.failed);
    assert!(said[0].message.contains("nowhere"), "{said:?}");
    // The drawing inside the group, not the group.
    let id = done.failed.keys().next().expect("one");
    let kind = &presentation.element(*id).expect("the element").kind;
    assert!(matches!(kind, decker_slides::ElementKind::Typst(_)), "{kind:?}");
}
