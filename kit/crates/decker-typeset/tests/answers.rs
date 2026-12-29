//! The spaces for the answers on the pages: a question is on the page of its space, wherever it falls.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::Document;
use decker_typeset::{typeset, ByParts, Engine, Files, Moment, Options};

fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// The text of each page, without the spaces.
fn pages(engine: &Engine, text: &str, by_parts: ByParts) -> Vec<String> {
    let options = Options { by_parts, ..Options::default() };
    let done = typeset(engine, &read(text), &Files::none(), &options).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    let texts = (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).unwrap_or_default());
    texts.map(|text| text.split_whitespace().collect()).collect()
}

/// Lines before something, so that it falls anywhere on a page.
fn lines(count: usize) -> String {
    "A line.\n\n".repeat(count)
}

#[test]
fn a_question_is_on_the_page_of_its_space() {
    let space = "::: {.answer lines=\"12\" points=\"2\"}\n:::\n";
    let inside = "    ::: {.answer lines=\"12\" points=\"2\"}\n    :::\n";
    let engine = Engine::new();
    let forms = [
        // An item with a formula, an exercise, and paragraphs under a heading.
        format!("1.  Start.\n\n    $$ v = 1 $$\n\n    End.\n\n{inside}"),
        format!("::: {{.exercise}}\nStart.\n\nEnd.\n\n{space}:::\n"),
        format!("# Start.\n\nEnd.\n\n{space}"),
    ];
    for form in &forms {
        for count in (12..36).step_by(4) {
            let pages = pages(&engine, &format!("{}{form}", lines(count)), ByParts::Never);
            let of = |word: &str| pages.iter().position(|page| page.contains(word)).expect("on a page");
            assert_eq!((of("Start."), of("End.")), (of("(2points)"), of("(2points)")), "{count} lines, {form}");
        }
    }
}

#[test]
fn the_parts_of_a_question_can_be_on_several_pages() {
    let space = "        ::: {.answer lines=\"20\"}\n        :::\n\n";
    let text = format!("1.  Stem.\n\n    a.  First.\n\n{space}    b.  Second.\n\n{space}2.  Next.\n");
    let pages = pages(&Engine::new(), &text, ByParts::Never);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert!(pages[0].contains("Stem.") && pages[0].contains("First.") && pages[1].contains("Second."), "{pages:?}");
}

#[test]
fn a_space_longer_than_a_page_goes_on() {
    let pages =
        pages(&Engine::new(), "Why?\n\n::: {.answer lines=\"50\" points=\"1\"}\n:::\n\nAfter.\n", ByParts::Never);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert!(pages[0].contains("Why?(1point)") && pages[1].contains("After."), "{pages:?}");
}

#[test]
fn a_heading_stays_with_its_figure_when_the_layout_asks() {
    let asks = "+++\n[layout.headings]\nkeep_figure = true\n+++\n\n";
    let engine = Engine::new();
    let table = "| a |\n|---|\n".to_string() + &"| b |\n".repeat(12) + "\n: Tides.\n";
    let cut = |head: &str| {
        let is_cut = |count: usize| {
            let text = format!("{head}{}# Start.\n\nEnd.\n\n{table}", lines(count));
            let pages = pages(&engine, &text, ByParts::Never);
            let of = |word: &str| pages.iter().position(|page| page.contains(word)).expect("on a page");
            of("Start.") != of("Tides.")
        };
        (18..36).step_by(3).filter(|count| is_cut(*count)).count()
    };
    assert!(cut("") > 0);
    assert_eq!(cut(asks), 0);
}

#[test]
fn a_paper_with_each_form_is_the_same_by_parts_and_is_pdf_ua() {
    let forms = ["lines=\"3\"", "height=\"2cm\"", "box=\"2cm\"", "squares=\"2cm\"", "space=\"none\""];
    let mut text = String::from("+++\ntitle = \"Midterm\"\n+++\n\n");
    for (rank, form) in forms.iter().enumerate() {
        text += &format!("{}.  Why?\n\n    ::: {{.answer {form} points=\"1.5\"}}\n    :::\n\n", rank + 1);
    }
    text += "# Open\n\nWrite.\n\n::: {.answer}\n:::\n";
    let engine = Engine::new();
    assert_eq!(pages(&engine, &text, ByParts::Never), pages(&engine, &text, ByParts::Always));
    let done = typeset(&engine, &read(&text), &Files::none(), &Options::default()).expect("typeset");
    done.compiled.pdf("ua-1", Moment::from_unix(0)).expect("PDF/UA");
}
