//! Tests of the colors of the theme on the pages: a role is drawn as the color it is there.

use decker_doc::Table;
use decker_slides::{
    Container, ElementAttrs, ElementKind, Formula, Layout, Paragraph, PictureBox, Presentation, Preset, Rect, Shape,
    Size, SlideAttrs, TableBox, TextBody, TextBox, Theme,
};
use decker_text::{CharStyle, Color, Inline, InlineKind, Math, Paint, Role, Text};

use super::tests::{sound, WAVE};
use super::{write, Options};

/// A color from its digits.
fn color(hex: &str) -> Color {
    Color::from_hex(hex).expect("a color")
}

/// A slide with a shape of the accent, a word of the first color of the palette and a table with a
/// header, under a dark theme whose accent is light.
fn night() -> Presentation {
    let mut theme = Theme::standard("Night", Size::default());
    theme.background = Some(color("#111c2e").into());
    (theme.style.color, theme.style.accent) = (Some(color("#f2f4f8")), Some(color("#6db3f2")));
    theme.style.palette = vec![color("#f2b84b")];
    let layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    let mut presentation = Presentation::new();
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    let attrs = SlideAttrs { layout: Some("Content".into()), ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(attrs));
    let at = |y| ElementAttrs { rect: Rect::new(60.0, y, 300.0, 100.0), ..ElementAttrs::default() };
    let word = CharStyle { color: Some(Paint::Theme(Role::Color1)), ..CharStyle::default() };
    let mut shape = Shape { fill: Some(Paint::Theme(Role::Accent)), ..Shape::default() };
    shape.body.paragraphs = vec![decker_slides::Paragraph { text: Text::styled("Tide", word), ..Default::default() }];
    presentation.push_element(&slide, at(60.0), ElementKind::Shape(shape));
    let mut table = Table::new(2, 1);
    table.rows = vec![vec![Text::plain("Depth")], vec![Text::plain("1 m")]];
    table.header_rows = 1;
    let table = TableBox { table, ..TableBox::default() };
    presentation.push_element(&slide, at(200.0), ElementKind::Table(table));
    presentation
}

/// The Typst source of a presentation.
fn source(presentation: &Presentation) -> String {
    write(presentation, &Options::default()).source
}

#[test]
fn a_formula_has_the_colors_of_the_theme_in_a_text_and_on_its_own() {
    let mut presentation = night();
    let slide = Container::Slide(presentation.slides()[0].id);
    let part = "x + text(fill: #theme.accent, y^2)";
    let math = |source: &str| InlineKind::Math(Math { source: source.into() });
    let text = Text::from_inlines(vec![Inline { kind: math(part), ..Inline::run("", CharStyle::default()) }]);
    let body = TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() };
    let at = |y| ElementAttrs { rect: Rect::new(60.0, y, 300.0, 60.0), ..ElementAttrs::default() };
    presentation.push_element(&slide, at(320.0), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let formula = Formula { source: part.into(), ..Formula::default() };
    presentation.push_element(&slide, at(400.0), ElementKind::Formula(formula));
    let written = source(&presentation);
    assert_eq!(written.matches("text(fill: #rgb(\"#6db3f2\"), y^2)").count(), 2, "{written}");
    sound(&presentation, &Options::default());
}

#[test]
fn what_is_painted_with_the_theme_follows_it() {
    let mut presentation = night();
    let before = source(&presentation);
    assert!(before.contains("fill: rgb(\"#6db3f2\")"), "{before}");
    assert!(before.contains("text(fill: rgb(\"#f2b84b\")"), "{before}");
    let mut theme = presentation.themes()[0].clone();
    (theme.style.accent, theme.style.palette) = (Some(color("#aa3355")), vec![color("#33aa55")]);
    presentation.push_theme(theme);
    let after = source(&presentation);
    assert!(after.contains("fill: rgb(\"#aa3355\")") && after.contains("text(fill: rgb(\"#33aa55\")"), "{after}");
    assert!(!after.contains("#6db3f2") && !after.contains("#f2b84b"), "{after}");
}

#[test]
fn the_header_of_a_table_is_read_on_a_light_accent() {
    let mut presentation = night();
    assert!(source(&presentation).contains("head: rgb(\"#111c2e\")"), "the background of the theme");
    let mut theme = presentation.themes()[0].clone();
    theme.style.accent = Some(color("#1f4e8c"));
    presentation.push_theme(theme);
    assert!(!source(&presentation).contains("head: "), "white on a dark accent, as ever");
}

#[test]
fn a_figure_stands_on_a_white_plate_on_a_dark_slide_unless_it_is_told_not_to() {
    let plated = |dark: bool, plate: Option<bool>, on_slide: bool| {
        let mut presentation = night();
        if !dark {
            let mut theme = presentation.themes()[0].clone();
            theme.background = None;
            presentation.push_theme(theme);
        }
        let picture = decker_doc::Picture { source: "tank.png".into(), ..Default::default() };
        let picture = ElementKind::Picture(PictureBox { picture, plate, ..PictureBox::default() });
        let place = Container::Slide(presentation.slides()[0].id);
        let place = if on_slide { place } else { Container::Layout("Content".into()) };
        presentation.push_element(&place, ElementAttrs::default(), picture);
        source(&presentation).contains("plate: true")
    };
    assert!(plated(true, None, true) && !plated(false, None, true));
    assert!(!plated(true, Some(false), true) && plated(false, Some(true), true));
    assert!(!plated(true, None, false), "a logo of the layout was made for it");
}

#[test]
fn what_is_seen_through_and_every_form_of_gradient_typeset() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let mut fill = |paint: &str| {
        let shape = Shape { fill: Some(Paint::parse(paint).expect(paint)), ..Shape::default() };
        let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 90.0, 40.0), ..ElementAttrs::default() };
        presentation.push_element(&slide, attrs, ElementKind::Shape(shape));
    };
    // A gradient whose colors are not at the ends, and one from outside of the shape.
    fill("#ff0000/40");
    fill("accent 10% to text/50 60% at 30");
    fill("#ffffff to accent/0 around 50 -80");
    // Pictures seen through are drawn by an SVG made for each.
    for source in ["tank.png", WAVE.0] {
        let picture = decker_doc::Picture { source: source.into(), ..Default::default() };
        let picture = PictureBox { picture, opacity: Some(0.4), ..PictureBox::default() };
        let attrs = ElementAttrs { rect: Rect::new(10.0, 90.0, 90.0, 40.0), ..ElementAttrs::default() };
        presentation.push_element(&slide, attrs, ElementKind::Picture(picture));
    }
    let typeset = sound(&presentation, &Options::default());
    let page = typeset.compiled.svg(0).expect("a page");
    assert!(page.matches("opacity=\"0.4").count() + page.matches("data:image").count() >= 2, "{page}");
    let source = typeset.written.source;
    assert!(source.contains("opacity: 0.4"), "{source}");
    assert!(source.contains("rgb(\"#ff000066\")"), "{source}");
    assert!(source.contains("slides.blend((rgb(\"#1f4e8c\"), 10%), (rgb(\"#0000007f\"), 60%), angle: 30)"), "{source}");
    let around = "slides.blend((rgb(\"#ffffff\"), 0%), (rgb(\"#1f4e8c00\"), 100%), around: (50%, (-80%)))";
    assert!(source.contains(around), "{source}");
}

#[test]
fn a_cropped_picture_stays_in_its_box() {
    let page = |covered: bool| {
        let mut presentation = Presentation::new();
        let white = SlideAttrs { background: Some(decker_slides::WHITE.into()), ..SlideAttrs::default() };
        let slide = Container::Slide(presentation.push_slide(white));
        let crop = Some(decker_doc::Crop { left: 20.0, right: 20.0, ..Default::default() });
        let picture = decker_doc::Picture { source: "tank.png".into(), crop, ..Default::default() };
        let picture = ElementKind::Picture(PictureBox { picture, ..PictureBox::default() });
        let at = |x: f64| ElementAttrs { rect: Rect::new(x, 100.0, 300.0, 200.0), ..ElementAttrs::default() };
        presentation.push_element(&slide, at(0.0), picture);
        if covered {
            // White, on a white page: seen only if it hides something of the picture.
            let white = Shape { fill: Some(decker_slides::WHITE.into()), stroke: None, ..Shape::default() };
            presentation.push_element(&slide, at(300.0), ElementKind::Shape(white));
        }
        sound(&presentation, &Options::default()).compiled.png(0, 0.25)
    };
    assert!(page(false).is_some());
    assert_eq!(page(false), page(true));
}
