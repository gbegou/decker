//! The base layout of a letter: its parts in their places, the title as the subject line.

use decker_doc::format::read;
use decker_typeset::{typeset, Engine, Files, Options};

/// A letter in a language, with all its parts.
pub const LETTER: &str = "+++\ntitle = \"The tank\"\nlanguage = \"LANGUAGE\"\n\n[[authors]]\nname = \"Nobody\"\n\n\
    [layout]\nbase = \"Letter\"\nbase_version = 1\n+++\n\n\
    ::: {custom-style=\"sender\"}\nAna\\\n12 Mill Lane\n:::\n\n\
    ::: {custom-style=\"recipient\"}\nMarc\n:::\n\n::: {custom-style=\"place-date\"}\nBergen, 3 May\n:::\n\n\
    Hello,\n\nGoodbye,\n\n\
    ::: {custom-style=\"signature\"}\nAna Lopes\n:::\n\n::: {custom-style=\"enclosures\"}\na plan\n:::\n";

/// The lines of the page, each with how far it starts from the left edge, in points.
fn lines(language: &str) -> Vec<(String, i64)> {
    let document = read(&LETTER.replace("LANGUAGE", language), &[].into()).expect("a letter");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.compiled.page_count(), 1);
    let text = done.compiled.page_text(0).expect("a page").replace('\u{a0}', " ");
    let geometry = decker_typeset::Geometry::read(&done.compiled, &done.written);
    let mut left: Vec<(String, i64)> = Vec::new();
    for block in document.blocks() {
        let position = decker_doc::Position::body(block.id, 0);
        let spot = geometry.caret(&position).expect("every part is on the page");
        #[allow(clippy::cast_possible_truncation)]
        left.push((block.kind.text(&decker_doc::Part::Body).expect("words").to_plain(), spot.x.round() as i64));
    }
    left.push((text, 0));
    left
}

#[test]
fn a_letter_has_its_subject_under_the_date_and_no_title_block() {
    let found = lines("en");
    let (text, _) = found.last().expect("the page");
    let order =
        ["Ana", "12 Mill Lane", "Marc", "Bergen, 3 May", "Subject: The tank", "Hello,", "Goodbye,", "Ana Lopes"];
    let printed: Vec<&str> = text.lines().collect();
    assert_eq!(printed[..order.len()], order, "{text}");
    assert_eq!(printed[order.len()..], ["Enclosures: a plan"], "the author is not printed, nor a page number");
    // In English all of it starts at the left.
    let margin = found[0].1;
    assert!(found[..6].iter().all(|(_, left)| *left == margin), "{found:?}");
}

#[test]
fn a_french_letter_has_the_recipient_the_date_and_the_signature_on_the_right() {
    let found = lines("fr");
    let (text, _) = found.last().expect("the page");
    assert!(text.contains("Objet : The tank") && text.contains("Pièces jointes : a plan"), "{text}");
    let margin = found[0].1;
    let right: Vec<&str> =
        found[..7].iter().filter(|(_, left)| *left > margin + 200).map(|(part, _)| &**part).collect();
    assert_eq!(right, ["Marc", "Bergen, 3 May", "Ana Lopes"], "{found:?}");
}

#[test]
fn the_parts_of_a_letter_are_ordinary_styles_in_another_layout() {
    let text = LETTER.replace("LANGUAGE", "fr").replace("base = \"Letter\"\n", "base = \"A4 article\"\n");
    let document = read(&text, &[].into()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    let page = done.compiled.page_text(0).expect("a page");
    assert!(page.starts_with("The tank") && !page.contains("Objet"), "{page}");
}
