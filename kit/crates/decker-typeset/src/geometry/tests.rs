//! Tests of the geometry: documents are typeset and their places are read back.

use std::collections::BTreeSet;
use std::path::Path;

use decker_corpus::long::{Filling, Long};
use decker_doc::{BlockId, BlockKind, Document, Heading, Paragraph, Part, Position};
use decker_text::{Inline, Text};

use super::read::{holding, outer};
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

#[test]
fn the_caret_of_an_empty_caption_is_not_on_the_heading_above_its_table() {
    let mut document = Document::new();
    let title = Heading { text: Text::plain("A long heading over the table"), ..Heading::default() };
    let heading = document.push(BlockKind::Heading(title));
    let table = document.push(BlockKind::Table(decker_doc::Table::new(2, 2)));
    let geometry = geometry(&document);
    let caret = geometry.caret(&Position { block: table, part: Part::Caption, offset: 0 }).unwrap();
    let (heading, table) = (geometry.block(heading).unwrap().boxes[0], geometry.block(table).unwrap().boxes[0]);
    assert!(heading.right > f64::midpoint(table.left, table.right), "the heading is over the middle of the table");
    let beside = caret.x > table.right + 40.0 && caret.top >= table.top - 0.01;
    assert!(caret.top > heading.bottom - 2.5 || beside, "{caret:?} {heading:?} {table:?}");
}

#[test]
fn the_box_of_a_formula_holds_what_a_notation_prints_in_it() {
    let place = |source: &str| {
        let mut document = Document::new();
        let equation =
            decker_doc::Equation { source: source.to_string(), numbered: false, ..decker_doc::Equation::default() };
        let id = document.push(BlockKind::Equation(equation));
        let options = Options { notations: Some("#let wave = $H(t)$\n".to_string()), ..Options::default() };
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &options).unwrap();
        Geometry::read(&typeset.compiled, &typeset.written).block(id).map(|block| block.boxes[0])
    };
    let width = |source: &str| place(source).map(|spot| spot.right - spot.left);
    let (named, written) = (width("wave = 2 a").unwrap(), width("H(t) = 2 a").unwrap());
    assert!((named - written).abs() < 0.5, "{named} {written}");
    assert!(width("wave").unwrap() > 10.0, "a notation alone has its box");
}

#[test]
fn the_cells_of_a_table_are_side_by_side_and_hold_what_is_in_them() {
    let mut table = decker_doc::Table::new(3, 3);
    table.rows[0][0] = Text::plain("A name");
    table.rows[1][2] = Text::plain("deep water");
    table.columns[2].align = decker_doc::Align::Right;
    table.columns[1].align = decker_doc::Align::Center;
    let mut document = Document::new();
    let id = document.push(BlockKind::Table(table));
    let geometry = geometry(&document);
    let cells = geometry.cells(&document, id);
    assert_eq!(cells.len(), 9);
    assert_eq!(cells.iter().filter(|cell| cell.header).count(), 3);
    assert_eq!(cells.iter().filter(|cell| !cell.empty).count(), 2);
    let table = geometry.block(id).unwrap().boxes[0];
    for (rank, cell) in cells.iter().enumerate() {
        let (row, column) = (rank / 3, rank % 3);
        let at = Position { block: id, part: Part::Cell { row, column }, offset: 0 };
        let caret = geometry.caret(&at).unwrap();
        assert!(cell.place.left < caret.x && caret.x < cell.place.right, "{row} {column}: {cell:?} {caret:?}");
        assert!(cell.place.top < caret.top + 1.0 && caret.bottom < cell.place.bottom + 1.0, "{row} {column}: {cell:?}");
        if column > 0 {
            assert!((cells[rank - 1].place.right - cell.place.left).abs() < 1e-9);
        }
    }
    // Around what is in them, at the left of the first and at the right of the last, set against that side.
    let around = 0.7 * 11.0;
    assert!((cells[0].place.left - (table.left - around)).abs() < 0.5, "{:?} {table:?}", cells[0]);
    assert!((cells[8].place.right - (table.right + around)).abs() < 0.5, "{:?} {table:?}", cells[8]);
}

/// Every document there is to try: the samples, the texts of the corpus, and one of the
/// benchmark of each kind.
pub(crate) fn all_documents() -> Vec<(String, Document)> {
    let read = |text: &str| decker_doc::format::read(text, &BTreeSet::new()).ok();
    let mut found = Vec::new();
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples");
    let mut folders = vec![samples, decker_corpus::corpus_root()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.display().to_string();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".md") {
                found.extend(read(&std::fs::read_to_string(&path).unwrap()).map(|document| (name, document)));
            } else if name.ends_with(".case") {
                let parts = decker_corpus::Case::read(&path).unwrap().parts;
                found.extend(parts.iter().filter_map(|part| Some((name.clone(), read(&part.text)?))));
            }
        }
    }
    for (name, filling) in Filling::ALL {
        found.extend(read(&Long { filling, pages: 10 }.document()).map(|document| (name.to_string(), document)));
    }
    found
}

/// A glyph finds the text it is in by going from a stretch of the source to the one around it.
/// The answer is the one found by looking at every stretch, at every place where it can change.
#[test]
fn the_stretches_around_a_place_are_those_a_look_at_all_of_them_finds() {
    let (mut places, mut documents) = (0, 0);
    for (name, document) in all_documents() {
        let written = crate::write(&document, &Options::default());
        let atoms = written.placed.iter().filter(|placed| placed.atom).map(|placed| placed.source.clone()).collect();
        let blocks = written.blocks.iter().map(|(range, _)| range.clone()).collect();
        for ranges in [atoms, blocks] {
            let ranges: Vec<std::ops::Range<usize>> = ranges;
            let around = outer(ranges.iter());
            for at in ranges.iter().flat_map(|range| [range.start, range.end, range.start + 1, range.end - 1]) {
                let last = ranges.partition_point(|range| range.start <= at).checked_sub(1);
                let quick: Vec<usize> = holding(at, last, &around, |rank| &ranges[rank]).collect();
                let slow = (0..ranges.len()).rev().filter(|rank| ranges[*rank].contains(&at));
                assert_eq!(quick, slow.collect::<Vec<_>>(), "place {at} of {name}");
                places += 1;
            }
        }
        documents += 1;
    }
    assert!(documents > 30 && places > 10_000, "{documents} documents, {places} places");
}
