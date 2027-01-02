//! Tests of the Insert menu's commands: ready-made shapes, slides made for a purpose (outline,
//! section, references) and the fields of a footer. Each is one step that undoes exactly.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_slides::edit::{Change, Command, EditError, Editor, Field, NewElement, NewSlide, Selection, Stamp};
use decker_slides::{
    Container, ElementKind, Layout, Polygon, Presentation, Preset, ShapeKind, Size, SlideAttrs, SlideId, Theme,
};

/// A presentation with a theme, a layout with a title and a body, and one slide of it.
fn sample() -> (Presentation, SlideId) {
    let mut presentation = Presentation::new();
    presentation.push_theme(Theme::standard("Ocean", Size::default()));
    let content = Layout { theme: Some("Ocean".into()), ..Layout::preset("Content", Preset::Content, Size::default()) };
    presentation.push_layout(content);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() });
    (presentation, slide)
}

/// Runs a command on a copy, checks that its undo gives the presentation back, and gives
/// the presentation after and the change.
fn run(presentation: &Presentation, command: Command, selection: &Selection) -> (Presentation, Change) {
    let mut after = presentation.clone();
    let change = Editor::new(&mut after, Stamp::default()).run(command, selection).expect("the command applies");
    let mut undone = after.clone();
    undone.apply_all(change.undo.clone()).expect("its undo applies");
    assert_eq!(&undone, presentation, "undoing gives the presentation back");
    (after, change)
}

#[test]
fn a_ready_made_shape_is_a_closed_path_in_one_step() {
    let (presentation, slide) = sample();
    let on = Selection::Slides(vec![slide]);
    let what = NewElement::Polygon(Polygon::Star);
    let (after, change) = run(&presentation, Command::InsertElement { what, rect: None }, &on);
    let [id] = change.selection.element_ids()[..] else { panic!("the new shape is selected") };
    let Some(ElementKind::Shape(shape)) = after.element(id).map(|element| &element.kind) else { panic!("a shape") };
    assert_eq!((shape.kind, shape.closed, shape.path.len()), (ShapeKind::Path, true, 10));
    assert!(shape.fill.is_some());
}

#[test]
fn an_outline_slide_has_its_title_and_the_outline_where_the_body_was() {
    let (presentation, slide) = sample();
    let on = Selection::Slides(vec![slide]);
    let command = Command::AddPresetSlide { layout: Some("Content".into()), what: NewSlide::Outline };
    let (after, change) = run(&presentation, command, &on);
    let Selection::Slides(new) = &change.selection else { panic!("the new slide is selected") };
    let made = after.slide(new[0]).expect("the slide");
    assert_eq!(after.slide_index(new[0]), Some(1));
    assert_eq!(made.title(), "Outline");
    let kinds: Vec<&str> = made.elements.iter().map(|element| element.kind.word()).collect();
    assert_eq!(kinds, ["Text", "Outline"]);
}

#[test]
fn a_section_slide_starts_its_section_and_a_references_slide_lists_the_entries() {
    let (presentation, slide) = sample();
    let on = Selection::Slides(vec![slide]);
    let what = NewSlide::Section("Results".into());
    let (after, change) = run(&presentation, Command::AddPresetSlide { layout: Some("Content".into()), what }, &on);
    // The title is selected whole, to be typed over.
    let Selection::Text { from, to } = &change.selection else { panic!("the title is selected") };
    assert_eq!((from.offset, to.offset), (0, 7));
    let made = &after.slides()[1];
    assert_eq!((made.attrs.section.as_deref(), made.title()), (Some("Results"), "Results".to_string()));
    let what = NewSlide::References;
    let (after, change) = run(&presentation, Command::AddPresetSlide { layout: None, what }, &on);
    let Selection::Slides(new) = &change.selection else { panic!("the new slide is selected") };
    let made = after.slide(new[0]).expect("the slide");
    assert!(made.elements.iter().any(|element| matches!(element.kind, ElementKind::References(_))));
    // A slide without a layout gets a title box all the same.
    assert_eq!(made.title(), "References");
}

#[test]
fn the_slides_made_for_a_purpose_are_titled_in_the_language_of_the_presentation() {
    let (mut presentation, slide) = sample();
    presentation.meta.language = "fr-CH".to_string();
    let on = Selection::Slides(vec![slide]);
    for (what, title) in [(NewSlide::References, "Références"), (NewSlide::Outline, "Plan")] {
        let (after, _) = run(&presentation, Command::AddPresetSlide { layout: None, what }, &on);
        assert_eq!(after.slides()[1].title(), title);
    }
}

#[test]
fn a_field_goes_to_the_layout_once() {
    let (presentation, slide) = sample();
    let on = Selection::Slides(vec![slide]);
    let (after, change) = run(&presentation, Command::AddField(Field::SlideNumber), &on);
    assert_eq!(change.selection, on);
    let layout = Container::Layout("Content".into());
    let before = presentation.elements(&layout).map_or(0, <[_]>::len);
    let elements = after.elements(&layout).expect("the layout");
    assert_eq!(elements.len(), before + 1);
    let Some(ElementKind::Text(text_box)) = elements.last().map(|element| &element.kind) else { panic!("a box") };
    assert_eq!(text_box.body.to_plain(), "{{slide}} / {{slides}}");
    let mut again = after.clone();
    let error = Editor::new(&mut again, Stamp::default()).run(Command::AddField(Field::SlideNumber), &on);
    assert!(matches!(error, Err(EditError::Unfit(_))));
}

/// A text box of one line.
fn line(words: &str) -> ElementKind {
    ElementKind::Text(decker_slides::TextBox {
        body: decker_slides::TextBody::plain(&[words]),
        ..decker_slides::TextBox::default()
    })
}

#[test]
fn a_number_the_slides_print_already_is_not_printed_twice() {
    use decker_slides::{ElementAttrs, TextBox};
    let refused = |presentation: &Presentation, slide: SlideId, field: Field| {
        let on = Selection::Slides(vec![slide]);
        match Editor::new(&mut presentation.clone(), Stamp::default()).run(Command::AddField(field), &on) {
            Err(EditError::Unfit(why)) => why,
            other => panic!("{other:?}"),
        }
    };
    // In a foot of the theme, among other words.
    let (mut presentation, slide) = sample();
    let words = "{{presentation}} — {{slide}} / {{slides}}";
    presentation.push_element(&Container::Theme("Ocean".into()), ElementAttrs::default(), line(words));
    let why = refused(&presentation, slide, Field::SlideNumber);
    assert_eq!(why, "The theme of this layout already has this field.");
    // The date is not there, nor is the count of the slides taken for their number.
    run(&presentation, Command::AddField(Field::Date), &Selection::Slides(vec![slide]));
    let (mut presentation, slide) = sample();
    let layout = Container::Layout("Content".into());
    presentation.push_element(&layout, ElementAttrs::default(), line("{{slides}} slides"));
    run(&presentation, Command::AddField(Field::SlideNumber), &Selection::Slides(vec![slide]));
    presentation.push_element(&layout, ElementAttrs::default(), line("{{section, \" \", slide}}"));
    assert_eq!(refused(&presentation, slide, Field::SlideNumber), "The layout already has this field.");
    // In the place of the slide for it, as presentations of PowerPoint have.
    let (mut presentation, slide) = sample();
    let ElementKind::Text(number) = line("{{slide}}") else { panic!("a text box") };
    let number = TextBox { placeholder: Some("number".into()), ..number };
    presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), ElementKind::Text(number));
    assert_eq!(refused(&presentation, slide, Field::SlideNumber), "The slide already has this field.");
}

#[test]
fn a_new_shape_is_seen_on_the_background_of_its_slide() {
    use decker_slides::{contrast, PathNode, Point};
    use decker_text::{Color, Paint, Role};
    let color = |hex: &str| Color::from_hex(hex).expect("a color");
    // The color a new arrow, star, rectangle or drawn line has on a slide with this background.
    let paints = |accent: &str, background: &str| -> Vec<(Paint, f64)> {
        let mut presentation = Presentation::new();
        let mut theme = Theme::standard("Ocean", Size::default());
        theme.style.accent = Some(color(accent));
        presentation.push_theme(theme);
        let background = Some(Paint::Fixed(color(background)));
        let attrs = SlideAttrs { layout: Some("Ocean".into()), background, ..SlideAttrs::default() };
        let slide = presentation.push_slide(attrs);
        let on = Selection::Slides(vec![slide]);
        let insert = |what| Command::InsertElement { what, rect: None };
        let node = |x, y| PathNode { point: Point { x, y }, ..PathNode::default() };
        let commands = [
            insert(NewElement::Shape(ShapeKind::Arrow)),
            insert(NewElement::Shape(ShapeKind::Rectangle)),
            insert(NewElement::Polygon(Polygon::Star)),
            Command::DrawPath { nodes: vec![node(10.0, 10.0), node(90.0, 50.0)], closed: false },
        ];
        let painted = |command| {
            let (after, change) = run(&presentation, command, &on);
            let element = after.element(change.selection.element_ids()[0]).expect("the new element");
            let ElementKind::Shape(shape) = &element.kind else { panic!("a shape") };
            let paint = shape.fill.or(shape.stroke.map(|stroke| stroke.color)).expect("a color");
            let look = after.look_of(after.slide(slide).expect("the slide"));
            (paint, contrast(look.colors.color(paint), look.behind))
        };
        commands.map(painted).to_vec()
    };
    let accent = Paint::Theme(Role::Accent);
    assert!(paints("#0b5c8a", "#ffffff").iter().all(|(paint, _)| *paint == accent), "the accent where it is seen");
    for (own, background) in
        [("#0b5c8a", "#0b3d5c"), ("#102030", "#000000"), ("#f4f4c0", "#ffffff"), ("#000000", "#000000")]
    {
        for (paint, seen) in paints(own, background) {
            assert!(paint != accent && seen >= 3.0, "{own} on {background}: {paint:?}, {seen}");
            assert!(paint.fixed().is_none(), "it follows the theme");
        }
    }
}

#[test]
fn numbers_and_footers_typed_on_every_slide_go_to_the_layout() {
    use decker_slides::edit::repeated_boxes;
    use decker_slides::{ElementAttrs, Layout, Rect, SlideAttrs, TextBody, TextBox};
    let mut presentation = decker_slides::Presentation::new();
    presentation.push_layout(Layout { name: "Part".into(), ..Layout::default() });
    let text = |words: &str| ElementKind::Text(TextBox { body: TextBody::plain(&[words]), ..TextBox::default() });
    let at = |x, y| ElementAttrs { rect: Rect::new(x, y, 100.0, 20.0), ..ElementAttrs::default() };
    let mut slides = Vec::new();
    for rank in 1..=4 {
        let slide = presentation.push_slide(SlideAttrs { layout: Some("Part".into()), ..SlideAttrs::default() });
        let on = Container::Slide(slide);
        presentation.push_element(&on, at(800.0, 510.0), text(&(rank + 7).to_string()));
        presentation.push_element(&on, at(300.0, 510.0), text("Tides, 2026"));
        // The same everywhere too, but in the slide itself.
        presentation.push_element(&on, at(300.0, 250.0), text("Sea"));
        slides.push(slide);
    }
    assert_eq!(repeated_boxes(&presentation), (4, 4));
    let on = Selection::Slides(vec![slides[0]]);
    let (after, _) = run(&presentation, Command::ShareRepeated, &on);
    assert!(after.slides().iter().all(|slide| slide.elements.len() == 1));
    let shared = after.elements(&Container::Layout("Part".into())).expect("the layout");
    let words = |element: &decker_slides::Element| match &element.kind {
        ElementKind::Text(text_box) => text_box.body.to_plain(),
        _ => String::new(),
    };
    let mut said: Vec<String> = shared.iter().map(words).collect();
    said.sort();
    assert_eq!(said, ["Tides, 2026", "{{slide}}"]);
    let mut again = after.clone();
    let error = Editor::new(&mut again, Stamp::default()).run(Command::ShareRepeated, &on);
    assert!(matches!(error, Err(EditError::Unfit(_))));
}

#[test]
fn style_lock_hide_and_slide_alignment_act_on_every_element_selected_in_one_step() {
    use decker_slides::edit::Alignment;
    use decker_slides::{Axis, ElementAttrs, Rect, Shape};
    let (mut presentation, slide) = sample();
    let on = Container::Slide(slide);
    let shape = |fill: u8| {
        ElementKind::Shape(Shape {
            fill: Some(decker_text::Color { red: fill, green: 0, blue: 0 }.into()),
            ..Shape::default()
        })
    };
    let attrs = |x: f64| ElementAttrs { rect: Rect::new(x, 10.0, 50.0, 50.0), ..ElementAttrs::default() };
    let a = presentation.push_element(&on, attrs(10.0), shape(1)).expect("a");
    let b = presentation.push_element(&on, attrs(100.0), shape(2)).expect("b");
    let c = presentation.push_element(&on, attrs(200.0), shape(3)).expect("c");
    let both = Selection::elements(on.clone(), vec![b, c]);
    let (after, _) = run(&presentation, Command::PasteStyle(a), &both);
    let fill = |p: &Presentation, id| match &p.element(id).expect("there").kind {
        ElementKind::Shape(shape) => shape.fill,
        _ => None,
    };
    assert_eq!((fill(&after, b), fill(&after, c)), (fill(&presentation, a), fill(&presentation, a)));
    let (after, _) = run(&presentation, Command::SetLocked(true), &both);
    assert!(after.element(b).expect("b").attrs.locked && after.element(c).expect("c").attrs.locked);
    let (after, _) = run(&presentation, Command::SetHidden(true), &both);
    assert!(after.element(c).expect("c").attrs.hidden);
    let one = Selection::elements(on.clone(), vec![b]);
    let (after, _) = run(&presentation, Command::AlignToSlide(Alignment::Center), &one);
    let width = presentation.settings.size.width;
    assert!((after.element(b).expect("b").attrs.rect.x - (width - 50.0) / 2.0).abs() < 1e-9);
    let all = Selection::elements(on, vec![a, b, c]);
    let (after, _) = run(&presentation, Command::DistributeOnSlide(Axis::Horizontal), &all);
    let gap = (width - 150.0) / 4.0;
    assert!((after.element(a).expect("a").attrs.rect.x - gap).abs() < 1e-9);
}

#[test]
fn a_locked_element_is_not_dragged_nudged_or_rotated() {
    use decker_slides::{ElementAttrs, Point, Rect};
    let (mut presentation, slide) = sample();
    let on = Container::Slide(slide);
    let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 50.0, 50.0), locked: true, ..ElementAttrs::default() };
    let id = presentation.push_element(&on, attrs, ElementKind::Shape(Default::default())).expect("the shape");
    let chosen = Selection::elements(on, vec![id]);
    for command in [Command::Nudge(Point { x: 5.0, y: 0.0 }), Command::Rotate(30.0)] {
        let (after, _) = run(&presentation, command, &chosen);
        assert_eq!(after, presentation);
    }
}

#[test]
fn a_picture_takes_the_empty_text_place_and_a_second_shape_does_not_hide_the_first() {
    let (presentation, slide) = sample();
    let on = Selection::Slides(vec![slide]);
    let (with_places, change) = run(&presentation, Command::AddSlide { layout: Some("Content".into()) }, &on);
    let new = with_places.slides()[1].id;
    let shown = Selection::on(Container::Slide(new));
    assert!(change.selection != shown, "the caret is in the title");
    let what = NewElement::Picture { source: "a.png".into(), size: Some(Size { width: 400.0, height: 100.0 }) };
    let (after, _) = run(&with_places, Command::InsertElement { what, rect: None }, &shown);
    let kinds: Vec<&str> = after.slide(new).unwrap().elements.iter().map(|element| element.kind.word()).collect();
    assert_eq!(kinds, ["Text", "Picture"]);
    let rect = after.slide(new).unwrap().elements[1].attrs.rect;
    assert!((rect.width / rect.height - 4.0).abs() < 1e-9, "its own proportions: {rect:?}");
    // A formula takes the place too, half way down it.
    let place = with_places.slide(new).unwrap().elements[1].attrs.rect;
    let what = NewElement::Formula { source: "E = m c^2".into() };
    let (after, _) = run(&with_places, Command::InsertElement { what, rect: None }, &shown);
    let kinds: Vec<&str> = after.slide(new).unwrap().elements.iter().map(|element| element.kind.word()).collect();
    assert_eq!(kinds, ["Text", "Formula"]);
    let rect = after.slide(new).unwrap().elements[1].attrs.rect;
    assert_eq!((rect.x, rect.width), (place.x, place.width));
    assert!((rect.y + rect.height / 2.0 - place.y - place.height / 2.0).abs() < 1e-9, "{rect:?} in {place:?}");
    // Two shapes, one after the other.
    let shape = || Command::InsertElement { what: NewElement::Shape(ShapeKind::Rectangle), rect: None };
    let (one, _) = run(&presentation, shape(), &on);
    let (two, _) = run(&one, shape(), &on);
    let rects: Vec<_> = two.slide(slide).unwrap().elements.iter().map(|element| element.attrs.rect).collect();
    let apart = rects[1].x >= rects[0].right()
        || rects[1].right() <= rects[0].x
        || rects[1].y >= rects[0].bottom()
        || rects[1].bottom() <= rects[0].y;
    assert!(apart, "{rects:?}");
}

#[test]
fn elements_appear_together_at_the_click_after_the_last_in_one_step() {
    let (mut presentation, slide) = sample();
    let on = Container::Slide(slide);
    let id = presentation.push_element(&on, Default::default(), ElementKind::Text(Default::default())).expect("a box");
    let on = Selection::Elements { container: on, elements: vec![id] };
    let (once, _) = run(&presentation, Command::AppearNext, &on);
    let (twice, _) = run(&once, Command::AppearNext, &on);
    let clicks: Vec<u32> = twice.element(id).expect("the box").attrs.steps.iter().map(|step| step.at).collect();
    // Hidden once, then shown at the first click and at the one after.
    assert_eq!(clicks, [0, 1, 2]);
}
