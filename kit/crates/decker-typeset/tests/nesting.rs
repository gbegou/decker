//! What is nested without end is typeset as something else, and does not end the program:
//! a stack overflow cannot be caught, and would take every open document with it.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::{BlockKind, Document, Equation, Paragraph, Raw};
use decker_text::{Inline, Text};
use decker_typeset::{typeset, Engine, Files, Options};

#[test]
fn formulas_and_raw_typst_nested_without_end_leave_the_rest_of_the_page() {
    let deep = 3_000;
    let mut document = Document::new();
    document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Before.") }));
    for (open, close) in [("(", ")"), ("sqrt(", ")"), ("x^(", ")"), ("x^", "x"), ("a/", "b")] {
        let source = format!("{}x{}", open.repeat(deep), close.repeat(deep));
        document.push(BlockKind::Equation(Equation { source: source.clone(), numbered: true, ..Equation::default() }));
        document.push(BlockKind::Paragraph(Paragraph { text: Text::from_inlines(vec![Inline::math(&source)]) }));
    }
    let typst = format!("{}x{}", "#[".repeat(deep), "]".repeat(deep));
    document.push(BlockKind::Raw(Raw { typst, latex: String::new() }));
    document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("After.") }));
    let engine = Engine::new();
    let done = typeset(&engine, &document, &Files::default(), &Options::default()).expect("typeset");
    assert!(done.compiled.page_count() >= 1);
    assert!(done.written.source.contains("Before.") && done.written.source.contains("After."));
}

#[test]
fn a_block_inside_another_does_not_turn_the_page() {
    let source = "::: {.landscape custom-style=\"Key\"}\nOutside.\n\n::: {.landscape}\nInside.\n:::\n:::\n";
    let document = decker_doc::format::read(source, &std::collections::BTreeSet::new()).expect("read");
    assert!(document.blocks().iter().any(|block| block.attrs.continues && block.attrs.landscape), "{document:?}");
    let done = typeset(&Engine::new(), &document, &Files::default(), &Options::default()).expect("typeset");
    assert_eq!(done.compiled.page_count(), 1);
}
