//! Tests of the pages of a slide with builds: its clicks, its layers, what comes part by
//! part, and the numbers of its notes.

use decker_doc::Table;
use decker_slides::{
    Changes, Container, ElementAttrs, ElementId, ElementKind, Paragraph, Presentation, Rect, References, Reveal,
    RevealBy, Shape, Size, SlideAttrs, Step, TableBox, TextBody, TextBox, TypstBox,
};
use decker_text::{Color, Inline, Text};

use super::layers::LAYER_MARGIN;
use super::{typeset, Options, Pages, Typeset};
use crate::{Engine, Files};

/// A place for an element.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 200.0);

/// A presentation of one slide holding some elements, and their ids.
fn slide_of(elements: Vec<(ElementAttrs, ElementKind)>) -> (Presentation, Vec<ElementId>) {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let ids = elements.into_iter().map(|(attrs, kind)| presentation.push_element(&slide, attrs, kind).unwrap());
    let ids = ids.collect();
    (presentation, ids)
}

/// A text box of plain paragraphs.
fn text(paragraphs: &[&str]) -> ElementKind {
    ElementKind::Text(TextBox { body: TextBody::plain(paragraphs), ..TextBox::default() })
}

/// A text box whose text has a note.
fn noted(words: &str, note: &str) -> ElementKind {
    let run = Inline::run(words, decker_text::CharStyle::default());
    let text = Text::from_inlines(vec![run, Inline::note(Text::plain(note))]);
    let body = TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() };
    ElementKind::Text(TextBox { body, ..TextBox::default() })
}

/// The attributes of an element with builds.
fn built(steps: Vec<Step>) -> ElementAttrs {
    ElementAttrs { rect: RECT, steps, ..ElementAttrs::default() }
}

/// The attributes of an element that comes part by part from click 1.
fn revealed(by: RevealBy) -> ElementAttrs {
    ElementAttrs { rect: RECT, reveal: Some(Reveal { by, from: 1 }), ..ElementAttrs::default() }
}

/// Typesets a presentation, and checks that nothing was set aside.
fn sound(presentation: &Presentation, pages: Pages) -> Typeset {
    let options = Options { pages, ..Options::default() };
    let done = typeset(&Engine::new(), presentation, &Files::none(), &options).unwrap();
    assert!(done.failed.is_empty(), "{:?}\n{}", done.failed, done.written.source);
    done
}

/// Hidden, then shown at a click.
fn appears(at: u32) -> Vec<Step> {
    vec![Step { at: 0, ..Step::disappear(0) }, Step::appear(at)]
}

#[test]
fn a_note_keeps_its_number_on_every_page_of_its_slide() {
    let (mut presentation, _) = slide_of(vec![
        (built(appears(2)), noted("Late", "First in the slide, last to come.")),
        (built(Vec::new()), noted("Always", "Seen from the start.")),
    ]);
    let second = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    presentation.push_element(&second, built(appears(1)), noted("Next", "On the second slide."));
    let done = sound(&presentation, Pages::Clicks);
    let source = &done.written.source;
    // Pages: clicks 0, 1 and 2 of the first slide, 0 and 1 of the second.
    assert_eq!(done.compiled.page_count(), 5);
    let count = |call: &str| source.matches(call).count();
    assert_eq!(count("slides.note(1, true, [First"), 1);
    assert_eq!(count("slides.note(2, true, [Seen"), 3);
    assert_eq!(count("slides.note(3, true, [On the"), 1);
    assert_eq!(count("slides.note("), 5);
}

#[test]
fn a_slide_with_builds_is_typeset_in_layers_from_back_to_front() {
    let blue = Color { red: 0, green: 0, blue: 200 };
    let moved = Rect::new(0.0, 0.0, 200.0, 100.0);
    let steps = vec![
        Step { at: 1, changes: Changes { rotation: Some(20.0), ..Changes::default() }, ..Step::default() },
        Step { at: 2, changes: Changes { fill: Some(blue.into()), ..Changes::default() }, ..Step::default() },
        Step { at: 3, changes: Changes { rect: Some(moved), ..Changes::default() }, ..Step::default() },
    ];
    let shape = ElementKind::Shape(Shape::default());
    let (presentation, ids) = slide_of(vec![
        (built(Vec::new()), text(&["Behind"])),
        (built(steps), shape),
        (built(appears(2)), text(&["Over"])),
        (built(Vec::new()), text(&["In front"])),
    ]);
    let done = sound(&presentation, Pages::Layers);
    // The first page is the whole slide, for the order of what it cites.
    assert_eq!(done.written.pages[0].layer, None);
    let layers: Vec<_> = done.written.pages.iter().filter_map(|page| page.layer).collect();
    let found: Vec<_> = layers.iter().map(|layer| (layer.rank, layer.element, layer.from)).collect();
    // A rotation is not a picture of its own (the window rotates it); a color and a size are.
    let (shape, over) = (Some(ids[1]), Some(ids[2]));
    assert_eq!(found, [(0, None, 0), (1, shape, 0), (1, shape, 2), (1, shape, 3), (2, over, 2), (3, None, 0)]);
    assert_eq!(layers[3].size, Size { width: 200.0, height: 100.0 });
    let margins = 2.0 * LAYER_MARGIN;
    assert_eq!(done.compiled.page_size(4), Some((200.0 + margins, 100.0 + margins)));
    assert_eq!(done.compiled.page_size(6), Some((960.0, 540.0)));
}

#[test]
fn the_notes_of_a_slide_with_builds_are_a_layer_of_their_own() {
    let (presentation, _) = slide_of(vec![
        (built(Vec::new()), noted("Always", "Seen from the start.")),
        (built(appears(2)), noted("Late", "Seen later.")),
    ]);
    let done = sound(&presentation, Pages::Layers);
    let notes: Vec<_> =
        done.written.pages.iter().filter_map(|page| page.layer).filter(|layer| layer.rank == 2).collect();
    assert_eq!(notes.iter().map(|layer| layer.from).collect::<Vec<_>>(), [0, 2]);
    // The elements only mark their notes.
    assert_eq!(done.written.source.matches("slides.note(2, false,").count(), 1);
}

#[test]
fn a_slide_without_builds_is_one_page_and_a_list_of_references_is_on_a_page_that_is_shown() {
    let references = ElementKind::References(References::default());
    let (mut presentation, _) = slide_of(vec![(built(Vec::new()), references), (built(appears(1)), text(&["Later"]))]);
    presentation.push_slide(SlideAttrs::default());
    let done = sound(&presentation, Pages::Layers);
    assert_eq!(done.written.pages.last().unwrap().layer, None);
    assert_eq!(done.written.source.matches("slides.references(").count(), 1);
}

#[test]
fn paragraphs_not_reached_keep_their_room() {
    let (presentation, ids) = slide_of(vec![(revealed(RevealBy::Paragraphs), text(&["One", "Two", "Three"]))]);
    assert_eq!(presentation.element(ids[0]).unwrap().last_step(), 3);
    let done = sound(&presentation, Pages::Clicks);
    assert_eq!(done.compiled.page_count(), 4);
    // Three hidden at click 0, two at 1, one at 2.
    assert_eq!(done.written.source.matches("hide(slides.paragraph(").count(), 6);
    // The editor and the handout show it whole.
    assert!(!sound(&presentation, Pages::Slides).written.source.contains("hide("));
}

#[test]
fn the_rows_under_the_header_and_the_columns_come_one_by_one() {
    let mut table = Table::new(3, 2);
    table.header_rows = 1;
    let kind = ElementKind::Table(TableBox { table, ..TableBox::default() });
    let (presentation, _) = slide_of(vec![(revealed(RevealBy::Rows), kind.clone())]);
    let done = sound(&presentation, Pages::Clicks);
    assert_eq!(done.compiled.page_count(), 3);
    // Two rows of two cells hidden at click 0, one at click 1.
    assert_eq!(done.written.source.matches("\"there\": false").count(), 6);
    let (presentation, _) = slide_of(vec![(revealed(RevealBy::Columns), kind)]);
    let done = sound(&presentation, Pages::Clicks);
    assert_eq!(done.written.source.matches("\"there\": false").count(), 9);
}

#[test]
fn a_typst_element_is_told_its_step() {
    let source = "#for i in range(step) [curve #i ]";
    let kind = ElementKind::Typst(TypstBox { source: source.into() });
    let (presentation, _) = slide_of(vec![(revealed(RevealBy::Steps(3)), kind.clone())]);
    let done = sound(&presentation, Pages::Clicks);
    let steps: Vec<usize> =
        (0..4).map(|step| done.written.source.matches(&format!("#let step = {step}")).count()).collect();
    assert_eq!(steps, [1, 1, 1, 1]);
    // On the canvas it is whole, and without a reveal `step` is past any test.
    assert!(sound(&presentation, Pages::Slides).written.source.contains("#let step = 3"));
    let (presentation, _) = slide_of(vec![(built(Vec::new()), kind)]);
    assert!(sound(&presentation, Pages::Slides).written.source.contains("#let step = 99"));
}

#[test]
fn words_that_do_not_wrap_stay_on_one_line_and_are_measured() {
    let words = "A label much longer than the narrow box that it stands in";
    let boxed = |no_wrap| {
        let body = TextBody { no_wrap, ..TextBody::plain(&[words]) };
        let stroke = Some(decker_slides::Stroke {
            color: Color { red: 0, green: 0, blue: 0 }.into(),
            width: 1.0,
            dash: decker_slides::Dash::Solid,
        });
        ElementKind::Text(TextBox { body, stroke, ..TextBox::default() })
    };
    let attrs = || ElementAttrs { rect: Rect::new(100.0, 80.0, 120.0, 30.0), ..ElementAttrs::default() };
    let (presentation, _) = slide_of(vec![(attrs(), boxed(true)), (attrs(), boxed(false))]);
    let done = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
    let slide = &presentation.slides()[0];
    let sizes = super::sizes_of_words(&done, slide);
    let [(_, line), (_, wrapped)] = sizes.as_slice() else { panic!("two texts: {sizes:?}") };
    assert!(line.width > 300.0 && line.height < 30.0, "{line:?}");
    assert!(wrapped.width <= 120.0 && wrapped.height > 60.0, "{wrapped:?}");
    assert!(slide.elements.iter().zip(&sizes).all(|(element, (_, size))| super::goes_past(element, *size)));
    // A frame large enough holds it.
    let mut wide = slide.elements[0].clone();
    wide.attrs.rect.width = 600.0;
    assert!(!super::goes_past(&wide, *line));
}

#[test]
fn a_displayed_formula_has_the_room_it_needs() {
    let math = |source: &str| {
        let text = Text::from_inlines(vec![Inline::math(source)]);
        let paragraph = Paragraph { text, ..Paragraph::default() };
        let after = Paragraph::plain("After");
        let body = TextBody { paragraphs: vec![paragraph, after], ..TextBody::default() };
        ElementKind::Text(TextBox { body, ..TextBox::default() })
    };
    let down = |source: &str| {
        let (presentation, ids) =
            slide_of(vec![(ElementAttrs { rect: RECT, ..ElementAttrs::default() }, math(source))]);
        let done = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
        let letters = super::geometry(&done, presentation.slides()[0].id);
        let letters = letters.element(ids[0]).expect("a text");
        letters.caret(&decker_slides::edit::Position::paragraph(ids[0], 1, 0)).expect("a caret").top
    };
    let tall = "frac(frac(a, b), frac(c, d))";
    assert!(down(&format!("display({tall})")) > down(tall) + 10.0);
    assert!(down(&format!("text(fill: #rgb(\"#c00000\"), display({tall}))")) > down(tall) + 10.0);
}

/// The texts of a frame, each with how far down its line is.
fn heights(frame: &typst::layout::Frame, top: f64, found: &mut Vec<(String, f64)>) {
    for (at, item) in frame.items() {
        let here = top + at.y.to_pt();
        match item {
            typst::layout::FrameItem::Group(group) => heights(&group.frame, here, found),
            typst::layout::FrameItem::Text(text) => found.push((text.text.to_string(), here)),
            _ => {}
        }
    }
}

#[test]
fn the_sign_of_a_point_that_is_a_displayed_formula_is_at_its_middle() {
    let tall = Text::from_inlines(vec![Inline::math("display(frac(frac(a, b), frac(c, d)))")]);
    let point = Paragraph { text: tall, bullet: Some(0), mark: Some("X".to_string()), ..Paragraph::default() };
    let body = TextBody { paragraphs: vec![point], ..TextBody::default() };
    let text = ElementKind::Text(TextBox { body, ..TextBox::default() });
    let (presentation, _) = slide_of(vec![(ElementAttrs { rect: RECT, ..ElementAttrs::default() }, text)]);
    let done = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
    let mut letters = Vec::new();
    heights(&done.compiled.document.pages[0].frame, 0.0, &mut letters);
    let height = |letter: &str| letters.iter().find(|(shown, _)| shown == letter).expect("printed").1;
    let (top, sign, bottom) = (height("𝑎"), height("X"), height("𝑑"));
    assert!((sign - f64::midpoint(top, bottom)).abs() < 6.0, "{top} {sign} {bottom}");
}
