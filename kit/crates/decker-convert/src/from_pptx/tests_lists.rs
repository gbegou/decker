//! Lists and gradients that go to PowerPoint and come back, and lists as PowerPoint writes them.

use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, LevelStyle, Paragraph, Presentation, Preset, Shape, Size, SlideAttrs,
    TextBody, TextBox, Theme,
};
use decker_text::{Paint, Text};

use super::read;
use crate::pptx::write;

/// A point of a list, numbered or not.
fn point(level: u8, numbers: Option<&str>, words: &str) -> Paragraph {
    Paragraph { bullet: Some(level), numbers: numbers.map(String::from), ..Paragraph::plain(words) }
}

/// A presentation with a theme whose lists have their own signs, on a gradient, and a slide with these points.
fn talk(paragraphs: Vec<Paragraph>) -> Presentation {
    let mut theme = Theme::standard("Sea", Size::default());
    theme.background = Paint::parse("#ffffff to #dde8f4 at 90");
    let body = theme.placeholders.iter_mut().find(|own| own.name == "body").expect("a body");
    body.style.mark = Some("▪".into());
    body.style.levels = vec![
        LevelStyle { size: Some(18.0), color: Paint::parse("accent"), mark: Some("→".into()) },
        LevelStyle { size: Some(14.0), ..LevelStyle::default() },
    ];
    let mut presentation = Presentation::new();
    let layout = Layout::preset_of("Content", Preset::Content, &theme, Size::default());
    presentation.push_theme(theme);
    presentation.push_layout(layout);
    let background = Paint::parse("accent to #ffffff at 45");
    let attrs = SlideAttrs { layout: Some("Content".into()), background, ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(attrs));
    let body = TextBody { paragraphs, ..TextBody::default() };
    let text = TextBox { body, placeholder: Some("body1".into()), ..TextBox::default() };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Text(text));
    let shape = Shape { fill: Paint::parse("accent-25 to quiet at 270"), ..Shape::default() };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Shape(shape));
    presentation
}

/// The presentation as PowerPoint has it, read again.
fn back(presentation: &Presentation) -> Presentation {
    let written = write(presentation, None, std::path::Path::new(".")).expect("written");
    read(&written.bytes).expect("read").presentation
}

/// The points of the list of the slide.
fn points(presentation: &Presentation) -> &TextBody {
    let ElementKind::Text(text) = &presentation.slides()[0].elements[0].kind else { panic!("a text") };
    &text.body
}

#[test]
fn a_numbered_list_goes_to_powerpoint_and_comes_back() {
    let mut fourth = point(0, Some("1."), "Fourth");
    fourth.start = Some(4);
    let presentation = talk(vec![
        point(0, Some("1."), "First"),
        point(1, Some("a)"), "Under it"),
        point(1, Some("a)"), "And this"),
        point(0, Some("1."), "Second"),
        Paragraph { text: Text::plain("Said between"), ..Paragraph::default() },
        fourth,
        point(0, Some("1."), "Fifth"),
        point(1, None, "A sign"),
    ]);
    let back = back(&presentation);
    let body = points(&back);
    assert_eq!(body.paragraphs, points(&presentation).paragraphs);
    assert_eq!(body.counts(), [Some(1), Some(1), Some(2), Some(2), None, Some(4), Some(5), None]);
}

#[test]
fn the_levels_of_a_list_keep_their_look() {
    let presentation = talk(vec![point(1, None, "Under")]);
    let back = back(&presentation);
    let theme = |presentation: &Presentation| {
        let body = presentation.themes()[0].placeholders.iter().find(|own| own.name == "body").cloned();
        body.map(|body| (body.style.mark, body.style.levels))
    };
    assert_eq!(theme(&back), theme(&presentation));
    // The point says no look of its own: it is that of its level.
    assert_eq!(points(&back).paragraphs[0].size, None);
}

#[test]
fn a_gradient_goes_to_powerpoint_and_comes_back() {
    let presentation = talk(vec![point(0, None, "One")]);
    let back = back(&presentation);
    assert_eq!(back.themes()[0].background, presentation.themes()[0].background);
    assert_eq!(back.slides()[0].attrs.background, presentation.slides()[0].attrs.background);
    let fill = |presentation: &Presentation| match &presentation.slides()[0].elements[1].kind {
        ElementKind::Shape(shape) => shape.fill,
        _ => None,
    };
    assert_eq!(fill(&back), fill(&presentation));
}
