//! Typing on the slide: the caret in the text of an element, moved by keys and the
//! mouse, as decker Stage sends them, without the thread.

use std::path::Path;

use decker_session::{create_presentation, Key, LibraryKind, Offered, OpenPresentation, Settings, SlideInput};
use decker_slides::edit::{Command, NewElement, NewSlide, Position, Selection};
use decker_slides::{Container, ElementId, Part, Rect, ShapeKind, SlideId};
use decker_text::{InlineKind, Math, StyleChange};
use decker_typeset::Engine;

/// A folder with a new presentation in it ("Tides", theme "Ocean"), removed when the
/// value is dropped.
fn folder() -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    create_presentation(place.path(), "Tides", "Ocean").expect("the presentation is made");
    place
}

/// Opens the presentation of a folder and typesets it.
fn open(place: &Path) -> OpenPresentation {
    let (mut open, _) = OpenPresentation::open(place, "Ana").expect("the presentation opens");
    open.refresh(&Engine::new());
    open
}

/// The first slide and its title.
fn title(open: &OpenPresentation) -> (SlideId, ElementId) {
    let slide = &open.presentation().slides()[0];
    (slide.id, slide.elements[0].id)
}

/// A key without Shift or the key of words.
fn key(open: &mut OpenPresentation, key: Key) -> bool {
    open.input(SlideInput::Key { key, extend: false, word: false }).expect("the key is taken")
}

/// The text of the paragraphs of the title.
fn paragraphs(open: &OpenPresentation) -> Vec<String> {
    let (_, id) = title(open);
    let kind = &open.presentation().element(id).expect("the title").kind;
    kind.parts().iter().map(|part| kind.text(part).map(|text| text.to_plain()).unwrap_or_default()).collect()
}

/// Where the caret is drawn now, after the pages are typeset again: a point a click there
/// would be at.
fn caret_point(open: &mut OpenPresentation) -> (f64, f64) {
    let shown = open.shown();
    let caret = shown.text.and_then(|text| text.caret).expect("a caret");
    (caret.x + 0.1, f64::midpoint(caret.top, caret.bottom))
}

#[test]
fn letters_are_typed_at_the_caret_which_the_arrows_move() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    assert!(open.input(SlideInput::Type("!".into())).unwrap());
    assert_eq!(paragraphs(&open), ["Tides!"]);
    for _ in 0..3 {
        key(&mut open, Key::Left);
    }
    open.input(SlideInput::Type("-".into())).unwrap();
    assert_eq!(paragraphs(&open), ["Tid-es!"]);
    // Home and End go to the ends of the line, read from the page.
    open.refresh(&Engine::new());
    key(&mut open, Key::LineStart);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 0)));
    key(&mut open, Key::LineEnd);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 7)));
    // Backspace takes the letter before, Delete the one after.
    key(&mut open, Key::Backspace);
    assert_eq!(paragraphs(&open), ["Tid-es"]);
    key(&mut open, Key::DocumentStart);
    key(&mut open, Key::Delete);
    assert_eq!(paragraphs(&open), ["id-es"]);
}

#[test]
fn enter_splits_a_paragraph_backspace_joins_it_and_the_arrows_cross_between() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 3)));
    assert!(key(&mut open, Key::Enter));
    assert_eq!(paragraphs(&open), ["Tid", "es"]);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 1, 0)));
    // Left at the start of a paragraph goes to the end of the one before.
    key(&mut open, Key::Left);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 3)));
    // Down goes to the line below, on the page.
    open.refresh(&Engine::new());
    key(&mut open, Key::Down);
    assert_eq!(open.selection().element_ids(), [id]);
    let Selection::Text { to, .. } = open.selection().clone() else { panic!("a caret") };
    assert_eq!(to.part, Part::Paragraph(1));
    key(&mut open, Key::Down);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 1, 2)), "past the last line: its end");
    key(&mut open, Key::LineStart);
    assert!(key(&mut open, Key::Backspace));
    assert_eq!(paragraphs(&open), ["Tides"]);
    // Backspace at the start of the first paragraph does nothing, and says nothing.
    key(&mut open, Key::DocumentStart);
    assert!(!key(&mut open, Key::Backspace));
}

#[test]
fn shift_extends_by_words_and_select_all_takes_the_whole_box() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    open.input(SlideInput::Type(" rise high".into())).unwrap();
    open.input(SlideInput::Key { key: Key::Left, extend: true, word: true }).unwrap();
    let from = Position::paragraph(id, 0, 15);
    assert_eq!(open.selection(), &Selection::Text { from: from.clone(), to: Position::paragraph(id, 0, 11) });
    // Without Shift, the left arrow goes to the start of what was selected.
    key(&mut open, Key::Left);
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 11)));
    open.input(SlideInput::SelectAll).unwrap();
    assert_eq!(
        open.selection(),
        &Selection::Text { from: Position::paragraph(id, 0, 0), to: Position::paragraph(id, 0, 15) }
    );
    // Typing over a selection replaces it.
    open.input(SlideInput::Type("Waves".into())).unwrap();
    assert_eq!(paragraphs(&open), ["Waves"]);
}

#[test]
fn a_click_places_the_caret_a_double_click_selects_a_word_and_it_is_made_bold() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    open.input(SlideInput::Type(" rise".into())).unwrap();
    open.refresh(&Engine::new());
    // Where the caret is drawn after "Ti", a click puts it again.
    open.select(&Selection::caret(Position::paragraph(id, 0, 2)));
    let (x, y) = caret_point(&mut open);
    open.select(&Selection::on(Container::Slide(title(&open).0)));
    open.input(SlideInput::Click { x, y, extend: false, count: 1 }).unwrap();
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 2)));
    // A double click there selects the word, which is shown as boxes.
    open.input(SlideInput::Click { x, y, extend: false, count: 2 }).unwrap();
    let word = Selection::Text { from: Position::paragraph(id, 0, 0), to: Position::paragraph(id, 0, 5) };
    assert_eq!(open.selection(), &word);
    assert_eq!(open.shown().text.expect("text").boxes.len(), 1);
    open.run(Command::Restyle(StyleChange::Bold(true))).unwrap();
    open.refresh(&Engine::new());
    assert!(open.shown().text.expect("text").style.bold, "the style of the selection is told");
    let text = open.presentation().element(id).unwrap().kind.text(&Part::Paragraph(0)).unwrap().clone();
    assert!(text.style_at(3).bold && !text.style_at(7).bold);
    // A click with Shift extends the selection; a drag too.
    open.select(&Selection::caret(Position::paragraph(id, 0, 9)));
    let end = caret_point(&mut open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 1)));
    open.input(SlideInput::Drag { x: end.0, y: end.1 }).unwrap();
    assert_eq!(
        open.selection(),
        &Selection::Text { from: Position::paragraph(id, 0, 1), to: Position::paragraph(id, 0, 9) }
    );
}

#[test]
fn a_rotated_box_is_typed_in_where_its_letters_are_drawn() {
    let place = folder();
    let mut open = open(place.path());
    let (slide, id) = title(&open);
    let mut attrs = open.presentation().element(id).unwrap().attrs.clone();
    attrs.rotation = 30.0;
    open.select(&Selection::elements(Container::Slide(slide), vec![id]));
    open.run(Command::ChangeAttrs(attrs.clone())).unwrap();
    open.refresh(&Engine::new());
    // The caret is told in the box's own directions; on the page it is rotated about
    // the center of the box.
    open.select(&Selection::caret(Position::paragraph(id, 0, 3)));
    let (x, y) = caret_point(&mut open);
    let rect = attrs.rect;
    let centre = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let (dx, dy) = (x - centre.0, y - centre.1);
    let (page_x, page_y) = (centre.0 + dx * cos - dy * sin, centre.1 + dx * sin + dy * cos);
    open.select(&Selection::elements(Container::Slide(slide), vec![id]));
    open.input(SlideInput::Click { x: page_x, y: page_y, extend: false, count: 1 }).unwrap();
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(id, 0, 3)));
    open.input(SlideInput::Type("-".into())).unwrap();
    assert_eq!(paragraphs(&open), ["Tid-es"]);
}

#[test]
fn a_double_click_on_a_picture_types_its_caption() {
    let place = folder();
    let mut open = open(place.path());
    let (slide, _) = title(&open);
    open.select(&Selection::on(Container::Slide(slide)));
    let rect = Rect { x: 100.0, y: 100.0, width: 200.0, height: 150.0 };
    let what = NewElement::Picture { source: "tank.png".into(), size: None };
    open.run(Command::InsertElement { what, rect: Some(rect) }).unwrap();
    let picture = open.selection().element_ids()[0];
    open.refresh(&Engine::new());
    open.input(SlideInput::Click { x: 200.0, y: 170.0, extend: false, count: 1 }).unwrap();
    let caret = Position { element: picture, part: Part::Caption, offset: 0 };
    assert_eq!(open.selection(), &Selection::caret(caret));
    open.input(SlideInput::Type("A tank".into())).unwrap();
    let caption = open.presentation().element(picture).unwrap().kind.text(&Part::Caption).unwrap().to_plain();
    assert_eq!(caption, "A tank");
}

#[test]
fn letters_typed_and_deleted_in_a_row_are_one_step_of_undo() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    open.input(SlideInput::Type(" r".into())).unwrap();
    open.input(SlideInput::Type("x".into())).unwrap();
    key(&mut open, Key::Backspace);
    open.input(SlideInput::Type("ise".into())).unwrap();
    assert_eq!(paragraphs(&open), ["Tides rise"]);
    assert!(open.undo().unwrap());
    assert_eq!(paragraphs(&open), ["Tides"]);
    assert!(open.redo().unwrap());
    assert_eq!(paragraphs(&open), ["Tides rise"]);
}

#[test]
fn a_style_set_at_a_bare_caret_is_taken_by_the_letters_typed_next() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    let revision = open.revision();
    open.run(Command::Restyle(StyleChange::Bold(true))).unwrap();
    open.run(Command::Restyle(StyleChange::Italic(true))).unwrap();
    // Nothing changed in the text, but the style is shown at the caret.
    assert_eq!(open.revision(), revision);
    let style = open.shown().text.expect("text").style;
    assert!(style.bold && style.italic);
    open.input(SlideInput::Type(" rise".into())).unwrap();
    let text = open.presentation().element(id).unwrap().kind.text(&Part::Paragraph(0)).unwrap().clone();
    assert!(!text.style_at(5).bold, "the letters before keep their style");
    assert!(text.style_at(10).bold && text.style_at(10).italic);
    // Once the caret moved elsewhere, the style set there is forgotten.
    open.select(&Selection::caret(Position::paragraph(id, 0, 2)));
    open.run(Command::Restyle(StyleChange::Bold(true))).unwrap();
    key(&mut open, Key::Right);
    open.input(SlideInput::Type("x".into())).unwrap();
    let text = open.presentation().element(id).unwrap().kind.text(&Part::Paragraph(0)).unwrap().clone();
    assert!(!text.style_at(4).bold);
}

#[test]
fn a_style_is_switched_off_at_the_caret_and_not_set_again_by_coming_back() {
    let place = folder();
    let mut open = open(place.path());
    let (slide, id) = title(&open);
    let bold = || Command::Restyle(StyleChange::Toggle(Box::new(StyleChange::Bold(true))));
    let letters = |open: &OpenPresentation| {
        let text = open.presentation().element(id).unwrap().kind.text(&Part::Paragraph(0)).unwrap().clone();
        (1..=text.len()).map(|at| if text.style_at(at).bold { 'b' } else { '.' }).collect::<String>()
    };
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    open.run(bold()).unwrap();
    open.input(SlideInput::Type("a".into())).unwrap();
    open.input(SlideInput::Type("b".into())).unwrap();
    open.run(bold()).unwrap();
    assert!(!open.shown().text.expect("text").style.bold);
    open.input(SlideInput::Type("c".into())).unwrap();
    assert_eq!(letters(&open), ".....bb.");
    // Set, left with an arrow, come back to: it is forgotten.
    open.run(bold()).unwrap();
    key(&mut open, Key::Left);
    key(&mut open, Key::Right);
    open.input(SlideInput::Type("d".into())).unwrap();
    assert_eq!(letters(&open), ".....bb..");
    // The whole box, bold in part, after its first letter: all bold, then all plain.
    open.select(&Selection::elements(Container::Slide(slide), vec![id]));
    open.run(bold()).unwrap();
    assert_eq!(letters(&open), "bbbbbbbbb");
    open.run(bold()).unwrap();
    assert_eq!(letters(&open), ".........");
}

/// The formula or the citation at the end of the title, as the window's panel gets it.
fn atom(open: &mut OpenPresentation) -> Option<InlineKind> {
    open.shown().text.and_then(|text| text.atom)
}

#[test]
fn a_formula_is_typed_between_dollars_and_edited_in_its_panel() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    for letter in " $x^2$".chars() {
        open.input(SlideInput::Type(letter.into())).unwrap();
    }
    open.input(SlideInput::Key { key: Key::Left, extend: true, word: false }).unwrap();
    assert_eq!(atom(&mut open), Some(InlineKind::Math(Math { source: "x^2".into() })));
    // Its panel changes it, and it stays selected.
    let edited = InlineKind::Math(Math { source: "x^3".into() });
    assert!(open.input(SlideInput::SetAtom(Box::new(edited.clone()))).unwrap());
    assert_eq!(atom(&mut open), Some(edited));
    // The formula is a step of its own: undoing it gives back what was typed.
    open.undo().unwrap();
    open.undo().unwrap();
    assert_eq!(paragraphs(&open), ["Tides $x^2$"]);
}

#[test]
fn an_entry_of_the_library_is_cited_on_a_slide_and_copied_beside_it() {
    let place = folder();
    let config = tempfile::tempdir().unwrap();
    let library = config.path().join("library.bib");
    std::fs::write(&library, "@book{knuth1984, title = {The TeXbook}, author = {Donald Knuth}, year = 1984}\n")
        .unwrap();
    Settings::at(Some(config.path().to_path_buf())).set_library(LibraryKind::Bibliography, Some(&library)).unwrap();
    let mut open = open(place.path());
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let (_, id) = title(&open);
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    open.input(SlideInput::Type("@knu".into())).unwrap();
    let offer = open.names().after_at("knu", 5).remove(0);
    assert_eq!(offer.kind, Offered::LibraryEntry);
    assert!(open.input(SlideInput::Complete { back: 4, offer }).unwrap());
    assert_eq!(open.presentation().meta.bibliography, ["references.bib"]);
    let copied = std::fs::read_to_string(place.path().join("references.bib")).unwrap();
    assert!(copied.contains("The TeXbook"), "{copied}");
    let said = open.refresh(&Engine::new()).diagnostics;
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(open.names().after_at("knu", 5)[0].kind, Offered::Entry, "it is now one of its own");
    open.undo().unwrap();
    assert_eq!(paragraphs(&open), ["Tides@knu"]);
}

#[test]
fn tab_goes_from_the_title_to_the_next_place_and_types_a_wide_space_after_the_last() {
    let place = folder();
    let mut open = open(place.path());
    let (slide, id) = title(&open);
    let next = open.presentation().slide(slide).unwrap().elements[1].id;
    open.select(&Selection::caret(Position::paragraph(id, 0, 5)));
    assert!(!key(&mut open, Key::Tab), "nothing is typed");
    open.input(SlideInput::Type("Ana Lopes".into())).unwrap();
    assert!(key(&mut open, Key::Tab), "the last place: a wide space");
    let kind = &open.presentation().element(next).unwrap().kind;
    assert_eq!(kind.text(&kind.parts()[0]).unwrap().to_plain(), "Ana Lopes\u{2003}");
    // Back to the title, whose text is selected: typing replaces it.
    open.input(SlideInput::Key { key: Key::Tab, extend: true, word: false }).unwrap();
    open.input(SlideInput::Type("Waves".into())).unwrap();
    assert_eq!(paragraphs(&open), ["Waves"]);
}

#[test]
fn a_new_section_takes_the_name_typed_as_its_title() {
    let place = folder();
    let mut open = open(place.path());
    open.run(Command::AddPresetSlide { layout: None, what: NewSlide::Section("New section".into()) }).unwrap();
    for letter in ["R", "e", "s"] {
        open.input(SlideInput::Type(letter.into())).unwrap();
    }
    let section = |open: &OpenPresentation| open.presentation().slides()[1].attrs.section.clone();
    assert_eq!(section(&open).as_deref(), Some("Res"));
    // The letters and the name are one step of undo.
    open.undo().unwrap();
    assert_eq!(section(&open).as_deref(), Some("New section"));
}

#[test]
fn a_new_presentation_is_called_as_the_title_typed_on_its_first_slide() {
    let place = folder();
    let mut open = open(place.path());
    let (_, id) = title(&open);
    let called = |open: &OpenPresentation| open.presentation().meta.title.to_plain();
    // The whole title is selected, as it is when the presentation is made, and typed over.
    let whole = Selection::Text { from: Position::paragraph(id, 0, 0), to: Position::paragraph(id, 0, 5) };
    open.select(&whole);
    for letter in ["D", "e", "e", "p", " ", "water"] {
        open.input(SlideInput::Type(letter.into())).unwrap();
    }
    assert_eq!(called(&open), "Deep water");
    for _ in 0..10 {
        key(&mut open, Key::Backspace);
    }
    assert_eq!(called(&open), "", "an empty title is still the same as the slide's");
    open.input(SlideInput::Type("Deep water".into())).unwrap();
    // Taken away and typed again: still the same thing.
    open.undo().unwrap();
    assert_eq!((called(&open).as_str(), paragraphs(&open)), ("Tides", vec!["Tides".to_string()]));
    open.redo().unwrap();
    assert_eq!(called(&open), "Deep water");
    // Another title given in the panel is the person's: the slide no longer changes it.
    let mut meta = open.presentation().meta.clone();
    meta.title = decker_text::Text::plain("Group meeting");
    open.run(Command::SetMetadata(Box::new(meta))).unwrap();
    open.input(SlideInput::Type("s".into())).unwrap();
    assert_eq!((called(&open).as_str(), paragraphs(&open)), ("Group meeting", vec!["Deep waters".to_string()]));
}

/// The first slide with a new shape, selected.
fn with_shape(open: &mut OpenPresentation, kind: ShapeKind) -> ElementId {
    let (slide, _) = title(open);
    open.select(&Selection::on(Container::Slide(slide)));
    open.run(Command::InsertElement { what: NewElement::Shape(kind), rect: None }).expect("the shape is made");
    open.refresh(&Engine::new());
    open.presentation().slides()[0].elements.last().expect("the shape").id
}

#[test]
fn a_shape_just_drawn_takes_words_in_its_middle() {
    let place = folder();
    let mut open = open(place.path());
    let shape = with_shape(&mut open, ShapeKind::Rectangle);
    // Where the caret is before there is a letter: in the middle of the shape.
    open.select(&Selection::caret(Position::paragraph(shape, 0, 0)));
    let rect = open.presentation().element(shape).unwrap().attrs.rect;
    let caret = open.shown().text.and_then(|text| text.caret).expect("a caret");
    assert!((caret.x - rect.x - rect.width / 2.0).abs() < 0.01, "{caret:?} in {rect:?}");
    // The caret drawn once there is a letter is there too.
    assert!(open.input(SlideInput::Type("I".into())).unwrap());
    open.refresh(&Engine::new());
    let after = open.shown().text.and_then(|text| text.caret).expect("a caret");
    assert!((after.x - caret.x).abs() < 10.0 && (after.top - caret.top).abs() < 15.0, "{after:?} after {caret:?}");
    open.undo().unwrap();

    // A double click finds it as well.
    let (x, y) = (rect.x + 20.0, rect.y + 20.0);
    open.input(SlideInput::Click { x, y, extend: false, count: 2 }).unwrap();
    assert_eq!(open.shown().selection, Selection::caret(Position::paragraph(shape, 0, 0)));
}

#[test]
fn a_line_takes_no_words() {
    let place = folder();
    let mut open = open(place.path());
    let line = with_shape(&mut open, ShapeKind::Arrow);
    open.select(&Selection::caret(Position::paragraph(line, 0, 0)));
    assert!(matches!(open.shown().selection, Selection::Elements { .. }));
}
