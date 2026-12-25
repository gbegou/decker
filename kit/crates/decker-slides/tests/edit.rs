//! Tests of the editing commands: each does what it says, and the transaction it gives
//! back, applied, undoes it exactly.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_slides::edit::{self, Alignment, EditError, Order};
use decker_slides::{
    Axis, Container, ElementAttrs, ElementId, ElementKind, Group, Layout, Mask, Part, PictureBox, Presentation, Preset,
    Rect, Shape, ShapeKind, Size, SlideAttrs, SlideId, TextBody, TextBox, Theme, Transaction,
};
use decker_text::{StyleChange, Text};

/// A slide with four elements in a row, of widths 100, 50, 100 and 20, and their ids.
fn sample() -> (Presentation, SlideId, Vec<ElementId>) {
    let mut presentation = Presentation::new();
    presentation.push_theme(Theme::standard("Ocean", Size::default()));
    let content = Layout { theme: Some("Ocean".into()), ..Layout::preset("Content", Preset::Content, Size::default()) };
    presentation.push_layout(content);
    let slide = presentation.push_slide(SlideAttrs { section: Some("Tides".into()), ..SlideAttrs::default() });
    let mut ids = Vec::new();
    let boxes = [(0.0, 100.0), (200.0, 50.0), (300.0, 100.0), (700.0, 20.0)];
    for (rank, (x, width)) in boxes.into_iter().enumerate() {
        let attrs = ElementAttrs { rect: Rect::new(x, 10.0 * rank as f64, width, 40.0), ..ElementAttrs::default() };
        let kind = ElementKind::Text(TextBox { body: TextBody::plain(&["Tide"]), ..TextBox::default() });
        ids.push(presentation.push_element(&Container::Slide(slide), attrs, kind).expect("the slide exists"));
    }
    (presentation, slide, ids)
}

/// Applies a command's transaction, checks that the transaction it gives back undoes it,
/// and gives the presentation as the command left it.
fn undone(presentation: &Presentation, transaction: Transaction) -> Presentation {
    let mut changed = presentation.clone();
    let undo = changed.apply_all(transaction).expect("the command applies");
    let after = changed.clone();
    changed.apply_all(undo).expect("its undo applies");
    assert_eq!(&changed, presentation, "undoing gives the presentation back");
    after
}

/// The rectangle of an element.
fn rect(presentation: &Presentation, id: ElementId) -> Rect {
    presentation.element(id).expect("the element exists").attrs.rect
}

#[test]
fn elements_are_aligned_to_each_other_or_alone_to_the_slide() {
    let (presentation, _, ids) = sample();
    let after = undone(&presentation, edit::align(&presentation, &ids[..2], Alignment::Right).unwrap());
    assert_eq!((rect(&after, ids[0]).x, rect(&after, ids[1]).x), (150.0, 200.0));
    let after = undone(&presentation, edit::align(&presentation, &ids[1..3], Alignment::Middle).unwrap());
    assert_eq!((rect(&after, ids[1]).y, rect(&after, ids[2]).y), (15.0, 15.0));
    let after = undone(&presentation, edit::align(&presentation, &ids[3..], Alignment::Center).unwrap());
    assert_eq!(rect(&after, ids[3]).x, 470.0, "alone, it is centred on the slide");
    let after = undone(&presentation, edit::align(&presentation, &ids[3..], Alignment::Bottom).unwrap());
    assert_eq!(rect(&after, ids[3]).y, 500.0);
}

#[test]
fn elements_are_spread_out_with_equal_gaps() {
    let (presentation, _, ids) = sample();
    let after = undone(&presentation, edit::distribute(&presentation, &ids, Axis::Horizontal).unwrap());
    // 720 points across, 270 of them taken: three gaps of 150.
    let xs: Vec<f64> = ids.iter().map(|id| rect(&after, *id).x).collect();
    assert_eq!(xs, [0.0, 250.0, 450.0, 700.0]);
    assert_eq!(edit::distribute(&presentation, &ids[..2], Axis::Vertical), Err(EditError::TooFew(3)));
}

#[test]
fn elements_are_moved_together_and_brought_to_the_front() {
    let (presentation, slide, ids) = sample();
    let moved = Rect::new(1.0, 2.0, 3.0, 4.0);
    let after = undone(&presentation, edit::place(&presentation, &[(ids[0], moved), (ids[1], moved)]).unwrap());
    assert_eq!((rect(&after, ids[0]), rect(&after, ids[1])), (moved, moved));
    let order = |presentation: &Presentation| -> Vec<ElementId> {
        presentation.elements(&Container::Slide(slide)).unwrap().iter().map(|element| element.id).collect()
    };
    let after = undone(&presentation, edit::reorder(&presentation, &[ids[0], ids[2]], Order::Front).unwrap());
    assert_eq!(order(&after), [ids[1], ids[3], ids[0], ids[2]]);
    let after = undone(&presentation, edit::reorder(&presentation, &[ids[3]], Order::Backward).unwrap());
    assert_eq!(order(&after), [ids[0], ids[1], ids[3], ids[2]]);
    let nothing = edit::reorder(&presentation, &[ids[0]], Order::Back).unwrap();
    assert!(nothing.operations.is_empty(), "what is at the back already does not move");
}

#[test]
fn elements_are_flipped_in_place_and_change_places() {
    let (mut presentation, slide, ids) = sample();
    let arrow = ElementKind::Shape(Shape { kind: ShapeKind::Arrow, ..Shape::default() });
    let attrs = ElementAttrs { rect: Rect::new(800.0, 0.0, 100.0, 10.0), ..ElementAttrs::default() };
    let arrow = presentation.push_element(&Container::Slide(slide), attrs, arrow).unwrap();
    let after = undone(&presentation, edit::flip(&presentation, &[ids[0], arrow], Axis::Horizontal).unwrap());
    assert_eq!((rect(&after, ids[0]).x, rect(&after, arrow).x), (800.0, 0.0));
    let ElementKind::Shape(shape) = &after.element(arrow).unwrap().kind else { panic!("a shape") };
    assert!(shape.flip && shape.reverse, "the arrow points the other way");
}

#[test]
fn a_group_is_made_and_taken_apart_and_nothing_moves_on_the_slide() {
    let (mut presentation, slide, ids) = sample();
    let picture = ElementKind::Picture(PictureBox { mask: Mask::Ellipse, ..PictureBox::default() });
    let attrs = ElementAttrs { rect: Rect::new(50.0, 100.0, 100.0, 100.0), ..ElementAttrs::default() };
    let picture = presentation.push_element(&Container::Slide(slide), attrs, picture).unwrap();
    let chosen = [ids[2], ids[1], picture];
    let before: Vec<Rect> = chosen.iter().map(|id| presentation.rect_on_slide(*id).unwrap()).collect();
    let (grouping, group) = edit::group(&mut presentation, &chosen).unwrap();
    let grouped = undone(&presentation, grouping);
    assert_eq!(grouped.locate(group), Some((Container::Slide(slide), 1)), "where the backmost was");
    let inside: Vec<ElementId> = grouped.elements(&Container::Group(group)).unwrap().iter().map(|e| e.id).collect();
    assert_eq!(inside, [ids[1], ids[2], picture], "in the order they had");
    assert_eq!(rect(&grouped, group), Rect::new(50.0, 10.0, 350.0, 190.0));
    let on_slide: Vec<Rect> = chosen.iter().map(|id| grouped.rect_on_slide(*id).unwrap()).collect();
    assert_eq!(on_slide, before);

    // Flipped as a whole, the group flips what it holds.
    let flipped = undone(&grouped, edit::flip(&grouped, &[group], Axis::Horizontal).unwrap());
    let ElementKind::Picture(drawn) = &flipped.element(picture).unwrap().kind else { panic!("a picture") };
    assert!(drawn.flip_horizontal);
    assert_eq!(flipped.rect_on_slide(picture).unwrap().x, 300.0);

    let apart = undone(&grouped, edit::ungroup(&grouped, group).unwrap());
    assert_eq!(apart.element(group), None);
    let order: Vec<ElementId> = apart.elements(&Container::Slide(slide)).unwrap().iter().map(|e| e.id).collect();
    assert_eq!(order, [ids[0], ids[1], ids[2], picture, ids[3]], "where the group was");
    assert_eq!(chosen.iter().map(|id| apart.rect_on_slide(*id).unwrap()).collect::<Vec<_>>(), before);
}

#[test]
fn grouping_needs_two_elements_in_one_place() {
    let (mut presentation, _, ids) = sample();
    let other = presentation.push_slide(SlideAttrs::default());
    let kind = ElementKind::Group(Group::default());
    let away = presentation.push_element(&Container::Slide(other), ElementAttrs::default(), kind).unwrap();
    assert_eq!(edit::group(&mut presentation, &[ids[0]]).map(|_| ()), Err(EditError::TooFew(2)));
    assert_eq!(edit::group(&mut presentation, &[ids[0], away]).map(|_| ()), Err(EditError::Apart));
    assert_eq!(edit::ungroup(&presentation, ids[0]), Err(EditError::NotAGroup(ids[0])));
}

#[test]
fn a_new_slide_has_a_box_for_each_placeholder_of_its_layout() {
    let (mut presentation, _, _) = sample();
    let (adding, slide) = edit::add_slide(&mut presentation, 0, Some("Content")).unwrap();
    let after = undone(&presentation, adding);
    let new = after.slide(slide).unwrap();
    assert_eq!(after.slide_index(slide), Some(0));
    let placeholders: Vec<Option<String>> = new
        .elements
        .iter()
        .map(|element| match &element.kind {
            ElementKind::Text(text_box) => text_box.placeholder.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(placeholders, [Some("title".to_string()), Some("body1".to_string())]);
    let ElementKind::Text(body) = &new.elements[1].kind else { panic!("a text box") };
    assert_eq!(body.body.paragraphs[0].bullet, Some(0), "a body starts with a bullet");
    // A theme can be used as a layout.
    let (adding, slide) = edit::add_slide(&mut presentation, 9, Some("Ocean")).unwrap();
    assert_eq!(undone(&presentation, adding).slide(slide).unwrap().elements.len(), 2);
    assert_eq!(
        edit::add_slide(&mut presentation, 0, Some("Nope")).map(|_| ()),
        Err(EditError::NoLayout("Nope".into()))
    );
}

#[test]
fn a_copy_of_a_slide_has_new_ids_and_starts_no_section() {
    let (mut presentation, slide, ids) = sample();
    let (copying, copy) = edit::duplicate_slide(&mut presentation, slide).unwrap();
    let after = undone(&presentation, copying);
    let copied = after.slide(copy).unwrap();
    assert_eq!((after.slide_index(copy), copied.attrs.section.as_deref()), (Some(1), None));
    assert_eq!(copied.elements.len(), 4);
    assert!(copied.elements.iter().all(|element| !ids.contains(&element.id)));
}

#[test]
fn slides_change_layout_and_follow_a_renamed_one() {
    let (mut presentation, slide, _) = sample();
    let (adding, new) = edit::add_slide(&mut presentation, 1, Some("Content")).unwrap();
    presentation.apply_all(adding).unwrap();
    let title = presentation.slide(new).unwrap().elements[0].id;
    // The title goes where the theme used as a layout puts it. Moved by hand, it stays; the same
    // layout again puts it back.
    let ocean = undone(&presentation, edit::use_layout(&presentation, &[slide, new], Some("Ocean")).unwrap());
    let theme_title = ocean.theme("Ocean").unwrap().placeholders[0].rect.unwrap();
    assert_eq!(rect(&ocean, title), theme_title);
    let moved = edit::place(&presentation, &[(title, Rect::new(0.0, 0.0, 1.0, 1.0))]).unwrap();
    presentation.apply_all(moved).unwrap();
    let mut after = undone(&presentation, edit::use_layout(&presentation, &[slide, new], Some("Ocean")).unwrap());
    assert_eq!(rect(&after, title), Rect::new(0.0, 0.0, 1.0, 1.0), "the person put it there");
    after.apply_all(edit::use_layout(&after, &[new], Some("Ocean")).unwrap()).unwrap();
    assert_eq!(after.slide(slide).unwrap().attrs.layout.as_deref(), Some("Ocean"));
    assert_eq!(rect(&after, title), theme_title);
    let after = undone(&presentation, edit::rename_layout(&presentation, "Content", "Main").unwrap());
    assert_eq!(after.slide(new).unwrap().attrs.layout.as_deref(), Some("Main"));
    assert!(after.layout("Main").is_some());
}

#[test]
fn a_stretch_of_text_is_restyled() {
    let (presentation, _, ids) = sample();
    let bold = edit::restyle(&presentation, ids[0], &Part::Paragraph(0), 0, 2, &StyleChange::Bold(true)).unwrap();
    let after = undone(&presentation, bold);
    let text: &Text = after.element(ids[0]).unwrap().kind.text(&Part::Paragraph(0)).unwrap();
    assert!(text.style_at(1).bold && !text.style_at(3).bold);
    let wrong = edit::restyle(&presentation, ids[0], &Part::Paragraph(0), 2, 9, &StyleChange::Bold(true));
    assert!(matches!(wrong, Err(EditError::Operation(_))));
}
