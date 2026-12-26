//! Tests of the operations: each does what it says, its inverse undoes it exactly, and an
//! operation that cannot be applied changes nothing.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

mod common;

use decker_doc::{Metadata, Table};
use decker_slides::{
    Container, Element, ElementAttrs, ElementId, ElementKind, Formula, Group, Layout, Operation, OperationError, Part,
    Presentation, Rect, Settings, Size, Slide, SlideAttrs, SlideId, TableBox, TextBody, TextBox, Theme, Transaction,
};
use decker_text::Text;
use proptest::prelude::*;

/// The ids of the sample.
struct Ids {
    /// The two slides.
    slides: [SlideId; 2],
    /// A text box of two paragraphs, on the first slide.
    text: ElementId,
    /// A table, on the first slide.
    table: ElementId,
    /// A group of two formulas, on the first slide.
    group: ElementId,
    /// The formulas inside the group.
    formulas: [ElementId; 2],
    /// A text box on the second slide.
    other: ElementId,
}

/// An element of some kind, at a rectangle.
fn attrs(x: f64) -> ElementAttrs {
    ElementAttrs { rect: Rect::new(x, x, 100.0, 50.0), ..ElementAttrs::default() }
}

/// A text box of plain paragraphs.
fn text_box(lines: &[&str]) -> ElementKind {
    ElementKind::Text(TextBox { body: TextBody::plain(lines), ..TextBox::default() })
}

/// A presentation with a theme, a layout, two slides and elements of several kinds.
fn sample() -> (Presentation, Ids) {
    let mut presentation = Presentation::new();
    presentation.push_theme(Theme::standard("Ocean", Size::default()));
    presentation.push_layout(Layout { name: "Waves".into(), theme: Some("Ocean".into()), ..Layout::default() });
    let first = presentation.push_slide(SlideAttrs { layout: Some("Waves".into()), ..SlideAttrs::default() });
    let second = presentation.push_slide(SlideAttrs::default());
    let slide = Container::Slide(first);
    let text = presentation
        .push_element(&slide, attrs(0.0), text_box(&["Deep water", "Shallow water"]))
        .expect("the slide exists");
    let table = ElementKind::Table(TableBox { table: Table::new(2, 2), ..TableBox::default() });
    let table = presentation.push_element(&slide, attrs(10.0), table).expect("the slide exists");
    let formula = |presentation: &mut Presentation, source: &str| {
        let kind = ElementKind::Formula(Formula { source: source.into(), ..Formula::default() });
        presentation.new_element(ElementAttrs { rect: Rect::UNIT, ..ElementAttrs::default() }, kind)
    };
    let (a, b) = (formula(&mut presentation, "a"), formula(&mut presentation, "b"));
    let formulas = [a.id, b.id];
    let group = ElementKind::Group(Group { elements: vec![a, b] });
    let group = presentation.push_element(&slide, attrs(20.0), group).expect("the slide exists");
    let other = presentation
        .push_element(&Container::Slide(second), attrs(0.0), text_box(&["Tides"]))
        .expect("the slide exists");
    (presentation, Ids { slides: [first, second], text, table, group, formulas, other })
}

/// Applies an operation, checks that its inverse gives the presentation back, and gives
/// the presentation as the operation left it.
fn undone(presentation: &Presentation, operation: Operation) -> Presentation {
    let mut changed = presentation.clone();
    let inverse = changed.apply(operation).expect("the operation applies");
    let after = changed.clone();
    changed.apply(inverse).expect("the inverse applies");
    assert_eq!(&changed, presentation, "the inverse gives the presentation back");
    after
}

/// The plain text of a part of an element.
fn plain(presentation: &Presentation, element: ElementId, part: &Part) -> String {
    presentation.element(element).and_then(|found| found.kind.text(part)).map(Text::to_plain).unwrap_or_default()
}

/// The ids of a container's elements, in order.
fn ids_in(presentation: &Presentation, container: &Container) -> Vec<ElementId> {
    presentation.elements(container).unwrap_or_default().iter().map(|element| element.id).collect()
}

#[test]
fn text_is_replaced_in_paragraphs_cells_and_notes() {
    let (presentation, ids) = sample();
    let typing = Operation::ReplaceText {
        element: ids.text,
        part: Part::Paragraph(1),
        start: 0,
        end: 7,
        with: Text::plain("Cold"),
    };
    let after = undone(&presentation, typing);
    assert_eq!(plain(&after, ids.text, &Part::Paragraph(1)), "Cold water");
    let cell = Part::Cell { row: 1, column: 1 };
    let typing =
        Operation::ReplaceText { element: ids.table, part: cell.clone(), start: 0, end: 0, with: Text::plain("12") };
    assert_eq!(plain(&undone(&presentation, typing), ids.table, &cell), "12");
    let notes = Operation::ReplaceNotes { slide: ids.slides[1], start: 0, end: 0, with: Text::plain("Breathe.") };
    let after = undone(&presentation, notes);
    assert_eq!(after.slide(ids.slides[1]).unwrap().notes.to_plain(), "Breathe.");
}

#[test]
fn slides_are_inserted_removed_moved_and_changed() {
    let (mut presentation, ids) = sample();
    let new = presentation.new_slide(SlideAttrs { name: "New".into(), ..SlideAttrs::default() });
    let new_id = new.id;
    let after = undone(&presentation, Operation::InsertSlide { index: 1, slide: new });
    assert_eq!(after.slide_index(new_id), Some(1));
    let after = undone(&presentation, Operation::RemoveSlide { slide: ids.slides[0] });
    assert_eq!(after.slides().len(), 1);
    assert_eq!(after.element(ids.text), None, "its elements go with it");
    let after = undone(&presentation, Operation::MoveSlide { slide: ids.slides[0], to: 1 });
    assert_eq!(after.slide_index(ids.slides[0]), Some(1));
    let attrs = SlideAttrs { section: Some("Tides".into()), ..SlideAttrs::default() };
    let after = undone(&presentation, Operation::SetSlideAttrs { slide: ids.slides[1], attrs });
    assert_eq!(after.outline()[0].slide, 1);
}

#[test]
fn elements_are_inserted_removed_and_moved_between_containers() {
    let (mut presentation, ids) = sample();
    let first = Container::Slide(ids.slides[0]);
    let new = presentation.new_element(attrs(5.0), text_box(&["New"]));
    let new_id = new.id;
    let after = undone(&presentation, Operation::InsertElement { container: first.clone(), index: 0, element: new });
    assert_eq!(ids_in(&after, &first)[0], new_id);
    let after = undone(&presentation, Operation::RemoveElement { element: ids.group });
    assert_eq!(after.element(ids.formulas[0]), None, "what a group holds goes with it");
    // To the front, out of a group, onto the other slide.
    let after = undone(&presentation, Operation::MoveElement { element: ids.text, container: first.clone(), index: 2 });
    assert_eq!(ids_in(&after, &first), [ids.table, ids.group, ids.text]);
    let out = Operation::MoveElement { element: ids.formulas[1], container: first.clone(), index: 0 };
    let after = undone(&presentation, out);
    assert_eq!(ids_in(&after, &Container::Group(ids.group)), [ids.formulas[0]]);
    let across = Operation::MoveElement { element: ids.table, container: Container::Slide(ids.slides[1]), index: 1 };
    assert_eq!(ids_in(&undone(&presentation, across), &Container::Slide(ids.slides[1])), [ids.other, ids.table]);
    // Into a layout.
    let layout = Container::Layout("Waves".into());
    let into = Operation::MoveElement { element: ids.other, container: layout.clone(), index: 0 };
    assert_eq!(ids_in(&undone(&presentation, into), &layout), [ids.other]);
}

#[test]
fn attributes_and_content_of_elements_change() {
    let (presentation, ids) = sample();
    let moved = ElementAttrs { rect: Rect::new(300.0, 200.0, 10.0, 10.0), rotation: 45.0, ..ElementAttrs::default() };
    let after = undone(&presentation, Operation::SetElementAttrs { element: ids.text, attrs: moved.clone() });
    assert_eq!(after.element(ids.text).unwrap().attrs, moved);
    let kind = ElementKind::Formula(Formula { source: "x".into(), ..Formula::default() });
    let after = undone(&presentation, Operation::SetKind { element: ids.text, kind: kind.clone() });
    assert_eq!(after.element(ids.text).unwrap().kind, kind);
    // A group may change what its elements are, as long as they stay the same ones.
    let mut group = presentation.element(ids.group).unwrap().kind.clone();
    if let ElementKind::Group(inner) = &mut group {
        inner.elements.reverse();
    }
    undone(&presentation, Operation::SetKind { element: ids.group, kind: group });
}

#[test]
fn layouts_themes_title_and_settings_change() {
    let (mut presentation, _) = sample();
    let element = presentation.new_element(attrs(0.0), text_box(&["Logo"]));
    let layout = Layout { name: "Plain".into(), elements: vec![element], ..Layout::default() };
    let after = undone(&presentation, Operation::InsertLayout { index: 0, layout });
    assert_eq!(after.layouts()[0].name, "Plain");
    undone(&presentation, Operation::RemoveLayout { name: "Waves".into() });
    let renamed = Layout { name: "Swell".into(), theme: Some("Ocean".into()), ..Layout::default() };
    let after = undone(&presentation, Operation::SetLayout { name: "Waves".into(), layout: renamed });
    assert!(after.layout("Swell").is_some() && after.layout("Waves").is_none());
    let after =
        undone(&presentation, Operation::InsertTheme { index: 1, theme: Theme::standard("Sand", Size::default()) });
    assert_eq!(after.themes()[1].name, "Sand");
    undone(&presentation, Operation::RemoveTheme { name: "Ocean".into() });
    let theme = Theme {
        background: Some(decker_text::Color { red: 1, green: 2, blue: 3 }.into()),
        ..Theme::standard("Ocean", Size::default())
    };
    undone(&presentation, Operation::SetTheme { name: "Ocean".into(), theme });
    let meta = Metadata { title: Text::plain("Tides"), ..Metadata::default() };
    assert_eq!(undone(&presentation, Operation::SetMetadata { meta: Box::new(meta) }).meta.title.to_plain(), "Tides");
    let settings = Settings { size: Size { width: 720.0, height: 540.0 }, ..Settings::default() };
    assert_eq!(undone(&presentation, Operation::SetSettings { settings }).settings.size.width, 720.0);
}

/// Operations that must be refused, with what they say.
fn refused(presentation: &mut Presentation, ids: &Ids) -> Vec<(Operation, &'static str)> {
    let copy = presentation.element(ids.text).expect("the element exists").clone();
    let mut fresh = presentation.new_element(attrs(0.0), text_box(&["x"]));
    let twin = fresh.clone();
    fresh.kind = ElementKind::Group(Group { elements: vec![twin] });
    let slide = Slide { id: ids.slides[0], attrs: SlideAttrs::default(), elements: vec![], notes: Text::new() };
    let first = Container::Slide(ids.slides[0]);
    vec![
        (Operation::RemoveSlide { slide: SlideId(999) }, "the presentation has no slide SlideId(999)"),
        (Operation::MoveSlide { slide: ids.slides[0], to: 2 }, "the rank 2 is past the end of a list of 2"),
        (Operation::InsertSlide { index: 0, slide }, "the presentation already has a slide SlideId(1)"),
        (Operation::RemoveElement { element: ElementId(999) }, "the presentation has no element ElementId(999)"),
        (
            Operation::InsertElement { container: first.clone(), index: 0, element: copy },
            "already has an element ElementId(3)",
        ),
        (Operation::InsertElement { container: first.clone(), index: 0, element: fresh }, "already has an element"),
        (
            Operation::InsertElement {
                container: Container::Group(ids.text),
                index: 0,
                element: presentation.new_element(attrs(0.0), text_box(&[])),
            },
            "no container Group(ElementId(3))",
        ),
        (
            Operation::MoveElement { element: ids.group, container: Container::Group(ids.group), index: 0 },
            "cannot go inside itself",
        ),
        (
            Operation::MoveElement { element: ids.text, container: first.clone(), index: 3 },
            "the rank 3 is past the end of a list of 2",
        ),
        (
            Operation::SetKind { element: ids.group, kind: ElementKind::Group(Group::default()) },
            "the elements held by element ElementId(7) would change",
        ),
        (Operation::SetKind { element: ids.group, kind: text_box(&["x"]) }, "would change"),
        (
            Operation::ReplaceText { element: ids.text, part: Part::Caption, start: 0, end: 0, with: Text::new() },
            "has no text Caption",
        ),
        (
            Operation::ReplaceText {
                element: ids.text,
                part: Part::Paragraph(0),
                start: 5,
                end: 50,
                with: Text::new(),
            },
            "the range 5..50 is not inside a text of length 10",
        ),
    ]
}

/// Operations on layouts and themes that must be refused, with what they say.
fn refused_names() -> Vec<(Operation, &'static str)> {
    vec![
        (
            Operation::InsertLayout { index: 0, layout: Layout { name: "Ocean".into(), ..Layout::default() } },
            "named \"Ocean\" already exists",
        ),
        (
            Operation::SetLayout { name: "Waves".into(), layout: Layout { name: "Ocean".into(), ..Layout::default() } },
            "named \"Ocean\" already exists",
        ),
        (Operation::RemoveTheme { name: "Sand".into() }, "the theme \"Sand\""),
        (Operation::RemoveLayout { name: "Sand".into() }, "the layout \"Sand\""),
    ]
}

#[test]
fn what_cannot_be_applied_says_why_and_changes_nothing() {
    let (mut presentation, ids) = sample();
    let mut cases = refused(&mut presentation, &ids);
    cases.extend(refused_names());
    let before = presentation.clone();
    for (operation, message) in cases {
        let error = presentation.apply(operation).unwrap_err().to_string();
        assert!(error.contains(message), "{error:?} should say {message:?}");
        assert_eq!(presentation, before);
    }
}

#[test]
fn a_transaction_is_applied_whole_or_not_at_all() {
    let (mut presentation, ids) = sample();
    let before = presentation.clone();
    let remove = Operation::RemoveElement { element: ids.text };
    let broken = Transaction { name: "Broken".into(), operations: vec![remove.clone(), remove] };
    assert_eq!(presentation.apply_all(broken), Err(OperationError::NoElement(ids.text)));
    assert_eq!(presentation, before);
}

/// A random operation on the sample presentation: often valid, sometimes not.
fn operation(ids: Vec<ElementId>, slides: Vec<SlideId>) -> impl Strategy<Value = Operation> {
    let element = proptest::sample::select(ids.clone()).boxed();
    let slide = proptest::sample::select(slides).boxed();
    let container = prop_oneof![
        slide.clone().prop_map(Container::Slide),
        proptest::sample::select(ids).prop_map(Container::Group),
        Just(Container::Layout("Waves".into())),
        Just(Container::Theme("Ocean".into())),
    ];
    let part = prop_oneof![Just(Part::Paragraph(0)), Just(Part::Paragraph(1)), Just(Part::Cell { row: 0, column: 1 })];
    prop_oneof![
        (element.clone(), part, 0..12usize, 0..6usize, common::text()).prop_map(
            |(element, part, start, length, with)| {
                Operation::ReplaceText { element, part, start, end: start + length, with }
            }
        ),
        (container.clone(), 0..4usize, 100..104u64, common::leaf()).prop_map(|(container, index, id, kind)| {
            let element = Element { id: ElementId(id), attrs: ElementAttrs::default(), kind };
            Operation::InsertElement { container, index, element }
        }),
        element.clone().prop_map(|element| Operation::RemoveElement { element }),
        (element.clone(), container, 0..4usize).prop_map(|(element, container, index)| Operation::MoveElement {
            element,
            container,
            index
        }),
        (element.clone(), common::attrs()).prop_map(|(element, attrs)| Operation::SetElementAttrs { element, attrs }),
        (element, common::leaf()).prop_map(|(element, kind)| Operation::SetKind { element, kind }),
        (slide.clone(), 0..3usize).prop_map(|(slide, to)| Operation::MoveSlide { slide, to }),
        slide.clone().prop_map(|slide| Operation::RemoveSlide { slide }),
        (slide.clone(), 0..4usize, common::text()).prop_map(|(slide, start, with)| Operation::ReplaceNotes {
            slide,
            start,
            end: start,
            with
        }),
        slide.prop_map(|slide| Operation::SetSlideAttrs {
            slide,
            attrs: SlideAttrs { name: "x".into(), ..SlideAttrs::default() }
        }),
    ]
}

/// The ids of the elements and slides of the sample.
fn sample_ids() -> (Vec<ElementId>, Vec<SlideId>) {
    let (_, ids) = sample();
    (vec![ids.text, ids.table, ids.group, ids.formulas[0], ids.formulas[1], ids.other], ids.slides.to_vec())
}

proptest! {
    #[test]
    fn undoing_every_operation_gives_the_presentation_back(
        operations in proptest::collection::vec(operation(sample_ids().0, sample_ids().1), 0..12)
    ) {
        let (mut presentation, _) = sample();
        let original = presentation.clone();
        let mut inverses = Vec::new();
        for operation in operations {
            let before = presentation.clone();
            match presentation.apply(operation) {
                Ok(inverse) => inverses.push(inverse),
                // An operation that is refused leaves the presentation as it was.
                Err(_) => prop_assert_eq!(&presentation, &before),
            }
        }
        for inverse in inverses.into_iter().rev() {
            presentation.apply(inverse).unwrap();
        }
        prop_assert_eq!(&presentation, &original);
    }
}
