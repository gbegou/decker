//! Tests of the colors of the theme on the pages: a role is drawn as the color it is there.

use decker_doc::Table;
use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, PictureBox, Presentation, Preset, Rect, Shape, Size, SlideAttrs,
    TableBox, Theme,
};
use decker_text::{CharStyle, Color, Paint, Role, Text};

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
