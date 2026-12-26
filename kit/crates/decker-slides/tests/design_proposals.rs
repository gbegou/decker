//! Proposals about layouts and themes: they wait, are made with the boxes that follow, and go
//! beside what the person and the same request change on the slides.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::edit::Decision;
use decker_slides::edit::{self, design_operations, Draft, EditError, Editor, Selection, Stamp};
use decker_slides::format::{self, Design};
use decker_slides::{
    ElementAttrs, ElementId, ElementKind, Layout, Operation, Part, Presentation, Preset, Proposed, Rect, Size, Stale,
    Theme,
};
use decker_text::{Color, Text};

const RED: Color = Color { red: 200, green: 0, blue: 0 };
/// Where the proposal puts the titles.
const PLACE: Rect = Rect::new(50.0, 440.0, 860.0, 80.0);

/// A talk of a theme with two slides of one layout.
fn talk() -> Presentation {
    let mut presentation = Presentation::new();
    let theme = Theme::standard("Ocean", Size::default());
    presentation.push_layout(Layout::preset_of("Content", Preset::Content, &theme, Size::default()));
    presentation.push_theme(theme);
    for index in [0, 1] {
        let (adding, _) = edit::add_slide(&mut presentation, index, Some("Content")).expect("it is there");
        presentation.apply_all(adding).expect("applies");
    }
    presentation
}

/// The title of a slide: its box, its place, its words.
fn title(presentation: &Presentation, slide: usize) -> (ElementId, Rect, String) {
    let element = &presentation.slides()[slide].elements[0];
    let words = element.kind.text(&Part::Paragraph(0)).map(Text::to_plain).unwrap_or_default();
    (element.id, element.attrs.rect, words)
}

fn editor(presentation: &mut Presentation) -> Editor<'_> {
    Editor::new(presentation, Stamp { author: "Helper".into(), date: "2026-12-22T10:00:00Z".into() })
}

/// Types at the start of a text.
fn typed(element: ElementId, words: &str) -> Operation {
    Operation::ReplaceText { element, part: Part::Paragraph(0), start: 0, end: 0, with: Text::plain(words) }
}

/// Proposes another accent and another place for the titles, and words in the title of the first slide.
fn propose(presentation: &mut Presentation) {
    let mut draft = Draft::of(&presentation.as_proposed().0);
    let mut theme = draft.presentation().theme("Ocean").expect("the theme").clone();
    theme.style.accent = Some(RED);
    theme.placeholders[0].rect = Some(PLACE);
    for operation in design_operations(draft.presentation(), "Ocean", Design::Theme(theme)).expect("made") {
        draft.apply(operation).expect("applies");
    }
    let first = title(draft.presentation(), 0).0;
    draft.apply(typed(first, "Tides")).expect("applies");
    editor(presentation).propose("Calmer", &draft, &Selection::Nothing).expect("proposed");
}

fn decide(presentation: &mut Presentation, ids: Option<&[u64]>, decision: Decision) -> Result<(), EditError> {
    editor(presentation).decide(&Selection::Nothing, ids, decision).map(drop)
}

#[test]
fn a_change_of_the_theme_waits_and_the_boxes_that_follow_it_are_no_proposal() {
    let mut presentation = talk();
    let before = presentation.clone();
    propose(&mut presentation);
    let proposals = &presentation.review.proposals;
    assert!(matches!(&proposals[0].what, Proposed::Design { name, changes } if name == "Ocean" && changes.len() == 2));
    assert!(matches!(&proposals[1].what, Proposed::Change { slide, .. } if slide.id == before.slides()[0].id));
    assert_eq!(proposals.len(), 2, "the second slide only follows");
    assert_eq!((presentation.themes(), presentation.slides()), (before.themes(), before.slides()));
    let mut refused = presentation.clone();
    decide(&mut refused, None, Decision::Reject).unwrap();
    assert_eq!(refused, before);

    decide(&mut presentation, None, Decision::Accept).unwrap();
    assert_eq!(presentation.theme("Ocean").unwrap().style.accent, Some(RED));
    assert_eq!([0, 1].map(|slide| title(&presentation, slide).1), [PLACE, PLACE]);
    assert_eq!(title(&presentation, 0).2, "Tides");
}

#[test]
fn the_design_and_the_slide_are_decided_apart_in_any_order() {
    let mut presentation = talk();
    let place = title(&presentation, 0).1;
    propose(&mut presentation);
    let ids: Vec<u64> = presentation.review.proposals.iter().map(|one| one.id).collect();
    // The words without the design.
    let mut words = presentation.clone();
    decide(&mut words, Some(&ids[1..]), Decision::Accept).unwrap();
    let (_, rect, said) = title(&words, 0);
    assert_eq!((rect, said.as_str()), (place, "Tides"));
    // Then the design: the box, still at the place of its layout, follows.
    decide(&mut words, None, Decision::Accept).unwrap();
    let (_, rect, said) = title(&words, 0);
    assert_eq!((rect, said.as_str()), (PLACE, "Tides"));
    // The design, then the words, after the person moved the box.
    decide(&mut presentation, Some(&ids[..1]), Decision::Accept).unwrap();
    let element = presentation.slides()[0].elements[0].clone();
    let mine = Rect::new(1.0, 2.0, 300.0, 40.0);
    let attrs = ElementAttrs { rect: mine, ..element.attrs };
    presentation.apply(Operation::SetElementAttrs { element: element.id, attrs }).unwrap();
    decide(&mut presentation, None, Decision::Accept).unwrap();
    let (_, rect, said) = title(&presentation, 0);
    assert_eq!((rect, said.as_str()), (mine, "Tides"));
}

#[test]
fn another_field_changed_since_is_kept_and_the_same_one_is_a_conflict() {
    let mut presentation = talk();
    propose(&mut presentation);
    let change = |presentation: &mut Presentation, change: &dyn Fn(&mut Theme)| {
        let mut theme = presentation.theme("Ocean").expect("the theme").clone();
        change(&mut theme);
        presentation.apply(Operation::SetTheme { name: "Ocean".into(), theme }).expect("applies");
    };
    let mut font = presentation.clone();
    change(&mut font, &|theme| theme.style.font = Some("Lato".into()));
    decide(&mut font, None, Decision::Accept).unwrap();
    let style = &font.theme("Ocean").unwrap().style;
    assert_eq!((style.font.as_deref(), style.accent), (Some("Lato"), Some(RED)));
    change(&mut presentation, &|theme| theme.style.accent = Some(Color { red: 0, green: 99, blue: 0 }));
    assert_eq!(decide(&mut presentation, None, Decision::Accept), Err(EditError::Stale(Stale::Changed)));
    decide(&mut presentation, None, Decision::Reject).unwrap();
}

#[test]
fn a_proposal_about_the_design_is_written_and_read_back_and_a_second_one_builds_on_it() {
    let mut presentation = talk();
    propose(&mut presentation);
    let text = format::write(&presentation).unwrap();
    assert!(text.starts_with("format = 3\n"), "an older decker does not know it: {text}");
    let mut read = format::read(&text, &BTreeSet::new()).unwrap();
    assert_eq!(read, presentation.renumbered());
    // The same request again: the design is as proposed, and its proposal is the one that waits.
    let id = read.review.proposals[0].id;
    propose(&mut read);
    assert_eq!((read.review.proposals.len(), read.review.proposals[0].id), (2, id));
    decide(&mut read, None, Decision::Accept).unwrap();
    assert_eq!(read.theme("Ocean").unwrap().style.accent, Some(RED));
}

#[test]
fn what_a_theme_draws_is_not_proposed() {
    let mut presentation = talk();
    let mut draft = Draft::of(&presentation);
    let what = ElementKind::Text(decker_slides::TextBox::default());
    let element = draft.run(|copy| {
        let element = copy.new_element(ElementAttrs::default(), what);
        Ok((decker_slides::Transaction { name: String::new(), operations: Vec::new() }, element))
    });
    let container = decker_slides::Container::Theme("Ocean".into());
    draft.apply(Operation::InsertElement { container, index: 0, element: element.unwrap() }).unwrap();
    assert!(matches!(editor(&mut presentation).propose("Logo", &draft, &Selection::Nothing), Err(EditError::Unfit(_))));
}

#[test]
fn a_change_of_the_title_block_waits_in_the_file_and_is_made_beside_the_persons_own() {
    let mut presentation = talk();
    let before = presentation.clone();
    let mut draft = Draft::of(&presentation);
    let mut meta = presentation.meta.clone();
    meta.title = Text::plain("Spring tides");
    meta.authors = vec![decker_doc::Author { name: "Ana Reyes".into(), ..decker_doc::Author::default() }];
    draft.apply(Operation::SetMetadata { meta: Box::new(meta.clone()) }).expect("applies");
    editor(&mut presentation).propose("A title", &draft, &Selection::Nothing).expect("proposed");
    assert_eq!(presentation.meta, before.meta);
    let written = format::write(&presentation).expect("written");
    let read = format::read(&written, &BTreeSet::new()).expect("read");
    assert_eq!(read.review.proposals[0].what, presentation.review.proposals[0].what, "{written}");
    assert_eq!(read.as_proposed().0.meta, meta);

    // The person dates the talk meanwhile: both are there.
    let mut dated = presentation.meta.clone();
    dated.date = "May 2027".into();
    presentation.apply(Operation::SetMetadata { meta: Box::new(dated) }).expect("applies");
    let mut titled = presentation.clone();
    decide(&mut presentation, None, Decision::Accept).unwrap();
    assert_eq!((presentation.meta.date.as_str(), &presentation.meta.title), ("May 2027", &meta.title));
    // A title of their own: the proposal no longer applies.
    let own = decker_doc::Metadata { title: Text::plain("Neap tides"), ..titled.meta.clone() };
    titled.apply(Operation::SetMetadata { meta: Box::new(own) }).expect("applies");
    assert!(matches!(decide(&mut titled, None, Decision::Accept), Err(EditError::Stale(Stale::Changed))));
    decide(&mut titled, None, Decision::Reject).unwrap();
}
