//! The notations a presentation uses: found, listed, renamed.

use std::collections::BTreeSet;

use decker_doc::UseKind;
use decker_slides::edit::{Command, Editor, NewSlide, Position, Selection, Stamp};
use decker_slides::{
    shown_notations, Container, ElementAttrs, ElementKind, Formula, Group, Output, Paragraph, Presentation, SlideAttrs,
    TextBody, TextBox, Visibility,
};
use decker_text::markdown::{self, Names};
use decker_text::Text;

/// A text from its Markdown, `cfd` being an acronym.
fn text(source: &str) -> Text {
    let acronyms = BTreeSet::from(["cfd".to_string()]);
    markdown::read(source, &Names { acronyms, ..Names::default() })
}

/// A box with a paragraph.
fn words(source: &str) -> ElementKind {
    let paragraphs = vec![Paragraph { text: text(source), ..Paragraph::default() }];
    ElementKind::Text(TextBox { body: TextBody { paragraphs, ..TextBody::default() }, ..TextBox::default() })
}

/// A displayed formula.
fn formula(source: &str) -> ElementKind {
    ElementKind::Formula(Formula { source: source.into(), ..Formula::default() })
}

/// A talk of two slides, the second a draft: a formula, a formula in a line and an acronym on the
/// first with one more in its notes, a formula in a group on the second.
fn talk() -> Presentation {
    let mut talk = Presentation::new();
    let one = talk.push_slide(SlideAttrs::default());
    let two = talk.push_slide(SlideAttrs { visibility: Visibility::Draft, ..SlideAttrs::default() });
    talk.push_element(&Container::Slide(one), ElementAttrs::default(), formula("speed / depth"));
    talk.push_element(&Container::Slide(one), ElementAttrs::default(), words("The $speed$ by @cfd"));
    let inside = talk.new_element(ElementAttrs::default(), formula("width^2"));
    let group = ElementKind::Group(Group { elements: vec![inside] });
    talk.push_element(&Container::Slide(two), ElementAttrs::default(), group);
    let notes = Command::SetNotes(text("Say $speed$ slowly."));
    Editor::new(&mut talk, Stamp::default()).run(notes, &Selection::on(Container::Slide(one))).expect("notes");
    talk
}

/// The notations of the talk.
fn known(word: &str) -> bool {
    ["speed", "depth", "width"].contains(&word)
}

#[test]
fn the_uses_are_found_with_what_shows_them() {
    let talk = talk();
    let slide = Container::Slide(talk.slides()[0].id);
    let [shown, line] = [0, 1].map(|rank| talk.slides()[0].elements[rank].id);
    let uses = talk.notation_uses(&known);
    let found: Vec<(&str, &Selection)> = uses.iter().map(|used| (used.name.as_str(), &used.at)).collect();
    let on = |id| Selection::elements(slide.clone(), vec![id]);
    let caret = |offset| Selection::caret(Position::paragraph(line, 0, offset));
    assert_eq!(
        found[..5],
        [
            ("speed", &on(shown)),
            ("depth", &on(shown)),
            ("speed", &caret(4)),
            ("cfd", &caret(9)),
            ("speed", &Selection::on(slide.clone())),
        ]
    );
    assert_eq!(found[5].0, "width");
    assert_eq!((uses[3].kind, uses[0].context.as_str()), (UseKind::Acronym, "speed / depth"));
    // What was found can be selected.
    assert!(uses.iter().all(|used| used.at.kept(&talk) == used.at));
}

#[test]
fn the_list_of_symbols_has_the_notations_the_slides_of_the_output_show() {
    let talk = talk();
    let names = |output| shown_notations(&talk, output, &known).into_iter().collect::<Vec<_>>();
    assert_eq!(names(Some(Output::Talk)), ["depth", "speed"]);
    assert_eq!(names(None), ["depth", "speed"], "a draft is in no output");
}

#[test]
fn a_renamed_notation_is_changed_everywhere_and_comes_back() {
    let mut talk = talk();
    let before = talk.clone();
    let rename = |from: &str, to: &str| Command::RenameNotation { from: from.into(), to: to.into() };
    let first = Editor::new(&mut talk, Stamp::default()).run(rename("speed", "celerity"), &Selection::Nothing);
    let second = Editor::new(&mut talk, Stamp::default()).run(rename("cfd", "dns"), &Selection::Nothing);
    let third = Editor::new(&mut talk, Stamp::default()).run(rename("width", "breadth"), &Selection::Nothing);
    let uses = talk.notation_uses(&|word| ["speed", "celerity", "breadth"].contains(&word));
    let names: Vec<&str> = uses.iter().map(|used| used.name.as_str()).collect();
    assert_eq!(names, ["celerity", "celerity", "dns", "celerity", "breadth"]);
    for change in [third, second, first] {
        talk.apply_all(change.expect("renamed").undo).expect("undone");
    }
    assert_eq!(talk, before);
}

#[test]
fn a_slide_of_symbols_is_titled_in_the_language_of_the_talk() {
    let mut talk = Presentation::new();
    talk.meta.language = "fr".into();
    let add = Command::AddPresetSlide { layout: None, what: NewSlide::Symbols };
    Editor::new(&mut talk, Stamp::default()).run(add, &Selection::Nothing).expect("a slide");
    let slide = &talk.slides()[0];
    assert_eq!(slide.title(), decker_layout::words("fr").symbols);
    assert!(slide.elements.iter().any(|element| matches!(element.kind, ElementKind::Symbols(_))));
}
