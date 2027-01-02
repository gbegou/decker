//! Text of another program pasted on a slide: every line stays a paragraph, and a list stays a list.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::{BlockKind, ListItem, Table};
use decker_slides::edit::{Change, Command, Editor, Position, Selection, Stamp};
use decker_slides::{
    Container, ElementAttrs, ElementId, ElementKind, Paragraph, Presentation, SlideAttrs, TextBody, TextBox,
};
use decker_text::Text;

/// A slide with one text box of these paragraphs: their levels and words.
fn box_of(paragraphs: &[(Option<u8>, &str)]) -> (Presentation, Container, ElementId) {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let paragraphs = paragraphs.iter().map(|(bullet, text)| Paragraph { bullet: *bullet, ..Paragraph::plain(text) });
    let body = TextBody { paragraphs: paragraphs.collect(), ..TextBody::default() };
    let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
    let id = presentation.push_element(&slide, ElementAttrs::default(), kind).expect("the slide exists");
    (presentation, slide, id)
}

/// Runs a command, and checks that one undo takes it back.
fn run(presentation: &mut Presentation, command: Command, selection: &Selection) -> Change {
    let before = presentation.clone();
    let change = Editor::new(presentation, Stamp::default()).run(command, selection).expect("it is pasted");
    let mut undone = presentation.clone();
    undone.apply_all(change.undo.clone()).expect("its undo applies");
    assert_eq!(undone, before);
    assert_eq!(change.done.name, "Paste");
    change
}

/// The paragraphs of a text box: the level of each, whether it is numbered, its words.
fn read(presentation: &Presentation, id: ElementId) -> Vec<(Option<u8>, bool, String)> {
    let Some(ElementKind::Text(own)) = presentation.element(id).map(|element| &element.kind) else { panic!("a text") };
    let paragraphs = own.body.paragraphs.iter();
    paragraphs.map(|one| (one.bullet, one.numbers.is_some(), one.text.to_plain())).collect()
}

fn caret(id: ElementId, paragraph: usize, offset: usize) -> Selection {
    Selection::caret(Position::paragraph(id, paragraph, offset))
}

fn lines(expected: &[(Option<u8>, bool, &str)]) -> Vec<(Option<u8>, bool, String)> {
    expected.iter().map(|(level, numbered, text)| (*level, *numbered, (*text).to_string())).collect()
}

#[test]
fn plain_lines_become_points_of_the_list_they_are_pasted_in() {
    let (mut presentation, _, id) = box_of(&[(Some(1), "One two")]);
    let change = run(&mut presentation, Command::PastePlain("First\nSecond\nThird ".into()), &caret(id, 0, 4));
    let expected = [(Some(1), false, "One First"), (Some(1), false, "Second"), (Some(1), false, "Thirdtwo")];
    assert_eq!(read(&presentation, id), lines(&expected));
    assert_eq!(change.selection, caret(id, 2, 5), "the caret is after what was pasted");
    // A line alone goes in the line.
    run(&mut presentation, Command::PastePlain("new ".into()), &caret(id, 1, 0));
    assert_eq!(read(&presentation, id)[1], (Some(1), false, "newSecond".to_string()));
}

#[test]
fn a_list_keeps_its_levels_from_plain_text_and_from_html() {
    let (mut presentation, slide, id) = box_of(&[]);
    let plain = "• Site A\n• Site B\n◦ river mouth\n1. Collect\n2. Dry";
    run(&mut presentation, Command::PastePlain(plain.into()), &caret(id, 0, 0));
    let expected = [
        (Some(0), false, "Site A"),
        (Some(0), false, "Site B"),
        (Some(1), false, "river mouth"),
        (Some(0), true, "Collect"),
        (Some(0), true, "Dry"),
    ];
    assert_eq!(read(&presentation, id), lines(&expected));

    let item = |level, ordered, text: &str| {
        BlockKind::ListItem(ListItem { level, ordered, start: None, text: Text::plain(text) })
    };
    let blocks = vec![item(0, false, "North"), item(1, false, "cliff"), item(0, true, "Collect")];
    // With no text selected, in a box of their own.
    let change = run(&mut presentation, Command::PasteBlocks(blocks), &Selection::on(slide));
    let expected = [(Some(0), false, "North"), (Some(1), false, "cliff"), (Some(0), true, "Collect")];
    assert_eq!(read(&presentation, change.selection.element_ids()[0]), lines(&expected));
}

#[test]
fn a_table_of_another_program_is_a_table_on_the_slide_and_lines_in_a_text() {
    let (mut presentation, slide, id) = box_of(&[(None, "Sites: ")]);
    let mut table = Table::new(2, 2);
    for (rank, text) in ["Site", "Depth", "A", "3"].into_iter().enumerate() {
        table.rows[rank / 2][rank % 2] = Text::plain(text);
    }
    let blocks = vec![BlockKind::Table(table.clone())];
    let change = run(&mut presentation, Command::PasteBlocks(blocks.clone()), &Selection::on(slide));
    let made = presentation.element(change.selection.element_ids()[0]).expect("it is there");
    assert!(matches!(&made.kind, ElementKind::Table(own) if own.table == table));
    run(&mut presentation, Command::PasteBlocks(blocks), &caret(id, 0, 7));
    assert_eq!(read(&presentation, id), lines(&[(None, false, "Sites: Site | Depth"), (None, false, "A | 3")]));
}
