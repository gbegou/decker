//! Tests of the credits of pictures on slides: under the picture, in the corner, at the foot, and
//! where a layout asks for them.

use decker_doc::{Credit, CreditPlace, Picture, PictureInfo};
use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, Mask, PictureBox, Presentation, Rect, Shape, SlideAttrs, Step,
    TextBody, TextBox, WHITE,
};

use super::credits::corner_height;
use super::tests::{sound, WAVE};
use super::{Options, Pages};

/// A slide with one picture twice and another, the credits printed at a place.
fn credited(place: CreditPlace, layout: Option<Layout>) -> Presentation {
    let mut presentation = Presentation::new();
    for (file, author) in [("tank.png", "Ana"), (WAVE.0, "Ben")] {
        let credit = Credit { author: author.into(), link: "https://example.org".into(), ..Credit::default() };
        presentation.meta.set_picture(PictureInfo { file: file.into(), credit, ..PictureInfo::default() });
    }
    let name = layout.as_ref().map(|layout| layout.name.clone());
    layout.into_iter().for_each(|layout| presentation.push_layout(layout));
    let slide = Container::Slide(presentation.push_slide(SlideAttrs { layout: name, ..SlideAttrs::default() }));
    for (rank, file) in ["tank.png", "tank.png", WAVE.0].into_iter().enumerate() {
        let picture = Picture { source: file.into(), credit: place, ..Picture::default() };
        let kind = ElementKind::Picture(PictureBox { picture, ..PictureBox::default() });
        let rect = Rect::new(300.0 * rank as f64, 100.0, 200.0, 200.0);
        presentation.push_element(&slide, ElementAttrs { rect, ..ElementAttrs::default() }, kind);
    }
    presentation
}

#[test]
fn a_credit_is_printed_where_the_picture_asks_and_once_for_an_author() {
    let hidden = super::write(&credited(CreditPlace::Hidden, None), &Options::default()).source;
    assert!(!hidden.contains("Ana"), "{hidden}");
    let under = super::write(&credited(CreditPlace::Under, None), &Options::default()).source;
    assert_eq!(under.matches("credit: decker.credit-line(\"Ana\", address: \"https://example.org\")").count(), 2);
    let corner = super::write(&credited(CreditPlace::Corner, None), &Options::default()).source;
    assert_eq!((corner.matches("\"Ana\"").count(), corner.matches("\"Ben\"").count()), (1, 1), "{corner}");
    assert!(corner.contains("slides.foot-credits(corner: (decker.credit-line(\"Ana\""), "{corner}");
    for place in [CreditPlace::Under, CreditPlace::Corner, CreditPlace::Footer] {
        // The template takes them.
        sound(&credited(place, None), &Options::default());
    }
}

#[test]
fn a_layout_that_has_a_place_for_the_credits_gets_them_there() {
    let mut presentation = Presentation::new();
    let body = TextBody::plain(&["Pictures: {{credits}}"]);
    let said =
        presentation.new_element(ElementAttrs::default(), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let layout = Layout { name: "Credited".into(), elements: vec![said], ..Layout::default() };
    let written = super::write(&credited(CreditPlace::Footer, Some(layout)), &Options::default()).source;
    assert!(written.contains("Pictures: Ana · Ben") && !written.contains("foot-credits"), "{written}");
}

#[test]
fn the_credits_are_in_front_of_what_comes_at_a_click() {
    let mut presentation = credited(CreditPlace::Corner, None);
    let slide = Container::Slide(presentation.slides()[0].id);
    let steps = vec![Step { at: 0, ..Step::disappear(0) }, Step::appear(1)];
    let text = ElementKind::Text(TextBox { body: TextBody::plain(&["Late"]), ..TextBox::default() });
    presentation.push_element(&slide, ElementAttrs { steps, ..ElementAttrs::default() }, text);
    let written = super::write(&presentation, &Options { pages: Pages::Layers, ..Options::default() }).source;
    let last = written.rfind("slides.layer(").map(|at| &written[at..]);
    assert!(last.is_some_and(|layer| layer.contains("foot-credits")), "{written}");
    // Without pictures, no layer is added for them.
    presentation.meta.pictures.clear();
    let without = super::write(&presentation, &Options { pages: Pages::Layers, ..Options::default() });
    assert!(!without.source.contains("foot-credits"));
}

#[test]
fn the_words_under_a_picture_are_clear_of_the_edge_of_its_box() {
    let page = |rotation: f64, covered: Option<Rect>| {
        let mut presentation = Presentation::new();
        presentation.meta = credited(CreditPlace::Under, None).meta;
        let white = SlideAttrs { background: Some(WHITE.into()), ..SlideAttrs::default() };
        let slide = Container::Slide(presentation.push_slide(white));
        let caption = decker_text::Text::plain("The gauge, by the jetty");
        let picture = Picture { source: "tank.png".into(), credit: CreditPlace::Under, caption, ..Picture::default() };
        let picture = PictureBox { picture, mask: Mask::Rounded(0.1), ..PictureBox::default() };
        let mut put = |rect, rotation, kind| {
            let attrs = ElementAttrs { rect, rotation, ..ElementAttrs::default() };
            presentation.push_element(&slide, attrs, kind);
        };
        put(Rect::new(100.0, 100.0, 300.0, 200.0), rotation, ElementKind::Picture(picture));
        if let Some(rect) = covered {
            // White, on a white page: seen only if it hides something.
            put(rect, 0.0, ElementKind::Shape(Shape { fill: Some(WHITE.into()), stroke: None, ..Shape::default() }));
        }
        sound(&presentation, &Options::default()).compiled.png(0, 1.0).expect("a page")
    };
    let (bare, all) = (page(0.0, None), Rect::new(100.0, 295.0, 300.0, 60.0));
    assert_eq!(bare, page(0.0, Some(all)), "the tails of the letters are on the frame");
    assert_ne!(bare, page(0.0, Some(Rect::new(100.0, 280.0, 300.0, 20.0))), "the caption is in the box");
    // The words turn with the picture: upside down, they are over it, clear of the other edge.
    let (turned, all) = (page(180.0, None), Rect::new(100.0, 45.0, 300.0, 60.0));
    assert_eq!(turned, page(180.0, Some(all)), "the tails of the letters are on the frame");
    assert_ne!(turned, page(180.0, Some(Rect::new(100.0, 100.0, 300.0, 20.0))), "the caption is in the box");
}

#[test]
fn a_picture_with_words_under_it_is_smaller_and_not_flatter() {
    let drawn = |caption: &str| {
        let mut presentation = Presentation::new();
        presentation.meta = credited(CreditPlace::Under, None).meta;
        let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let caption = decker_text::Text::plain(caption);
        let picture = Picture { source: "tank.png".into(), credit: CreditPlace::Under, caption, ..Picture::default() };
        let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 300.0, 200.0), ..ElementAttrs::default() };
        let kind = ElementKind::Picture(PictureBox { picture, ..PictureBox::default() });
        presentation.push_element(&slide, attrs, kind);
        let svg = sound(&presentation, &Options::default()).compiled.svg(0).expect("a page");
        let image = svg.split("<image").nth(1).and_then(|rest| rest.split('>').next()).expect("the picture");
        let side = |name: &str| -> f64 {
            let from = image.split(&format!(" {name}=\"")).nth(1).expect("a side");
            from.split('"').next().and_then(|number| number.trim_end_matches("pt").parse().ok()).expect("a number")
        };
        (side("width"), side("height"))
    };
    let (width, height) = drawn("");
    assert!((width / height - 1.5).abs() < 0.01 && height < 190.0 && height > 150.0, "{width} x {height}");
    let (_, lower) =
        drawn("A tank of two metres, seen from the side where the gauge is, on the day of the first storm");
    assert!(lower < height, "{lower} {height}");
}

#[test]
fn the_credits_of_the_corner_are_over_the_slide_number() {
    let mut presentation = credited(CreditPlace::Corner, None);
    let slide = presentation.slides()[0].id;
    let height = |presentation: &Presentation| {
        let slide = presentation.slide(slide).expect("the slide");
        corner_height(presentation, &presentation.look_of(slide).layout, slide)
    };
    assert_eq!(height(&presentation), 0.0);
    let mut write = |place: Rect| {
        let body = TextBody::plain(&["{{slide}}"]);
        let attrs = ElementAttrs { rect: place, ..ElementAttrs::default() };
        let text = ElementKind::Text(TextBox { body, ..TextBox::default() });
        presentation.push_element(&Container::Slide(slide), attrs, text);
        height(&presentation)
    };
    // In the other corner, or higher on the slide, a text is not in the way.
    assert_eq!(write(Rect::new(40.0, 505.0, 300.0, 24.0)), 0.0);
    assert_eq!(write(Rect::new(700.0, 300.0, 200.0, 230.0)), 0.0);
    assert_eq!(write(Rect::new(768.0, 505.0, 144.0, 24.0)), 35.0);
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("over: 35pt"), "{source}");
}
