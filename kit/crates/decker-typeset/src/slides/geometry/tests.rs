//! Tests of where the letters of a slide are: slides are typeset and their places read
//! back.

use decker_doc::Table;
use decker_slides::edit::Position;
use decker_slides::{
    Container, ElementAttrs, ElementId, ElementKind, Group, Paragraph, Part, Point, Presentation, Rect, SlideAttrs,
    SlideId, TableBox, TextBody, TextBox,
};
use decker_text::{CharStyle, Inline, Text};

use super::{geometry, ElementGeometry, SlideGeometry};
use crate::slides::{frames, typeset, Options};
use crate::{Engine, Files};

/// The rectangle the tests place their element in.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 200.0);

/// A presentation of one slide holding one element rotated by `rotation`.
fn one(kind: ElementKind, rotation: f64) -> (Presentation, SlideId, ElementId) {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let attrs = ElementAttrs { rect: RECT, rotation, ..ElementAttrs::default() };
    let id = presentation.push_element(&Container::Slide(slide), attrs, kind).unwrap();
    (presentation, slide, id)
}

/// A text box of paragraphs.
fn text_box(lines: &[&str]) -> ElementKind {
    ElementKind::Text(TextBox { body: TextBody::plain(lines), ..TextBox::default() })
}

/// Typesets a presentation and reads the letters of a slide.
fn letters(presentation: &Presentation, slide: SlideId) -> SlideGeometry {
    let typeset = typeset(&Engine::new(), presentation, &Files::none(), &Options::default()).unwrap();
    geometry(&typeset, slide)
}

/// The middle of the caret at a place: a point a click there would be at.
fn at_caret(element: &ElementGeometry, at: &Position) -> Point {
    let caret = element.caret(at).unwrap();
    Point { x: caret.x + 0.1, y: f64::midpoint(caret.top, caret.bottom) }
}

#[test]
fn every_letter_of_a_box_has_its_place_and_a_click_finds_it_again() {
    let (presentation, slide, id) = one(text_box(&["Deep water", "rises"]), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    assert_eq!(element.parts(), [Part::Paragraph(0), Part::Paragraph(1)]);
    let lefts: Vec<f64> = (0..10).map(|offset| element.caret(&Position::paragraph(id, 0, offset)).unwrap().x).collect();
    assert!(lefts.windows(2).all(|pair| pair[0] < pair[1]), "{lefts:?}");
    assert!(lefts[0] > RECT.x && lefts[0] < RECT.x + 20.0, "inside the box, after its inset: {lefts:?}");
    for at in [Position::paragraph(id, 0, 0), Position::paragraph(id, 0, 4), Position::paragraph(id, 1, 5)] {
        assert_eq!(element.hit(at_caret(element, &at)), Some(at.clone()));
    }
    // The second paragraph is under the first.
    let first = element.caret(&Position::paragraph(id, 0, 0)).unwrap();
    let second = element.caret(&Position::paragraph(id, 1, 0)).unwrap();
    assert!(second.top >= first.bottom - 0.5);
    // A stretch over one line is one box.
    assert_eq!(element.stretch(&Part::Paragraph(0), 0, 10).len(), 1);
}

#[test]
fn the_arrows_go_between_the_lines_of_a_box_and_stop_at_its_edges() {
    let (presentation, slide, id) = one(text_box(&["Deep water", "rises"]), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    let start = Position::paragraph(id, 0, 2);
    let x = element.caret(&start).unwrap().x;
    let below = element.vertical(&start, true, x).unwrap();
    assert_eq!(below.part, Part::Paragraph(1));
    assert_eq!(element.vertical(&below, false, x), Some(start.clone()));
    assert_eq!(element.vertical(&start, false, x), None, "nothing above the first line");
    assert_eq!(element.vertical(&below, true, x), None, "nothing below the last line");
    assert_eq!(element.line(&start), Some((0, 10)));
}

#[test]
fn a_rotated_box_has_its_letters_where_they_would_be_were_it_not_rotated() {
    let lines = ["Waves break on the shore"];
    let (straight, slide, id) = one(text_box(&lines), 0.0);
    let (rotated, rotated_slide, rotated_id) = one(text_box(&lines), 30.0);
    let (found, found_rotated) = (letters(&straight, slide), letters(&rotated, rotated_slide));
    let (element, element_rotated) = (found.element(id).unwrap(), found_rotated.element(rotated_id).unwrap());
    for offset in [0, 5, 24] {
        let one = element.caret(&Position::paragraph(id, 0, offset)).unwrap();
        let other = element_rotated.caret(&Position::paragraph(rotated_id, 0, offset)).unwrap();
        assert!((one.x - other.x).abs() < 0.01 && (one.top - other.top).abs() < 0.01, "{one:?} {other:?}");
    }
    // A click on the page is rotated back by the frame before it is looked up.
    let frame = frames(&rotated, rotated_slide, None)[0];
    let place = Position::paragraph(rotated_id, 0, 6);
    let own = at_caret(element_rotated, &place);
    let centre = Point { x: RECT.x + RECT.width / 2.0, y: RECT.y + RECT.height / 2.0 };
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let (dx, dy) = (own.x - centre.x, own.y - centre.y);
    let on_page = Point { x: centre.x + dx * cos - dy * sin, y: centre.y + dx * sin + dy * cos };
    assert_eq!(element_rotated.hit(frame.unrotate(on_page)), Some(place));
}

#[test]
fn a_formula_is_one_place() {
    let text = Text::from_inlines(vec![
        Inline::run("a ", CharStyle::default()),
        Inline::math("x^2"),
        Inline::run(" b", CharStyle::default()),
    ]);
    let body = TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() };
    let (presentation, slide, id) = one(ElementKind::Text(TextBox { body, ..TextBox::default() }), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    let carets: Vec<f64> =
        (0..=5).map(|offset| element.caret(&Position::paragraph(id, 0, offset)).unwrap().x).collect();
    assert!(carets.windows(2).all(|pair| pair[0] < pair[1]), "{carets:?}");
    // The formula is wider than a letter, and a click on its left part is before it.
    assert!(carets[3] - carets[2] > carets[1] - carets[0]);
    let caret = element.caret(&Position::paragraph(id, 0, 2)).unwrap();
    let left = Point { x: carets[2] + 0.25 * (carets[3] - carets[2]), y: f64::midpoint(caret.top, caret.bottom) };
    assert_eq!(element.hit(left).map(|at| at.offset), Some(2));
}

#[test]
fn each_cell_of_a_table_has_a_caret_even_when_empty() {
    let mut table = Table::new(2, 2);
    table.rows[0][0] = Text::plain("Depth");
    table.rows[1][1] = Text::plain("40 m");
    let (presentation, slide, id) = one(ElementKind::Table(TableBox { table, ..TableBox::default() }), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let at = Position { element: id, part: Part::Cell { row, column }, offset: 0 };
        assert!(element.caret(&at).is_some(), "cell {row} {column}");
        assert_eq!(element.hit(at_caret(element, &at)), Some(at.clone()));
    }
    let down =
        element.vertical(&Position { element: id, part: Part::Cell { row: 0, column: 0 }, offset: 2 }, true, 120.0);
    assert_eq!(down.map(|at| at.part), Some(Part::Cell { row: 1, column: 0 }));
}

#[test]
fn the_letters_of_an_element_inside_a_group_are_found() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let half = ElementAttrs { rect: Rect::new(0.5, 0.0, 0.5, 1.0), ..ElementAttrs::default() };
    let child = presentation.new_element(half, text_box(&["Inside"]));
    let child_id = child.id;
    let attrs = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Group(Group { elements: vec![child] }));
    let found = letters(&presentation, slide);
    let caret = found.element(child_id).unwrap().caret(&Position::paragraph(child_id, 0, 0)).unwrap();
    assert!(caret.x > RECT.x + RECT.width / 2.0, "in the right half of the group: {caret:?}");
}

#[test]
fn a_row_of_a_table_is_as_high_as_its_text_needs_and_the_others_share_the_rest() {
    // Where the text of the first column of each row stands, from the top of the table.
    let tops = |long: usize| {
        let mut table = decker_doc::Table::new(4, 2);
        table.rows.iter_mut().for_each(|row| row[0] = Text::plain("Depth"));
        table.rows[1][1] = Text::plain(&"deep water ".repeat(long));
        let (presentation, slide, id) = one(ElementKind::Table(TableBox { table, ..TableBox::default() }), 0.0);
        let found = letters(&presentation, slide);
        let element = found.element(id).unwrap();
        let top = |row| at_caret(element, &Position { element: id, part: Part::Cell { row, column: 0 }, offset: 0 }).y;
        [top(0), top(1), top(2), top(3)]
    };
    let gaps = |tops: [f64; 4]| [tops[1] - tops[0], tops[2] - tops[1], tops[3] - tops[2]];
    let short = gaps(tops(1));
    assert!((short[0] - short[1]).abs() < 0.5 && (short[1] - short[2]).abs() < 0.5, "alike: {short:?}");
    let long = tops(30);
    let [before, after, last] = gaps(long);
    assert!((before - after).abs() < 0.5, "the text is in the middle of the high row: {long:?}");
    assert!(before > short[0] && last < short[2], "{long:?} and {short:?}");
}

#[test]
fn a_row_has_the_height_it_is_given_unless_its_text_needs_more() {
    let tops = |heights: Vec<f64>, words: &str| {
        let mut table = Table::new(3, 1);
        table.rows.iter_mut().for_each(|row| row[0] = Text::plain("Depth"));
        table.rows[0][0] = Text::plain(words);
        let (presentation, slide, id) =
            one(ElementKind::Table(TableBox { table, heights, ..TableBox::default() }), 0.0);
        let found = letters(&presentation, slide);
        let element = found.element(id).unwrap();
        let top = |row| at_caret(element, &Position { element: id, part: Part::Cell { row, column: 0 }, offset: 0 }).y;
        [top(0), top(1), top(2)].map(|y| y - RECT.y)
    };
    // Rows of 40, 40 and 120 points: the middles are at 20, 60 and 140.
    let given = tops(vec![0.2, 0.2, 0.6], "Depth");
    assert!(given.iter().zip([20.0, 60.0, 140.0]).all(|(is, wanted)| (is - wanted).abs() < 2.0), "{given:?}");
    let long = tops(vec![0.2, 0.2, 0.6], &"deep water ".repeat(10));
    let (second, third) = (long[1], long[2]);
    // What is left is still shared one to three: 200 - first = 4 units, the middles 2 units apart.
    let unit = (third - second) / 2.0;
    assert!((third + 1.5 * unit - 200.0).abs() < 2.0 && unit < 40.0, "{long:?}");
}

#[test]
fn the_lines_of_a_point_in_a_cell_go_under_its_words() {
    let mut table = Table::new(1, 1);
    let point = |level, words: &str| Paragraph { bullet: Some(level), ..Paragraph::plain(words) };
    let points = vec![Paragraph::plain("Waves"), point(0, &"deep water ".repeat(12)), point(1, "wide"), point(0, "")];
    table.rows[0][0] = decker_slides::cell::joined(points);
    let text = table.rows[0][0].to_plain();
    let (presentation, slide, id) = one(ElementKind::Table(TableBox { table, ..TableBox::default() }), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    let place = |offset| Position { element: id, part: Part::Cell { row: 0, column: 0 }, offset };
    let at = |offset| element.caret(&place(offset)).unwrap();
    // "Waves" and its line break, then "• ".
    let (first, words) = (at(6), at(8));
    let under = (9..100).map(at).find(|caret| caret.top > words.top + 2.0).expect("a second line");
    assert!((under.x - words.x).abs() < 0.6 && words.x > first.x + 3.0, "{first:?} {words:?} {under:?}");
    let deeper = text.chars().position(|c| c == 'i').expect("wide");
    assert!(at(deeper).x > words.x + 8.0);
    for offset in [0, 6, 8, 40, deeper] {
        assert_eq!(element.hit(at_caret(element, &place(offset))), Some(place(offset)));
    }
}

#[test]
fn hebrew_goes_from_the_right_to_the_left() {
    // The first word is Hebrew: the paragraph starts at the right, with the English words where they are said.
    let words = "שלום Navier גלים";
    let mut box_ = TextBox { body: TextBody::plain(&[words, "Deep"]), ..TextBox::default() };
    box_.body.paragraphs[0].font = Some("Libertinus Serif".into());
    let mut left = box_.clone();
    let (presentation, slide, id) = one(ElementKind::Text(box_), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    let x = |offset| element.caret(&Position::paragraph(id, 0, offset)).unwrap().x;
    let right = RECT.x + RECT.width;
    assert!(x(0) > right - 20.0 && x(0) < right, "at the right of the box: {}", x(0));
    assert!((0..4).all(|offset| x(offset) > x(offset + 1)), "each letter is at the left of the one before");
    assert!(x(5) < x(4) && x(5) < x(10), "Navier is read from its left");
    assert!(x(12) < x(5) && x(16) < x(12), "and the rest is at its left");
    for offset in [0, 2, 7, 13] {
        let at = Position::paragraph(id, 0, offset);
        let caret = element.caret(&at).unwrap();
        // A little inside the letter that starts there.
        let inside = if offset == 7 { 0.3 } else { -0.3 };
        let point = Point { x: caret.x + inside, y: f64::midpoint(caret.top, caret.bottom) };
        assert_eq!(element.hit(point), Some(at));
    }
    // An alignment the paragraph has is kept.
    left.body.paragraphs[0].align = Some(decker_doc::Align::Left);
    let (presentation, slide, id) = one(ElementKind::Text(left), 0.0);
    let found = letters(&presentation, slide);
    let start = found.element(id).unwrap().caret(&Position::paragraph(id, 0, 0)).unwrap().x;
    assert!(start < RECT.x + 200.0 && start > RECT.x + 40.0, "{start}");
}

#[test]
fn a_paragraph_may_say_which_way_it_goes() {
    // "The equations of Navier", in Arabic, started by the name: the file says the way, not the first letter.
    let mut body = TextBody::plain(&["Navier معادلات", "Navier معادلات"]);
    body.paragraphs[0].rtl = Some(true);
    let (presentation, slide, id) = one(ElementKind::Text(TextBox { body, ..TextBox::default() }), 0.0);
    let found = letters(&presentation, slide);
    let element = found.element(id).unwrap();
    let x = |paragraph, offset| element.caret(&Position::paragraph(id, paragraph, offset)).unwrap().x;
    assert!(x(0, 14) < x(0, 8) && x(0, 8) < x(0, 1), "the Arabic word is at the left of the name");
    assert!(x(0, 1) > RECT.x + RECT.width / 2.0, "at the right of the box");
    assert!(x(1, 1) < x(1, 8) && x(1, 1) < RECT.x + 50.0, "without a word of the file it starts at the left");
}

#[test]
fn a_table_may_start_at_the_right() {
    let mut table = Table::new(1, 2);
    table.rows[0] = vec![Text::plain("first"), Text::plain("ثان")];
    let boxed = TableBox { table, rtl: true, ..TableBox::default() };
    let (presentation, slide, id) = one(ElementKind::Table(boxed), 0.0);
    let found = letters(&presentation, slide);
    let x = |column, offset| {
        let part = Part::Cell { row: 0, column };
        found.element(id).unwrap().caret(&Position { element: id, part, offset }).unwrap().x
    };
    let middle = RECT.x + RECT.width / 2.0;
    assert!(x(0, 0) > middle && x(1, 0) < middle, "the first column is at the right");
    assert!(x(0, 0) < x(0, 1), "its text goes its own way");
    assert!(x(1, 0) > x(1, 1));
}
