//! Tests of the geometry: documents are typeset and their places are read back.

use decker_doc::{BlockId, BlockKind, Document, Heading, Paragraph, Part, Position};
use decker_text::{Inline, Text};

use super::Geometry;
use crate::{typeset, Engine, Files, Options};

/// Typesets a document and reads where everything is.
fn geometry(document: &Document) -> Geometry {
    let typeset = typeset(&Engine::new(), document, &Files::none(), &Options::default()).unwrap();
    Geometry::read(&typeset.compiled, &typeset.written)
}

/// A document of paragraphs, and their ids.
fn paragraphs(texts: &[&str]) -> (Document, Vec<BlockId>) {
    let mut document = Document::new();
    let ids = texts.iter().map(|text| document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(text) })));
    let ids = ids.collect();
    (document, ids)
}

#[test]
fn every_character_has_its_place_from_left_to_right() {
    let (document, ids) = paragraphs(&["Deep *water* é."]);
    let geometry = geometry(&document);
    let text = &geometry.texts()[0];
    assert_eq!((text.block, text.spots.len()), (ids[0], 15));
    let lefts: Vec<f64> = text.spots.iter().map(|spot| spot.unwrap().left).collect();
    assert!(lefts.windows(2).all(|pair| pair[0] < pair[1]), "{lefts:?}");
    // The caret after the last character is at its right.
    let end = geometry.caret(&Position::body(ids[0], 15)).unwrap();
    assert!((end.x - text.spots[14].unwrap().right).abs() < 1e-9);
    assert!(end.bottom > end.top);
}

#[test]
fn a_click_finds_the_place_and_the_caret_goes_back_to_it() {
    let (document, ids) = paragraphs(&["First paragraph.", "Second paragraph."]);
    let geometry = geometry(&document);
    for (block, offset) in [(ids[0], 0), (ids[0], 7), (ids[1], 3), (ids[1], 17)] {
        let position = Position::body(block, offset);
        let caret = geometry.caret(&position).unwrap();
        let found = geometry.hit(caret.page, caret.x + 0.01, f64::midpoint(caret.top, caret.bottom)).unwrap();
        assert_eq!(found, position);
    }
    // A click far to the right of a line is at its end; far below the text, in the last line.
    assert_eq!(
        geometry.hit(0, 590.0, geometry.caret(&Position::body(ids[0], 0)).unwrap().top + 2.0).unwrap().offset,
        16
    );
    assert_eq!(geometry.hit(0, 0.0, 800.0).unwrap(), Position::body(ids[1], 0));
    assert!(geometry.hit(3, 10.0, 10.0).is_none());
}

#[test]
fn lines_have_ends_and_neighbours() {
    let long = "word ".repeat(60);
    let (document, ids) = paragraphs(&[&long, "After."]);
    let geometry = geometry(&document);
    let start = Position::body(ids[0], 0);
    let (first, last) = geometry.line(&start).unwrap();
    assert_eq!(first, 0);
    assert!(last > 40 && last < 200, "the first line ends at {last}");
    // Down from the first line is the second, at the same distance from the left.
    let x = geometry.caret(&start).unwrap().x;
    let below = geometry.vertical(&start, true, x).unwrap();
    assert_eq!(below.block, ids[0]);
    assert!(below.offset >= last - 1, "{below:?}");
    assert_eq!(geometry.vertical(&below, false, x).unwrap(), start);
    // Up from the first line there is nothing; down from the last paragraph neither.
    assert!(geometry.vertical(&start, false, x).is_none());
    let end = Position::body(ids[1], 2);
    assert!(geometry.vertical(&end, true, x).is_none());
    let above = geometry.vertical(&end, false, x).unwrap();
    assert_eq!(above.block, ids[0]);
}

#[test]
fn atoms_take_one_place_and_empty_blocks_have_a_caret() {
    let mut document = Document::new();
    let text = Text::from_inlines(vec![
        Inline::run("a", decker_text::CharStyle::default()),
        Inline::math("x^2 + y^2"),
        Inline::run("b", decker_text::CharStyle::default()),
    ]);
    let with_math = document.push(BlockKind::Paragraph(Paragraph { text }));
    let empty = document.push(BlockKind::Paragraph(Paragraph::default()));
    let heading = document.push(BlockKind::Heading(Heading { text: Text::plain("Title"), ..Heading::default() }));
    let geometry = geometry(&document);
    let spots = &geometry.texts()[0].spots;
    let (a, formula, b) = (spots[0].unwrap(), spots[1].unwrap(), spots[2].unwrap());
    assert!(formula.right - formula.left > 3.0 * (a.right - a.left), "the formula is one wide place");
    assert!(a.right <= formula.left + 0.01 && formula.right <= b.left + 0.01);
    assert!(geometry.block(with_math).is_some());
    // The empty paragraph draws nothing; its caret stands at its anchor, between the
    // paragraph above and the heading below, and a click there finds it.
    let caret = geometry.caret(&Position::body(empty, 0)).unwrap();
    assert!(caret.bottom - caret.top > 4.0, "{caret:?}");
    assert!(caret.top > a.bottom - 0.01);
    assert_eq!(geometry.hit(0, caret.x + 30.0, f64::midpoint(caret.top, caret.bottom)), Some(Position::body(empty, 0)));
    assert!(geometry.block(empty).is_some());
    // The number of a heading is not part of its text.
    let title = geometry.caret(&Position { block: heading, part: Part::Body, offset: 0 }).unwrap();
    assert!(title.x > geometry.block(heading).unwrap().boxes[0].left - 0.01);
}

#[test]
fn a_stretch_over_two_lines_has_two_boxes() {
    let long = "Waves of small amplitude travel at a speed that depends on the depth alone. ".repeat(3);
    let (document, ids) = paragraphs(&[&long, "Short."]);
    let geometry = geometry(&document);
    let boxes = geometry.stretch(ids[0], &Part::Body, 0, long.chars().count());
    assert!(boxes.len() >= 2, "{boxes:?}");
    assert!(boxes.windows(2).all(|pair| pair[0].bottom <= pair[1].top + 1.0), "one under the other");
    assert_eq!(geometry.stretch(ids[1], &Part::Body, 0, 5).len(), 1);
    assert!(geometry.stretch(ids[1], &Part::Body, 2, 2).is_empty());
}

#[test]
fn a_point_is_in_the_block_drawn_there_and_a_margin_in_none() {
    let (document, ids) = paragraphs(&["First paragraph.", "Second paragraph."]);
    let geometry = geometry(&document);
    let second = geometry.caret(&Position::body(ids[1], 3)).unwrap();
    let inside = f64::midpoint(second.top, second.bottom);
    assert_eq!(geometry.block_at(0, second.x, inside), Some(ids[1]));
    assert_eq!(geometry.block_at(0, 1.0, 1.0), None);
}

#[test]
fn the_caret_of_an_empty_caption_is_where_the_caption_will_be() {
    let mut document = Document::new();
    let table = document.push(BlockKind::Table(decker_doc::Table::new(2, 2)));
    let geometry = geometry(&document);
    let caret = geometry.caret(&Position { block: table, part: Part::Caption, offset: 0 }).unwrap();
    let place = geometry.block(table).unwrap().boxes[0];
    assert!(caret.bottom <= place.top + 0.01, "above the table: {caret:?} {place:?}");
    assert!(caret.x > place.left && caret.x < place.right);
}
