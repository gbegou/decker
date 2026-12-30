//! Tests of the editor's commands: each does what it says on the selection it is given,
//! gives the selection after, and the transaction it gives back undoes it exactly.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::{Align, Crop, Merge, Table};
use decker_slides::edit::{
    Change, Clipboard, Command, EditError, Editor, FieldChange, Fielded, NewElement, ParagraphChange, Position,
    Selection, SlideChange, Stamp,
};
use decker_slides::{
    Container, ElementAttrs, ElementId, ElementKind, Formula, Group, Layout, Paragraph, Part, PathNode, PictureBox,
    Point, Presentation, Preset, Rect, Reveal, RevealBy, ShapeKind, Size, SlideAttrs, SlideId, Step, TableBox,
    TextBody, TextBox, Theme,
};
use decker_text::{Color, StyleChange, Text};
use serde_json::json;

/// The ids of the sample.
struct Ids {
    /// The two slides.
    slides: [SlideId; 2],
    /// A text box of two paragraphs, the second bulleted, on the first slide.
    text: ElementId,
    /// A table of two rows and two columns, on the first slide.
    table: ElementId,
    /// A group of two formulas, on the first slide.
    group: ElementId,
    /// The formulas inside the group.
    formulas: [ElementId; 2],
}

/// A presentation with a theme, a layout and two slides.
fn sample() -> (Presentation, Ids) {
    let mut presentation = Presentation::new();
    presentation.push_theme(Theme::standard("Ocean", Size::default()));
    let content = Layout { theme: Some("Ocean".into()), ..Layout::preset("Content", Preset::Content, Size::default()) };
    presentation.push_layout(content);
    let first = presentation.push_slide(SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() });
    let second = presentation.push_slide(SlideAttrs::default());
    let on = Container::Slide(first);
    let attrs = |x: f64| ElementAttrs { rect: Rect::new(x, x, 200.0, 100.0), ..ElementAttrs::default() };
    let paragraphs = vec![Paragraph::plain("Deep water"), Paragraph { bullet: Some(0), ..Paragraph::plain("Tides") }];
    let body = TextBody { paragraphs, ..TextBody::default() };
    let text = presentation.push_element(&on, attrs(0.0), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let table = ElementKind::Table(TableBox { table: Table::new(2, 2), ..TableBox::default() });
    let table = presentation.push_element(&on, attrs(300.0), table);
    let formula = |presentation: &mut Presentation, x: f64| {
        let attrs = ElementAttrs { rect: Rect::new(x, 0.0, 0.5, 1.0), ..ElementAttrs::default() };
        presentation.new_element(attrs, ElementKind::Formula(Formula::default()))
    };
    let (a, b) = (formula(&mut presentation, 0.0), formula(&mut presentation, 0.5));
    let formulas = [a.id, b.id];
    let group = presentation.push_element(&on, attrs(100.0), ElementKind::Group(Group { elements: vec![a, b] }));
    let ids = Ids {
        slides: [first, second],
        text: text.expect("the slide exists"),
        table: table.expect("the slide exists"),
        group: group.expect("the slide exists"),
        formulas,
    };
    (presentation, ids)
}

/// Runs a command on a copy of a presentation, checks that its undo gives the
/// presentation back and that what it did, done again, gives the same; gives the
/// presentation after and the change.
fn run(presentation: &Presentation, command: Command, selection: &Selection) -> (Presentation, Change) {
    let mut after = presentation.clone();
    let change = Editor::new(&mut after, Stamp::default()).run(command, selection).expect("the command applies");
    let mut undone = after.clone();
    let redo = undone.apply_all(change.undo.clone()).expect("its undo applies");
    assert_eq!(&undone, presentation, "undoing gives the presentation back");
    let mut redone = undone.clone();
    redone.apply_all(redo).expect("its redo applies");
    assert_eq!(redone, after, "redoing gives the presentation after");
    let mut again = presentation.clone();
    again.apply_all(change.done.clone()).expect("what was done applies again");
    assert_eq!(again, after, "what was done gives the presentation after");
    (after, change)
}

/// Runs a command that must fail, and checks that nothing changed.
fn refused(presentation: &Presentation, command: Command, selection: &Selection) -> EditError {
    let mut copy = presentation.clone();
    let error = Editor::new(&mut copy, Stamp::default()).run(command, selection).expect_err("the command is refused");
    assert_eq!(&copy, presentation, "a command refused changes nothing");
    error
}

/// The plain text of the paragraphs of an element, one per line.
fn plain(presentation: &Presentation, id: ElementId) -> String {
    let mut lines = Vec::new();
    let mut index = 0;
    while let Some(text) = presentation.element(id).expect("the element exists").kind.text(&Part::Paragraph(index)) {
        lines.push(text.to_plain());
        index += 1;
    }
    lines.join("|")
}

/// The paragraphs of a text box.
fn paragraphs(presentation: &Presentation, id: ElementId) -> Vec<Paragraph> {
    match &presentation.element(id).expect("the element exists").kind {
        ElementKind::Text(text_box) => text_box.body.paragraphs.clone(),
        _ => panic!("a text box"),
    }
}

/// A caret in a paragraph.
fn caret(element: ElementId, paragraph: usize, offset: usize) -> Selection {
    Selection::caret(Position::paragraph(element, paragraph, offset))
}

/// A stretch from one place to another of paragraphs.
fn stretch(element: ElementId, from: (usize, usize), to: (usize, usize)) -> Selection {
    Selection::Text { from: Position::paragraph(element, from.0, from.1), to: Position::paragraph(element, to.0, to.1) }
}

#[test]
fn elements_are_inserted_where_they_suit_and_selected() {
    let (presentation, ids) = sample();
    let shown = Selection::on(Container::Slide(ids.slides[0]));
    let (after, change) = run(&presentation, Command::InsertElement { what: NewElement::Text, rect: None }, &shown);
    let Selection::Text { from, .. } = &change.selection else { panic!("a new text box gets the caret") };
    assert_eq!(after.element(from.element).unwrap().attrs.rect, Rect::new(96.0, 206.55, 768.0, 81.0));
    // (a little above the middle of the slide, where the shape there would touch it)
    let table = NewElement::Table { rows: 3, columns: 2 };
    let (after, change) = run(&presentation, Command::InsertElement { what: table, rect: None }, &shown);
    let Selection::Text { from, .. } = &change.selection else { panic!("a new table gets the caret") };
    assert_eq!((&from.part, from.offset), (&Part::Cell { row: 0, column: 0 }, 0), "in its first cell");
    let ElementKind::Table(table) = &after.element(from.element).unwrap().kind else { panic!("a table") };
    assert_eq!((table.table.rows.len(), table.table.header_rows), (3, 1));
    assert!(table.table.rows.iter().flatten().all(|cell| cell.is_empty()), "there is nothing to delete first");
    let line = Command::InsertElement { what: NewElement::Shape(ShapeKind::Line), rect: None };
    let (after, change) = run(&presentation, line, &shown);
    let id = change.selection.element_ids()[0];
    assert_eq!(after.element(id).unwrap().attrs.rect.height, 0.0, "a line is flat");
    let placed = Rect::new(1.0, 2.0, 3.0, 4.0);
    let formula = Command::InsertElement { what: NewElement::Formula { source: "x".into() }, rect: Some(placed) };
    // Inside a group, a new element still goes on the slide.
    let in_group = Selection::elements(Container::Group(ids.group), vec![ids.formulas[0]]);
    let (after, change) = run(&presentation, formula, &in_group);
    let id = change.selection.element_ids()[0];
    assert_eq!(after.locate(id).map(|(container, _)| container), Some(Container::Slide(ids.slides[0])));
    assert_eq!(after.element(id).unwrap().attrs.rect, placed);
    let nothing = Command::InsertElement { what: NewElement::Outline, rect: None };
    assert!(matches!(refused(&presentation, nothing, &Selection::Nothing), EditError::Unfit(_)));
}

#[test]
fn typing_goes_at_the_caret_and_over_a_selection() {
    let (presentation, ids) = sample();
    let (after, change) = run(&presentation, Command::Insert(Text::plain(" cold")), &caret(ids.text, 0, 4));
    assert_eq!(plain(&after, ids.text), "Deep cold water|Tides");
    assert_eq!(change.selection, caret(ids.text, 0, 9));
    let (after, change) = run(&after, Command::Insert(Text::plain("Low")), &stretch(ids.text, (0, 0), (1, 0)));
    assert_eq!(plain(&after, ids.text), "LowTides", "the paragraphs selected across are joined");
    assert_eq!(change.selection, caret(ids.text, 0, 3));
    let cell = Position { element: ids.table, part: Part::Cell { row: 1, column: 0 }, offset: 0 };
    let (after, _) = run(&presentation, Command::Insert(Text::plain("4 m")), &Selection::caret(cell.clone()));
    assert_eq!(after.element(ids.table).unwrap().kind.text(&cell.part).unwrap().to_plain(), "4 m");
    // A text box with no paragraph gets one.
    let empty =
        Command::InsertElement { what: NewElement::Kind(Box::new(ElementKind::Text(TextBox::default()))), rect: None };
    let (after, change) = run(&presentation, empty, &Selection::on(Container::Slide(ids.slides[1])));
    let id = change.selection.element_ids()[0];
    let (after, _) = run(&after, Command::Insert(Text::plain("New")), &caret(id, 0, 0));
    assert_eq!(plain(&after, id), "New");
}

#[test]
fn enter_splits_a_paragraph_and_backspace_joins_it_again() {
    let (presentation, ids) = sample();
    let (after, change) = run(&presentation, Command::Split, &caret(ids.text, 1, 2));
    assert_eq!(plain(&after, ids.text), "Deep water|Ti|des");
    assert_eq!(paragraphs(&after, ids.text)[2].bullet, Some(0), "the new paragraph keeps the bullet");
    assert_eq!(change.selection, caret(ids.text, 2, 0));
    // Backspace at the start of a bulleted paragraph takes its bullet away first, then joins.
    let (after, change) = run(&after, Command::JoinBackward, &change.selection);
    assert_eq!((paragraphs(&after, ids.text)[2].bullet, change.selection.clone()), (None, caret(ids.text, 2, 0)));
    let (after, change) = run(&after, Command::JoinBackward, &change.selection);
    assert_eq!(plain(&after, ids.text), "Deep water|Tides");
    assert_eq!(change.selection, caret(ids.text, 1, 2));
    let (after, _) = run(&presentation, Command::JoinForward, &caret(ids.text, 0, 10));
    assert_eq!(plain(&after, ids.text), "Deep waterTides");
    assert_eq!(
        refused(&presentation, Command::JoinForward, &caret(ids.text, 1, 5)),
        EditError::NothingToJoin(ids.text)
    );
    // Enter in an empty bulleted paragraph leaves the list.
    let (emptied, _) = run(&presentation, Command::Delete, &stretch(ids.text, (1, 0), (1, 5)));
    let (after, change) = run(&emptied, Command::Split, &caret(ids.text, 1, 0));
    assert_eq!((paragraphs(&after, ids.text).len(), paragraphs(&after, ids.text)[1].bullet), (2, None));
    assert_eq!(change.selection, caret(ids.text, 1, 0));
    let cell = Selection::caret(Position { element: ids.table, part: Part::Caption, offset: 0 });
    assert_eq!(refused(&presentation, Command::Split, &cell), EditError::NotParagraph(Part::Caption));
}

#[test]
fn deleting_across_paragraphs_joins_them_and_a_caret_deletes_nothing() {
    let (presentation, ids) = sample();
    let (after, change) = run(&presentation, Command::Delete, &stretch(ids.text, (1, 2), (0, 5)));
    assert_eq!(plain(&after, ids.text), "Deep des");
    assert_eq!(change.selection, caret(ids.text, 0, 5));
    let (after, change) = run(&presentation, Command::Delete, &caret(ids.text, 0, 3));
    assert_eq!((after, change.done.operations.len()), (presentation, 0));
}

#[test]
fn styles_reach_the_text_selected_or_whole_elements() {
    let (presentation, ids) = sample();
    let bold = Command::Restyle(StyleChange::Bold(true));
    let (after, _) = run(&presentation, bold.clone(), &stretch(ids.text, (0, 5), (1, 2)));
    let texts = paragraphs(&after, ids.text);
    assert!(!texts[0].text.style_at(5).bold && texts[0].text.style_at(6).bold && texts[1].text.style_at(1).bold);
    assert!(!texts[1].text.style_at(3).bold);
    let chosen = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    let (after, _) = run(&presentation, bold, &chosen);
    assert!(paragraphs(&after, ids.text).iter().all(|paragraph| paragraph.text.style_at(1).bold));
    let centre = Command::FormatParagraphs(ParagraphChange::Align(Some(Align::Center)));
    let (after, _) = run(&presentation, centre.clone(), &caret(ids.text, 1, 0));
    let aligns: Vec<Option<Align>> = paragraphs(&after, ids.text).iter().map(|paragraph| paragraph.align).collect();
    assert_eq!(aligns, [None, Some(Align::Center)]);
    let (after, _) = run(&presentation, centre, &chosen);
    assert!(paragraphs(&after, ids.text).iter().all(|paragraph| paragraph.align == Some(Align::Center)));
    let (after, _) = run(&presentation, Command::Indent { deeper: true }, &chosen);
    let bullets: Vec<Option<u8>> = paragraphs(&after, ids.text).iter().map(|paragraph| paragraph.bullet).collect();
    assert_eq!(bullets, [None, Some(1)], "a paragraph without a bullet stays without");
}

#[test]
fn elements_are_nudged_rotated_duplicated_and_deleted() {
    let (presentation, ids) = sample();
    let slide = Container::Slide(ids.slides[0]);
    let both = Selection::elements(slide.clone(), vec![ids.text, ids.group]);
    let (after, _) = run(&presentation, Command::Nudge(Point { x: 10.0, y: -1.0 }), &both);
    assert_eq!(after.element(ids.group).unwrap().attrs.rect, Rect::new(110.0, 99.0, 200.0, 100.0));
    // Inside a group, a nudge in points is a fraction of the group.
    let inner = Selection::elements(Container::Group(ids.group), vec![ids.formulas[1]]);
    let (after, _) = run(&presentation, Command::Nudge(Point { x: 20.0, y: 0.0 }), &inner);
    assert_eq!(after.element(ids.formulas[1]).unwrap().attrs.rect.x, 0.6);
    let (after, _) = run(&presentation, Command::Rotate(45.0), &both);
    assert_eq!(after.element(ids.text).unwrap().attrs.rotation, 45.0);
    let (after, change) = run(&presentation, Command::Duplicate, &both);
    let copies = change.selection.element_ids();
    assert_eq!(copies.len(), 2);
    assert_eq!(after.element(copies[0]).unwrap().attrs.rect, Rect::new(20.0, 20.0, 200.0, 100.0));
    let ElementKind::Group(copy) = &after.element(copies[1]).unwrap().kind else { panic!("a group") };
    assert!(copy.elements.iter().all(|inner| !ids.formulas.contains(&inner.id)), "what a copy holds has new ids");
    // A group and an element inside it, deleted together, go once.
    let with_inner = Selection::elements(slide.clone(), vec![ids.formulas[0], ids.group]);
    let (after, change) = run(&presentation, Command::Delete, &with_inner);
    assert_eq!((after.element(ids.formulas[0]), change.selection), (None, Selection::on(slide)));
}

#[test]
fn groups_are_made_from_the_selection_and_taken_apart() {
    let (presentation, ids) = sample();
    let slide = Container::Slide(ids.slides[0]);
    let (after, change) =
        run(&presentation, Command::Group, &Selection::elements(slide.clone(), vec![ids.text, ids.table]));
    let group = change.selection.element_ids()[0];
    assert_eq!(after.elements(&Container::Group(group)).unwrap().len(), 2);
    let both_groups = Selection::elements(slide, vec![ids.group, group]);
    let (apart, change) = run(&after, Command::Ungroup, &both_groups);
    let mut freed = change.selection.element_ids();
    freed.sort_unstable();
    let mut expected = vec![ids.text, ids.table, ids.formulas[0], ids.formulas[1]];
    expected.sort_unstable();
    assert_eq!(freed, expected);
    assert_eq!(apart.slides()[0].elements.len(), 4);
}

#[test]
fn elements_slides_and_text_are_copied_and_pasted() {
    let (presentation, ids) = sample();
    let slide = Container::Slide(ids.slides[0]);
    let chosen = Selection::elements(Container::Group(ids.group), vec![ids.formulas[1]]);
    let clipboard = Clipboard::copy(&presentation, &chosen).unwrap();
    let Clipboard::Elements(copied) = &clipboard else { panic!("elements") };
    assert_eq!(copied[0].attrs.rect, Rect::new(200.0, 100.0, 100.0, 100.0), "carried out of the group");
    // Pasted on another slide, an element keeps its place; pasted where it is, it moves on.
    let (after, change) =
        run(&presentation, Command::Paste(clipboard.clone()), &Selection::Slides(vec![ids.slides[1]]));
    let pasted = change.selection.element_ids()[0];
    assert_eq!(after.element(pasted).unwrap().attrs.rect, Rect::new(200.0, 100.0, 100.0, 100.0));
    let (after, change) = run(&after, Command::Paste(clipboard), &change.selection);
    assert_eq!(after.element(change.selection.element_ids()[0]).unwrap().attrs.rect.x, 220.0);

    let slides = Clipboard::copy(&presentation, &Selection::Slides(vec![ids.slides[0]])).unwrap();
    let (after, change) = run(&presentation, Command::Paste(slides), &Selection::Slides(vec![ids.slides[1]]));
    let Selection::Slides(new) = &change.selection else { panic!("the slides pasted are selected") };
    assert_eq!((after.slide_index(new[0]), after.slides()[2].elements.len()), (Some(2), 3));

    let text = Clipboard::copy(&presentation, &stretch(ids.text, (0, 5), (1, 3))).unwrap();
    assert_eq!(text.to_plain(), "water\nTid");
    let (after, change) = run(&presentation, Command::Paste(text.clone()), &caret(ids.text, 1, 5));
    assert_eq!(plain(&after, ids.text), "Deep water|Tideswater|Tid");
    assert_eq!(change.selection, caret(ids.text, 2, 3));
    let cell = Selection::caret(Position { element: ids.table, part: Part::Cell { row: 0, column: 0 }, offset: 0 });
    let (after, _) = run(&presentation, Command::Paste(text.clone()), &cell);
    let cell_text = after.element(ids.table).unwrap().kind.text(&Part::Cell { row: 0, column: 0 }).unwrap();
    assert_eq!(cell_text.to_plain(), "water\nTid", "one text, with a line break");
    let (after, change) = run(&presentation, Command::Paste(text), &Selection::on(slide));
    assert_eq!(plain(&after, change.selection.element_ids()[0]), "water|Tid", "a new text box");

    let mut cut = presentation.clone();
    let (clipboard, _) = Editor::new(&mut cut, Stamp::default()).cut(&stretch(ids.text, (0, 0), (0, 5))).unwrap();
    assert_eq!((clipboard.to_plain(), plain(&cut, ids.text)), ("Deep ".into(), "water|Tides".into()));
    assert_eq!(
        refused(&presentation, Command::Paste(Clipboard::Elements(Vec::new())), &cell),
        EditError::EmptyClipboard
    );
}

#[test]
fn rows_keep_their_heights_when_others_come_and_go() {
    let (presentation, ids) = sample();
    let caret = Selection::caret(Position { element: ids.table, part: Part::Cell { row: 0, column: 0 }, offset: 0 });
    let heights = |presentation: &Presentation| {
        let element = presentation.element(ids.table).unwrap();
        let ElementKind::Table(table) = &element.kind else { panic!("a table") };
        // In points, as they are seen.
        table.heights.iter().map(|share| (share * element.attrs.rect.height).round()).collect::<Vec<f64>>()
    };
    // Two rows, 100 points in all.
    let (after, _) = run(&presentation, Command::SetRowHeight { row: 0, share: Some(0.2) }, &caret);
    assert_eq!(heights(&after), [20.0, 80.0]);
    let (after, _) = run(&after, Command::InsertRow { at: 1 }, &caret);
    assert_eq!(heights(&after), [20.0, 80.0, 80.0]);
    let (after, _) = run(&after, Command::RemoveRow { row: 0 }, &caret);
    assert_eq!(heights(&after), [80.0, 80.0]);
    let (after, _) = run(&after, Command::SetRowHeight { row: 0, share: None }, &caret);
    assert!(heights(&after).is_empty());
    let refusal = refused(&presentation, Command::SetRowHeight { row: 9, share: None }, &caret);
    assert_eq!(refusal, EditError::OutOfTable(ids.table));
}

#[test]
fn a_cell_has_lists() {
    let (presentation, ids) = sample();
    let place = |offset| Position { element: ids.table, part: Part::Cell { row: 0, column: 0 }, offset };
    let of = |presentation: &Presentation| {
        presentation.element(ids.table).unwrap().kind.text(&place(0).part).unwrap().to_plain()
    };
    let all =
        |presentation: &Presentation| Selection::Text { from: place(0), to: place(of(presentation).chars().count()) };
    let (after, _) = run(&presentation, Command::Insert(Text::plain("deep")), &all(&presentation));
    let numbers = Command::FormatParagraphs(ParagraphChange::Numbers(Some("1.".into())));
    let (after, change) = run(&after, numbers, &Selection::caret(place(4)));
    assert_eq!((of(&after).as_str(), &change.selection), ("1. deep", &Selection::caret(place(7))));
    // Enter counts on, and those after it follow; on an empty point it leaves the list.
    let (after, change) = run(&after, Command::Split, &change.selection);
    let (after, change) = run(&after, Command::Insert(Text::plain("wide")), &change.selection);
    assert_eq!(of(&after), "1. deep\n2. wide");
    let (between, _) = run(&after, Command::Split, &Selection::caret(place(7)));
    assert_eq!(of(&between), "1. deep\n2. \n3. wide");
    let (after, change) = run(&after, Command::Split, &change.selection);
    let (after, change) = run(&after, Command::Split, &change.selection);
    assert_eq!((of(&after).as_str(), &change.selection), ("1. deep\n2. wide\n", &Selection::caret(place(16))));
    let (bullets, _) = run(&after, Command::FormatParagraphs(ParagraphChange::Bullet(Some(1))), &all(&after));
    assert_eq!(of(&bullets), "\u{2003}– deep\n\u{2003}– wide\n\u{2003}– ");
    let (plain, change) = run(&bullets, Command::FormatParagraphs(ParagraphChange::Bullet(None)), &all(&bullets));
    assert_eq!((of(&plain).as_str(), &change.selection), ("deep\nwide\n", &all(&plain)));
    let size = Command::FormatParagraphs(ParagraphChange::Size(Some(9.0)));
    assert_eq!(refused(&plain, size, &all(&plain)), EditError::NotParagraph(place(0).part));
}

#[test]
fn tables_gain_and_lose_rows_and_their_colors_follow() {
    let (presentation, ids) = sample();
    let red = Color { red: 255, green: 0, blue: 0 };
    let in_cell = Selection::caret(Position { element: ids.table, part: Part::Cell { row: 1, column: 1 }, offset: 0 });
    let (after, change) =
        run(&presentation, Command::FillCell { row: 1, column: 1, color: Some(red.into()) }, &in_cell);
    assert_eq!(change.selection, in_cell, "the caret stays in its cell");
    let (after, _) = run(&after, Command::InsertRow { at: 0 }, &change.selection);
    let ElementKind::Table(table) = &after.element(ids.table).unwrap().kind else { panic!("a table") };
    assert_eq!((table.table.rows.len(), table.fill(2, 1)), (3, Some(red.into())));
    assert_eq!(after.element(ids.table).unwrap().attrs.rect.height, 150.0, "rows keep their height");
    let (after, _) = run(&after, Command::RemoveColumn { column: 1 }, &change.selection);
    let ElementKind::Table(table) = &after.element(ids.table).unwrap().kind else { panic!("a table") };
    assert_eq!((table.table.columns.len(), table.fills.len()), (1, 0));
    assert_eq!(
        refused(&after, Command::RemoveColumn { column: 0 }, &change.selection),
        EditError::OutOfTable(ids.table)
    );
    let merge = Command::MergeCells(Merge { row: 0, column: 0, rows: 1, columns: 2 });
    let (merged, _) = run(&presentation, merge, &in_cell);
    let (_, _) = run(&merged, Command::UnmergeCells { row: 0, column: 1 }, &in_cell);
    let (after, _) = run(&presentation, Command::SetHeaderRows(1), &in_cell);
    let ElementKind::Table(table) = &after.element(ids.table).unwrap().kind else { panic!("a table") };
    assert_eq!(table.table.header_rows, 1);
    let text = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    assert_eq!(refused(&presentation, Command::InsertRow { at: 0 }, &text), EditError::NotATable(ids.text));
}

#[test]
fn builds_are_added_in_the_order_of_their_clicks_moved_and_removed() {
    let (presentation, ids) = sample();
    let chosen = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    let (after, _) = run(&presentation, Command::AddStep(Step::appear(2)), &chosen);
    let (after, _) = run(&after, Command::AddStep(Step::disappear(3)), &chosen);
    let (after, _) = run(&after, Command::AddStep(Step::appear(1)), &chosen);
    let clicks = |presentation: &Presentation| -> Vec<u32> {
        presentation.element(ids.text).unwrap().attrs.steps.iter().map(|step| step.at).collect()
    };
    assert_eq!(clicks(&after), [1, 2, 3]);
    let (moved, _) = run(&after, Command::MoveStep { from: 0, to: 2 }, &chosen);
    assert_eq!(clicks(&moved), [2, 3, 1]);
    let (changed, _) = run(&after, Command::ChangeStep { index: 1, step: Step::appear(5) }, &chosen);
    assert_eq!(clicks(&changed), [1, 5, 3]);
    let (removed, _) = run(&after, Command::RemoveStep(0), &chosen);
    assert_eq!(clicks(&removed), [2, 3]);
    let error = refused(&after, Command::RemoveStep(3), &chosen);
    assert_eq!(error, EditError::NoStep { element: ids.text, index: 3 });
}

#[test]
fn dragging_at_a_click_sets_the_build_of_that_click() {
    let (presentation, ids) = sample();
    let chosen = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    let home = presentation.element(ids.text).unwrap().attrs.rect;
    let there = Rect::new(300.0, 200.0, 100.0, 50.0);
    let place = |click, rect| Command::PlaceAt { click, rects: vec![(ids.text, rect)] };
    // With no build at click 2, one is made; dragged again, the same one is changed.
    let (after, _) = run(&presentation, place(2, Rect::new(1.0, 1.0, 100.0, 50.0)), &chosen);
    let (after, _) = run(&after, place(2, there), &chosen);
    let (after, _) = run(&after, Command::RotateAt { click: 2, degrees: 30.0 }, &chosen);
    let element = after.element(ids.text).unwrap();
    assert_eq!(element.attrs.steps.len(), 1);
    assert_eq!((element.appearance_at(1).rect, element.appearance_at(2).rect), (home, there));
    assert_eq!(element.appearance_at(2).rotation, 30.0);
    // At click 0 with no build there, the element itself is placed.
    let (after, _) = run(&after, place(0, Rect::new(5.0, 6.0, 7.0, 8.0)), &chosen);
    let element = after.element(ids.text).unwrap();
    assert_eq!((element.attrs.rect.x, element.attrs.steps.len()), (5.0, 1));
}

#[test]
fn an_element_is_revealed_only_by_parts_it_has() {
    let (presentation, ids) = sample();
    let chosen = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    let reveal = |by| Command::SetReveal(Some(Reveal { by, from: 1 }));
    let (after, _) = run(&presentation, reveal(RevealBy::Paragraphs), &chosen);
    let element = after.element(ids.text).unwrap();
    assert_eq!(element.last_step(), element.reveal_parts());
    assert_eq!(element.revealed_at(0), Some(0));
    assert!(matches!(refused(&presentation, reveal(RevealBy::Rows), &chosen), EditError::Unfit(_)));
    let (own, _) = run(&after, Command::SetRevealClicks(vec![0, 2]), &chosen);
    let clicks = own.element(ids.text).unwrap().reveal_clicks();
    assert_eq!((clicks[0], clicks.get(1).copied().unwrap_or(2)), (0, 2));
    let (whole, _) = run(&own, Command::SetReveal(None), &chosen);
    assert!(matches!(refused(&whole, Command::SetRevealClicks(vec![1]), &chosen), EditError::Unfit(_)));
    let (after, _) = run(&after, Command::SetReveal(None), &chosen);
    assert_eq!(after.element(ids.text).unwrap().last_step(), 0);
}

#[test]
fn slides_are_added_after_the_selection_moved_and_removed_but_not_the_last() {
    let (presentation, ids) = sample();
    let first = Selection::Slides(vec![ids.slides[0]]);
    let (after, change) = run(&presentation, Command::AddSlide { layout: Some("Content".into()) }, &first);
    // The caret is in the title of the new slide.
    let Selection::Text { to: caret, .. } = &change.selection else { panic!("the caret is in the new slide") };
    let new = change.selection.slides(&after);
    assert_eq!(after.slide(new[0]).unwrap().elements[0].id, caret.element);
    assert_eq!((after.slide_index(new[0]), after.slide(new[0]).unwrap().elements.len()), (Some(1), 2));
    let order = |presentation: &Presentation| -> Vec<SlideId> { presentation.slides().iter().map(|s| s.id).collect() };
    let (moved, _) = run(&after, Command::MoveSlides { to: 9 }, &Selection::Slides(vec![ids.slides[0], new[0]]));
    assert_eq!(order(&moved), [ids.slides[1], ids.slides[0], new[0]]);
    let (copied, change) = run(&presentation, Command::Duplicate, &Selection::Slides(ids.slides.to_vec()));
    let Selection::Slides(copies) = &change.selection else { panic!("the copies are selected") };
    assert_eq!(order(&copied), [ids.slides[0], copies[0], ids.slides[1], copies[1]]);
    let (removed, change) = run(&presentation, Command::Delete, &first);
    assert_eq!((order(&removed), change.selection), (vec![ids.slides[1]], Selection::Slides(vec![ids.slides[1]])));
    assert_eq!(refused(&presentation, Command::Delete, &Selection::Slides(ids.slides.to_vec())), EditError::LastSlide);
}

#[test]
fn slides_change_their_attributes_layout_and_notes() {
    let (presentation, ids) = sample();
    // An element chosen on a slide makes the slide the one changed.
    let on_slide = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.text]);
    let tags = vec!["talk short".to_string(), "talk".to_string()];
    let (after, _) = run(&presentation, Command::ChangeSlides(SlideChange::Only(tags)), &on_slide);
    let only = after.slides().iter().map(|slide| slide.attrs.only.join(" ")).collect::<Vec<_>>();
    assert_eq!(only, ["talk short", ""]);
    let blue = Some(Color { red: 0, green: 0, blue: 255 }.into());
    let both = Selection::Slides(ids.slides.to_vec());
    let (after, _) = run(&presentation, Command::ChangeSlides(SlideChange::Background(blue)), &both);
    assert!(after.slides().iter().all(|slide| slide.attrs.background == blue));
    let (after, _) = run(&presentation, Command::UseLayout(Some("Ocean".into())), &both);
    assert!(after.slides().iter().all(|slide| slide.attrs.layout.as_deref() == Some("Ocean")));
    let (after, _) = run(&presentation, Command::SetNotes(Text::plain("Speak slowly")), &on_slide);
    assert_eq!(after.slides()[0].notes.to_plain(), "Speak slowly");
}

#[test]
fn a_tag_takes_another_name_on_every_slide_and_in_the_editions() {
    let (presentation, ids) = sample();
    let both = Selection::Slides(ids.slides.to_vec());
    let tags = vec!["talk".to_string(), "short".to_string()];
    let (tagged, _) = run(&presentation, Command::ChangeSlides(SlideChange::Only(tags)), &both);
    let rename = |from: &str, to: &str| Command::RenameTag { from: from.into(), to: to.into() };
    let (after, _) = run(&tagged, rename("short", "brief"), &both);
    assert!(after.slides().iter().all(|slide| slide.attrs.only == ["talk", "brief"]));
    // decker says what these three mean.
    for (from, to) in [("talk", "show"), ("short", "draft"), ("short", " ")] {
        assert!(matches!(refused(&tagged, rename(from, to), &both), EditError::Unfit(_)), "{from} to {to}");
    }
}

#[test]
fn layouts_and_themes_are_renamed_and_removed_and_what_names_them_follows() {
    let (presentation, ids) = sample();
    let in_layout = Selection::on(Container::Layout("Content".into()));
    let rename = Command::RenameLayout { old: "Content".into(), new: "Main".into() };
    let (after, change) = run(&presentation, rename, &in_layout);
    assert_eq!(after.slides()[0].attrs.layout.as_deref(), Some("Main"));
    assert_eq!(change.selection, Selection::on(Container::Layout("Main".into())));
    let (after, change) = run(&presentation, Command::RemoveLayout("Content".into()), &in_layout);
    assert_eq!(after.slides()[0].attrs.layout.as_deref(), Some("Ocean"), "its slides use its theme");
    assert_eq!(change.selection, Selection::Nothing);
    let (after, _) = run(&presentation, Command::RenameTheme { old: "Ocean".into(), new: "Sea".into() }, &in_layout);
    assert_eq!(after.layout("Content").unwrap().theme.as_deref(), Some("Sea"));
    let (after, _) = run(&presentation, Command::RemoveTheme("Ocean".into()), &in_layout);
    let alone = after.layout("Content").unwrap();
    assert_eq!((after.themes().len(), alone.theme.clone()), (0, None));
    let before = presentation.layout("Content").unwrap().resolved(presentation.theme("Ocean"));
    assert_eq!(alone.placeholders, before.placeholders, "a layout left alone keeps its places and its look");
    let add = Command::AddLayout { name: "Two".into(), preset: Preset::TwoContents, theme: Some("Ocean".into()) };
    let (after, _) = run(&presentation, add, &in_layout);
    let two = after.layout("Two").unwrap();
    assert_eq!(two.placeholders.len(), 3);
    assert_eq!(two.placeholders[0].rect, None, "its title is where the theme's is");
    let theme = after.theme("Ocean").unwrap();
    let rects: Vec<Rect> = two.resolved(Some(theme)).placeholders.iter().filter_map(|one| one.rect).collect();
    let text = theme.placeholder_for("body").unwrap().rect.unwrap();
    assert!((rects[1].x - text.x).abs() < 1e-9 && (rects[2].right() - text.right()).abs() < 1e-9, "{rects:?}");
    let (after, _) = run(&presentation, Command::AddTheme("Sand".into()), &in_layout);
    assert!(after.theme("Sand").is_some());
    let taken = Command::AddTheme("Content".into());
    assert_eq!(refused(&presentation, taken, &in_layout), EditError::NameTaken("Content".into()));
    let _ = ids;
}

#[test]
fn a_layout_keeps_a_placeholder_its_theme_loses() {
    let (mut presentation, _) = sample();
    let theme = presentation.theme("Ocean").unwrap().clone();
    let lean = Layout { name: "Lean".into(), ..Layout::preset_of("Lean", Preset::Content, &theme, Size::default()) };
    presentation.push_layout(lean);
    let nowhere = Selection::Nothing;
    let names = ["title", "subtitle", "body"].map(|name| (vec!["placeholders", name], serde_json::Value::Null));
    let change = fields(Fielded::Theme("Ocean".into()), names.to_vec());
    let (after, _) = run(&presentation, change, &nowhere);
    let kept = after.layout("Lean").unwrap();
    assert_eq!(kept.placeholder("title").unwrap().rect, theme.placeholder_for("title").unwrap().rect);
    let change = fields(Fielded::Layout("Lean".into()), vec![(vec!["theme"], serde_json::Value::Null)]);
    let (after, _) = run(&presentation, change, &nowhere);
    assert!(after.layout("Lean").unwrap().placeholders.iter().all(|one| one.rect.is_some()));
}

/// The command that gives fields other values.
fn fields(of: Fielded, changes: Vec<(Vec<&str>, serde_json::Value)>) -> Command {
    let change =
        |(path, value): (Vec<&str>, _)| FieldChange { path: path.into_iter().map(String::from).collect(), value };
    Command::ChangeFields { of, changes: changes.into_iter().map(change).collect() }
}

#[test]
fn two_changes_made_from_the_same_view_do_not_undo_each_other() {
    let (presentation, ids) = sample();
    let ocean = || Fielded::Theme("Ocean".into());
    let accent = fields(ocean(), vec![(vec!["style", "accent"], json!({"red": 1, "green": 2, "blue": 3}))]);
    let size = fields(ocean(), vec![(vec!["placeholders", "title", "style", "size"], json!(50.0))]);
    let (after, _) = run(&presentation, accent, &Selection::Nothing);
    let (after, _) = run(&after, size, &Selection::Nothing);
    let theme = after.theme("Ocean").unwrap();
    assert_eq!(theme.style.accent, Some(Color { red: 1, green: 2, blue: 3 }));
    assert_eq!(theme.placeholder_for("title").unwrap().style.size, Some(50.0));
    // The same of an element: its content and its attributes.
    let table = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.table]);
    let (after, _) = run(&after, fields(Fielded::Content, vec![(vec!["value", "size"], json!(9.0))]), &table);
    let rules = json!({"color": "accent", "width": 2.0});
    let (after, _) = run(&after, fields(Fielded::Content, vec![(vec!["value", "stroke"], rules)]), &table);
    let (after, _) = run(&after, fields(Fielded::Attributes, vec![(vec!["rect", "x"], json!(7.0))]), &table);
    let element = after.element(ids.table).unwrap();
    let ElementKind::Table(boxed) = &element.kind else { panic!("a table") };
    assert_eq!((boxed.size, boxed.stroke.map(|line| line.width), element.attrs.rect.x), (Some(9.0), Some(2.0), 7.0));
}

#[test]
fn a_field_that_is_gone_or_a_value_that_does_not_fit_is_refused() {
    let (presentation, _) = sample();
    for path in [vec!["placeholders", "nobody", "prefix"], vec!["nothing", "x"], vec![]] {
        let change = fields(Fielded::Theme("Ocean".into()), vec![(path, json!("x"))]);
        assert!(matches!(refused(&presentation, change, &Selection::Nothing), EditError::Unfit(_)));
    }
    let change = fields(Fielded::Theme("Ocean".into()), vec![(vec!["style", "accent"], json!("accent"))]);
    let said = refused(&presentation, change, &Selection::Nothing);
    assert_eq!(said, EditError::Unfit("This field cannot take this value."));
}

#[test]
fn commands_selections_and_changes_travel_as_json() {
    let (presentation, ids) = sample();
    let command = Command::InsertElement { what: NewElement::Shape(ShapeKind::Arrow), rect: None };
    let json = serde_json::to_string(&command).unwrap();
    assert_eq!(json, r#"{"type":"InsertElement","value":{"what":{"type":"Shape","value":"Arrow"},"rect":null}}"#);
    assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), command);
    let selection = Selection::on(Container::Slide(ids.slides[0]));
    let (after, change) = run(&presentation, command, &selection);
    let back: Change = serde_json::from_str(&serde_json::to_string(&change).unwrap()).unwrap();
    assert_eq!(back, change);
    let whole: Presentation = serde_json::from_str(&serde_json::to_string(&after).unwrap()).unwrap();
    // The slides only: `serde_json` reads some numbers (367.20000000000005, in the
    // layouts) back one bit off unless its feature `float_roundtrip` is on.
    assert_eq!(whole.slides(), after.slides());
    let clipboard = Clipboard::copy(&after, &Selection::Slides(vec![ids.slides[0]])).unwrap();
    let back: Clipboard = serde_json::from_str(&serde_json::to_string(&clipboard).unwrap()).unwrap();
    assert_eq!(back, clipboard);
}

#[test]
fn a_caret_stays_in_its_table_when_the_table_changes() {
    let (presentation, ids) = sample();
    let at = |row, column| Position { element: ids.table, part: Part::Cell { row, column }, offset: 0 };
    let caret = |row, column| Selection::caret(at(row, column));
    let (_, change) = run(&presentation, Command::InsertRow { at: 1 }, &caret(1, 0));
    assert_eq!(change.selection, caret(1, 0), "in the row added");
    let (_, change) = run(&presentation, Command::RemoveRow { row: 1 }, &caret(1, 1));
    assert_eq!(change.selection, caret(0, 1), "in the nearest row left");
    let merge = Merge { row: 0, column: 0, rows: 1, columns: 2 };
    let (_, change) = run(&presentation, Command::MergeCells(merge), &caret(0, 1));
    assert_eq!(change.selection, caret(0, 0), "in the merged cell");
}

#[test]
fn cropping_keeps_the_rest_of_the_picture_where_it_is() {
    let (mut presentation, ids) = sample();
    let on = Container::Slide(ids.slides[0]);
    let attrs = ElementAttrs { rect: Rect::new(100.0, 50.0, 200.0, 100.0), ..ElementAttrs::default() };
    let picture = presentation.push_element(&on, attrs, ElementKind::Picture(PictureBox::default())).unwrap();
    let natural = Size { width: 400.0, height: 200.0 };
    let selection = Selection::elements(on, vec![picture]);
    let crop = |left, right| Crop { left, right, ..Crop::default() };
    let cut = |crop| Command::CropPicture { crop, natural };
    let rect = |presentation: &Presentation| presentation.element(picture).unwrap().attrs.rect;
    // A quarter off the left: the box starts a quarter later, at the same scale.
    let (after, _) = run(&presentation, cut(crop(100.0, 0.0)), &selection);
    assert_eq!(rect(&after), Rect::new(150.0, 50.0, 150.0, 100.0));
    // Everything back.
    let (whole, _) = run(&after, cut(Crop::default()), &selection);
    assert_eq!(whole, presentation);
    // Rotated a quarter, the left edge is on top: the box, before it is rotated, goes down.
    let (rotated, _) = run(&presentation, Command::Rotate(90.0), &selection);
    let (rotated, _) = run(&rotated, cut(crop(100.0, 0.0)), &selection);
    let found = rect(&rotated);
    assert!((found.x - 125.0).abs() < 1e-9 && (found.y - 75.0).abs() < 1e-9, "{found:?}");
    assert!(matches!(refused(&presentation, cut(crop(200.0, 200.0)), &selection), EditError::Unfit(_)));
}

#[test]
fn a_path_is_drawn_and_its_nodes_moved_with_its_box_around_it() {
    let (presentation, ids) = sample();
    let corner = |x: f64, y: f64| PathNode { point: Point { x, y }, ..PathNode::default() };
    let nodes = vec![corner(100.0, 100.0), corner(200.0, 150.0), corner(300.0, 100.0)];
    let shown = Selection::on(Container::Slide(ids.slides[0]));
    let (drawn, change) = run(&presentation, Command::DrawPath { nodes: nodes.clone(), closed: false }, &shown);
    let id = change.selection.element_ids()[0];
    let shape = |presentation: &Presentation| match &presentation.element(id).unwrap().kind {
        ElementKind::Shape(shape) => shape.clone(),
        _ => panic!("a shape"),
    };
    let rect = |presentation: &Presentation| presentation.element(id).unwrap().attrs.rect;
    assert_eq!(rect(&drawn), Rect::new(100.0, 100.0, 200.0, 50.0));
    assert_eq!(shape(&drawn).path[1].point, Point { x: 0.5, y: 1.0 });
    assert!(shape(&drawn).stroke.is_some() && shape(&drawn).fill.is_none(), "an open path is a line");

    // Its last node goes out of its box, which follows.
    let mut moved = nodes.clone();
    moved[2].point = Point { x: 500.0, y: 0.0 };
    let (after, _) = run(&drawn, Command::SetPath { nodes: moved.clone(), closed: true }, &change.selection);
    assert_eq!(rect(&after), Rect::new(100.0, 0.0, 400.0, 150.0));
    assert!(shape(&after).closed);

    // Rotated by half, the node that did not move (the first) stays where it is seen.
    let (rotated, _) = run(&drawn, Command::Rotate(180.0), &change.selection);
    let (after, _) = run(&rotated, Command::SetPath { nodes: moved, closed: false }, &change.selection);
    let (before, now) = (rect(&rotated), rect(&after));
    let seen = |rect: Rect, share: Point| (rect.right() - share.x * rect.width, rect.bottom() - share.y * rect.height);
    let (first, then) = (seen(before, Point { x: 0.0, y: 0.0 }), seen(now, shape(&after).path[0].point));
    assert!((first.0 - then.0).abs() < 1e-9 && (first.1 - then.1).abs() < 1e-9, "{first:?} {then:?}");

    let one = Command::SetPath { nodes: vec![corner(1.0, 1.0)], closed: true };
    assert!(matches!(refused(&drawn, one, &change.selection), EditError::Unfit(_)));
    let not_a_path = Command::SetPath { nodes, closed: false };
    let table = Selection::elements(Container::Slide(ids.slides[0]), vec![ids.table]);
    assert!(matches!(refused(&drawn, not_a_path, &table), EditError::Unfit(_)));
}

#[test]
fn enter_goes_on_with_the_numbers_of_a_list_and_out_of_it_there_are_none() {
    let (presentation, ids) = sample();
    let at = caret(ids.text, 0, 4);
    let change = Command::FormatParagraphs;
    let (after, _) = run(&presentation, change(ParagraphChange::Numbers(Some("a)".into()))), &at);
    let (after, _) = run(&after, change(ParagraphChange::Start(Some(3))), &at);
    let first = &paragraphs(&after, ids.text)[0];
    assert_eq!((first.bullet, first.numbers.as_deref(), first.start), (Some(0), Some("a)"), Some(3)));
    let (after, _) = run(&after, Command::Split, &at);
    let second = &paragraphs(&after, ids.text)[1];
    assert_eq!((second.numbers.as_deref(), second.start), (Some("a)"), None), "it counts on");
    let (after, _) = run(&after, change(ParagraphChange::Bullet(None)), &at);
    let first = &paragraphs(&after, ids.text)[0];
    assert_eq!((first.bullet, first.numbers.as_deref(), first.start), (None, None, None));
}
