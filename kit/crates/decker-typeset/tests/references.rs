//! How a sentence says its references in French, and what follows a sentence that ends with a colon.

use decker_doc::{Document, Part, Position};
use decker_typeset::{typeset, Engine, Files, Geometry, Options, Typeset};

fn made(text: &str) -> (Document, Typeset) {
    let document = decker_doc::format::read(text, &[].into()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}\n{}", done.failed, done.written.source);
    (document, done)
}

/// The page, in one line with ordinary spaces.
fn page(text: &str) -> String {
    let (_, done) = made(text);
    let page = done.compiled.page_text(0).expect("a page").replace('\u{a0}', " ").replace('\u{2060}', "");
    page.split_whitespace().collect::<Vec<_>>().join(" ")
}

const FRENCH: &str = "+++\nlanguage = \"fr\"\n+++\n\n# Cuve {#sec:a}\n\n\
    Dans la @sec:a, la @eq:b et de @eq:b. @tab:c suit, cf. @tab:c.\n\n\
    $$ a = b $$ {#eq:b}\n\n| A |\n|---|\n| 1 |\n\n: Un. {#tab:c}\n";

#[test]
fn a_french_sentence_says_its_references_with_small_letters_and_apostrophes() {
    let text = page(FRENCH);
    let said = "Dans la section 1, l’équation (1) et de l’équation (1). Tableau 1 suit, cf. tableau 1.";
    assert!(text.contains(said), "{text}");
    assert!(text.contains("Tableau 1 – Un."), "{text}");
    let english = page(&FRENCH.replace("\"fr\"", "\"en\""));
    assert!(english.contains("Dans la Section 1, la Equation (1) et de Equation (1). Table 1 suit"), "{english}");
    assert!(english.contains("Table 1. Un."), "{english}");
}

#[test]
fn the_caret_finds_the_letters_around_an_apostrophe() {
    let (document, done) = made(FRENCH);
    let geometry = Geometry::read(&done.compiled, &done.written);
    let block = &document.blocks()[1];
    let plain = block.kind.text(&Part::Body).expect("words").to_plain();
    // The "l", the "a" that is an apostrophe and the space after it, then the reference.
    let start =
        plain.find("la \u{fffc}").or_else(|| plain.match_indices("la ").nth(1).map(|(at, _)| at)).expect("there");
    let start = plain[..start].chars().count();
    let lefts: Vec<f64> = (start..start + 4)
        .map(|offset| geometry.caret(&Position::body(block.id, offset)).expect("a place on the page").x)
        .collect();
    assert!(lefts.windows(2).all(|two| two[0] <= two[1]), "{lefts:?}");
    assert!(lefts[3] - lefts[0] < 12.0, "{lefts:?}");
}

/// The last line of the first page, for a paragraph and a list after so many lines.
fn foot(lines: usize, ends: &str) -> (String, bool) {
    let filler = "Line.\n\n".repeat(lines);
    let (_, done) = made(&format!("{filler}What we need{ends}\n\n- a tank\n- a pump\n"));
    let first = done.compiled.page_text(0).expect("a page");
    // The number of the page is the last line.
    let last = first.lines().rev().nth(1).unwrap_or_default().to_string();
    (last, done.compiled.page_count() > 1)
}

#[test]
fn a_sentence_that_ends_with_a_colon_goes_with_its_list() {
    let first =
        |ends: &'static str| (20..60).map(move |lines| foot(lines, ends)).filter(|(_, cut)| *cut).map(|(last, _)| last);
    // Another sentence can be the last of its page.
    assert!(first(".").any(|last| last == "What we need."));
    assert!(first(":").all(|last| last != "What we need:"));
}

#[test]
fn a_sentence_kept_with_its_list_is_pushed_in_as_the_others() {
    let text = "+++\n[layout.text]\nindent = \"20pt\"\n+++\n\nOne.\n\nTwo.\n\nWhat we need:\n\n- a tank\n";
    let (document, done) = made(text);
    let geometry = Geometry::read(&done.compiled, &done.written);
    let left = |rank: usize| geometry.caret(&Position::body(document.blocks()[rank].id, 0)).expect("a place").x;
    assert!((left(1) - left(2)).abs() < 0.01 && left(1) > left(0) + 19.0, "{} {} {}", left(0), left(1), left(2));
}
