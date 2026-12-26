//! The property test of the editor: random commands, on random selections of random
//! presentations, each undone exactly by the transaction it gives back, and redone by
//! the transaction the undo gives back. A command refused changes nothing.
//!
//! A command is drawn as a few numbers (a [`Pick`]); they are turned into a command and
//! a selection of the presentation as it is at that moment, so that most of them name
//! slides, elements and texts that exist.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

mod common;

use decker_doc::{Align, Column, Merge};
use decker_slides::edit::{
    Alignment, Clipboard, Command, Editor, NewElement, Order, ParagraphChange, Position, Selection, SlideChange, Stamp,
};
use decker_slides::{
    Axis, Container, Element, ElementId, ElementKind, Part, Point, Presentation, Preset, Rect, ShapeKind, Step,
};
use decker_text::{Color, StyleChange, Text};
use proptest::prelude::*;

/// A command drawn at random: which one, and numbers that choose what it acts on.
#[derive(Debug, Clone)]
struct Pick {
    /// Which command.
    which: u8,
    /// Numbers that choose slides, elements, texts, offsets, ranks.
    a: usize,
    /// Another.
    b: usize,
    /// Another.
    c: usize,
}

/// Every element of the slides, with the container it is in, groups opened.
fn all_elements(presentation: &Presentation) -> Vec<(Container, ElementId)> {
    /// The elements of a list and of the groups inside it.
    fn walk(container: Container, elements: &[Element], found: &mut Vec<(Container, ElementId)>) {
        for element in elements {
            found.push((container.clone(), element.id));
            walk(Container::Group(element.id), element.kind.children(), found);
        }
    }
    let mut found = Vec::new();
    for slide in presentation.slides() {
        walk(Container::Slide(slide.id), &slide.elements, &mut found);
    }
    found
}

/// One or two elements of one container, chosen by two numbers; a slide shown with
/// nothing chosen when there is no element.
fn elements(presentation: &Presentation, a: usize, b: usize) -> Selection {
    let all = all_elements(presentation);
    if all.is_empty() {
        return slide_shown(presentation, a);
    }
    let (container, first) = all[a % all.len()].clone();
    let mut chosen = vec![first];
    let others: Vec<ElementId> =
        all.iter().filter(|(own, id)| own == &container && *id != first).map(|(_, id)| *id).collect();
    if !b.is_multiple_of(3) && !others.is_empty() {
        chosen.push(others[b % others.len()]);
    }
    Selection::elements(container, chosen)
}

/// A slide shown with nothing on it chosen.
fn slide_shown(presentation: &Presentation, a: usize) -> Selection {
    match presentation.slides().get(a % presentation.slides().len().max(1)) {
        Some(slide) => Selection::on(Container::Slide(slide.id)),
        None => Selection::Nothing,
    }
}

/// One or two slides.
fn slides(presentation: &Presentation, a: usize, b: usize) -> Selection {
    let ids: Vec<_> = presentation.slides().iter().map(|slide| slide.id).collect();
    if ids.is_empty() {
        return Selection::Nothing;
    }
    let mut chosen = vec![ids[a % ids.len()]];
    if b % 2 == 1 {
        chosen.push(ids[b % ids.len()]);
    }
    Selection::Slides(chosen)
}

/// A caret or a stretch in a text of an element: in one text, or across two paragraphs.
fn text(presentation: &Presentation, a: usize, b: usize, c: usize) -> Selection {
    let mut texts = Vec::new();
    for (_, id) in all_elements(presentation) {
        let kind = &presentation.element(id).expect("listed").kind;
        let parts = [Part::Paragraph(0), Part::Paragraph(1), Part::Caption, Part::Cell { row: 0, column: 0 }];
        for part in parts {
            if let Some(found) = kind.text(&part) {
                texts.push((id, part, found.len()));
            }
        }
    }
    if texts.is_empty() {
        return elements(presentation, a, b);
    }
    let (element, part, length) = texts[a % texts.len()].clone();
    let from = Position { element, part: part.clone(), offset: b % (length + 1) };
    let to = match part {
        // Now and then from the first paragraph into the second, when there is one.
        Part::Paragraph(0) if c.is_multiple_of(3) => {
            match presentation.element(element).and_then(|e| e.kind.text(&Part::Paragraph(1))) {
                Some(second) => Position::paragraph(element, 1, c % (second.len() + 1)),
                None => Position { offset: c % (length + 1), ..from.clone() },
            }
        }
        _ => Position { offset: c % (length + 1), ..from.clone() },
    };
    Selection::Text { from, to }
}

/// A command on elements, from a pick.
fn on_elements(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    let selection = elements(presentation, pick.a, pick.b);
    let small = (pick.c % 7) as f64 * 10.0;
    let command = match pick.which % 12 {
        0 => {
            let rects = selection.element_ids().into_iter().map(|id| (id, Rect::new(small, small, 50.0, 20.0)));
            Command::Place(rects.collect())
        }
        1 => Command::Rotate(small),
        2 => Command::Nudge(Point { x: small, y: -small }),
        3 => Command::Align([Alignment::Left, Alignment::Middle, Alignment::Bottom][pick.c % 3]),
        4 => Command::Distribute(if pick.c.is_multiple_of(2) { Axis::Horizontal } else { Axis::Vertical }),
        5 => Command::Flip(if pick.c.is_multiple_of(2) { Axis::Horizontal } else { Axis::Vertical }),
        6 => Command::Reorder([Order::Front, Order::Back, Order::Forward, Order::Backward][pick.c % 4]),
        7 => Command::Group,
        8 => Command::Ungroup,
        9 => Command::Duplicate,
        10 => Command::Delete,
        _ => Command::AddStep(Step::appear((pick.c % 3) as u32)),
    };
    (command, selection)
}

/// A command that adds, copies or pastes, from a pick.
fn adding(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    let shown = slide_shown(presentation, pick.a);
    let what = match pick.b % 6 {
        0 => NewElement::Text,
        1 => NewElement::Shape([ShapeKind::Rectangle, ShapeKind::Arrow, ShapeKind::Path][pick.c % 3]),
        2 => NewElement::Table { rows: pick.c % 4, columns: 2 },
        3 => NewElement::Formula { source: "x^2".into() },
        4 => NewElement::Outline,
        _ => NewElement::Video { source: "clip.mp4".into() },
    };
    match pick.which % 4 {
        0 => (Command::InsertElement { what, rect: None }, shown),
        1 => {
            let copied = elements(presentation, pick.b, pick.c);
            let clipboard = Clipboard::copy(presentation, &copied).unwrap_or(Clipboard::Elements(Vec::new()));
            (Command::Paste(clipboard), shown)
        }
        2 => {
            let copied = text(presentation, pick.a, pick.b, pick.c);
            let clipboard = Clipboard::copy(presentation, &copied).unwrap_or(Clipboard::Text(Vec::new()));
            (Command::Paste(clipboard), text(presentation, pick.c, pick.a, pick.b))
        }
        _ => {
            let copied = slides(presentation, pick.b, pick.c);
            let clipboard = Clipboard::copy(presentation, &copied).unwrap_or(Clipboard::Slides(Vec::new()));
            (Command::Paste(clipboard), slides(presentation, pick.a, pick.c))
        }
    }
}

/// A command on text, from a pick.
fn on_text(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    let selection = text(presentation, pick.a, pick.b, pick.c);
    let command = match pick.which % 9 {
        0 => Command::Insert(Text::plain("ab")),
        1 => Command::Delete,
        2 => Command::Split,
        3 => Command::JoinBackward,
        4 => Command::JoinForward,
        5 => Command::Restyle(StyleChange::Italic(true)),
        6 => Command::FormatParagraphs(ParagraphChange::Align(Some(Align::Right))),
        7 => Command::FormatParagraphs(ParagraphChange::Bullet(Some(1))),
        _ => Command::Indent { deeper: pick.c.is_multiple_of(2) },
    };
    (command, selection)
}

/// A command on a table, from a pick: on a table, or now and then on another element,
/// which refuses it.
fn on_table(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    let tables: Vec<(Container, ElementId)> = all_elements(presentation)
        .into_iter()
        .filter(|(_, id)| presentation.element(*id).is_some_and(|e| matches!(e.kind, ElementKind::Table(_))))
        .collect();
    // A table when there is one, three times out of four; else any element.
    let selection = match tables.get(pick.a % tables.len().max(1)) {
        Some((container, id)) if !pick.b.is_multiple_of(4) => Selection::elements(container.clone(), vec![*id]),
        _ => elements(presentation, pick.a, 0),
    };
    let (row, column) = (pick.b % 3, pick.c % 3);
    let command = match pick.which % 9 {
        0 => Command::InsertRow { at: row },
        1 => Command::InsertColumn { at: column },
        2 => Command::RemoveRow { row },
        3 => Command::RemoveColumn { column },
        4 => Command::MergeCells(Merge { row: 0, column: 0, rows: 1, columns: 2 }),
        5 => Command::UnmergeCells { row: 0, column },
        6 => Command::SetColumn { column, to: Column { align: Align::Center, width: Some(0.5) } },
        7 => Command::SetRowHeight { row, share: (column < 2).then_some(0.3) },
        _ => Command::FillCell { row, column, color: Some(Color { red: 1, green: 2, blue: 3 }.into()) },
    };
    (command, selection)
}

/// A command on slides, builds or the design, from a pick.
fn on_slides(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    let selection = slides(presentation, pick.a, pick.b);
    let names = ["Waves", "Ocean", "Sand"];
    let name = names[pick.c % 3].to_string();
    let command = match pick.which % 12 {
        0 => Command::AddSlide { layout: (pick.b.is_multiple_of(2)).then_some(name) },
        1 => Command::MoveSlides { to: pick.c % 4 },
        2 => Command::UseLayout(Some(name)),
        3 => Command::ChangeSlides(SlideChange::Visibility(common::VISIBILITIES[pick.c % 4])),
        4 => Command::SetNotes(Text::plain("say it")),
        5 => Command::Duplicate,
        6 => Command::Delete,
        7 => Command::AddLayout { name, preset: Preset::TwoContents, theme: Some("Ocean".into()) },
        8 => Command::RenameLayout { old: "Waves".into(), new: name },
        9 => Command::RemoveLayout(name),
        10 => Command::RenameTheme { old: "Ocean".into(), new: name },
        _ => Command::RemoveTheme(name),
    };
    (command, selection)
}

/// The command and the selection a pick stands for, in a presentation.
fn concrete(presentation: &Presentation, pick: &Pick) -> (Command, Selection) {
    match pick.which / 16 % 5 {
        0 => on_elements(presentation, pick),
        1 => adding(presentation, pick),
        2 => on_text(presentation, pick),
        3 => on_table(presentation, pick),
        _ => on_slides(presentation, pick),
    }
}

/// A pick.
fn pick() -> impl Strategy<Value = Pick> {
    (any::<u8>(), 0..64usize, 0..64usize, 0..64usize).prop_map(|(which, a, b, c)| Pick { which, a, b, c })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn every_command_is_undone_and_redone_exactly(
        start in common::presentation(),
        picks in proptest::collection::vec(pick(), 1..12),
    ) {
        let mut presentation = start;
        for pick in picks {
            let (command, selection) = concrete(&presentation, &pick);
            let before = presentation.clone();
            let result = Editor::new(&mut presentation, Stamp::default()).run(command.clone(), &selection);
            let change = match result {
                Ok(change) => change,
                Err(_) => {
                    prop_assert_eq!(&presentation, &before, "a command refused changes nothing: {:?}", command);
                    continue;
                }
            };
            let after = presentation.clone();
            prop_assert_eq!(&change.selection, &change.selection.kept(&after), "the selection after exists");
            let mut undone = after.clone();
            let redo = undone.apply_all(change.undo.clone()).expect("the undo applies");
            prop_assert_eq!(&undone, &before, "undoing {:?} gives the presentation back", command);
            undone.apply_all(redo).expect("the redo applies");
            prop_assert_eq!(&undone, &after, "redoing {:?} gives the presentation after", command);
        }
    }
}
