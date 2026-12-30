//! Lists and gradients that go to PowerPoint and come back, and lists as PowerPoint writes them.

use decker_doc::{Align, Asked, Table};
use decker_slides::{
    cell, Container, ElementAttrs, ElementKind, Layout, LevelStyle, Paragraph, Presentation, Preset, Rect, Shape, Size,
    SlideAttrs, SlidesPdf, TableBox, TextBody, TextBox, Theme,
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
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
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

#[test]
fn a_point_has_a_sign_of_its_own() {
    let marked = |level, mark: &str, words: &str| Paragraph { mark: Some(mark.into()), ..point(level, None, words) };
    let presentation = talk(vec![marked(0, "✓", "Done"), marked(1, "◆", "Under it"), point(0, None, "Usual")]);
    assert_eq!(points(&back(&presentation)), points(&presentation));
    // The sign of the level is not said again.
    let presentation = talk(vec![marked(0, "▪", "Usual")]);
    assert_eq!(points(&back(&presentation)).paragraphs[0].mark, None);
}

/// The table of the slide.
fn table_of(presentation: &Presentation) -> &TableBox {
    let elements = &presentation.slides()[0].elements;
    let table = elements.iter().find_map(|element| match &element.kind {
        ElementKind::Table(table) => Some(table),
        _ => None,
    });
    table.expect("a table")
}

#[test]
fn a_table_keeps_the_lists_of_its_cells_and_the_heights_of_its_rows() {
    let mut presentation = talk(vec![]);
    let mut table = Table::new(2, 1);
    let points = vec![
        Paragraph::plain("Waves"),
        point(0, Some("a)"), "deep"),
        point(1, None, "wide"),
        point(0, Some("a)"), "calm"),
    ];
    table.rows[1][0] = cell::joined(points);
    let boxed = TableBox { table, heights: vec![0.2, 0.8], size: Some(14.0), ..TableBox::default() };
    let slide = Container::Slide(presentation.slides()[0].id);
    let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 300.0, 200.0), ..ElementAttrs::default() };
    presentation.push_element(&slide, attrs, ElementKind::Table(boxed.clone()));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let xml = String::from_utf8_lossy(&crate::pptx::tests::parts(&written.bytes)["ppt/slides/slide1.xml"]).into_owned();
    assert!(xml.contains("<a:buAutoNum type=\"alphaLcParenR\"/>") && xml.contains("<a:t>deep</a:t>"), "{xml}");
    let back = back(&presentation);
    let found = table_of(&back);
    assert_eq!(found.table.rows[1][0].to_plain(), "Waves\na) deep\n\u{2003}– wide\nb) calm");
    let heights: Vec<f64> = found.heights.iter().map(|height| (height * 100.0).round()).collect();
    assert_eq!(heights, [20.0, 80.0]);
}

#[test]
fn a_paragraph_keeps_its_side_and_the_way_it_is_written() {
    let aligned = |align, words: &str| Paragraph { align, ..point(0, None, words) };
    let presentation = talk(vec![
        aligned(None, "Usual"),
        aligned(Some(Align::Right), "שלום"),
        aligned(Some(Align::Left), "שלום"),
        aligned(Some(Align::Center), "Middle"),
    ]);
    assert_eq!(points(&back(&presentation)), points(&presentation));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let xml = String::from_utf8_lossy(&crate::pptx::tests::parts(&written.bytes)["ppt/slides/slide1.xml"]).into_owned();
    assert_eq!(xml.matches("algn=\"r\" rtl=\"1\"").count(), 1, "{xml}");
    assert_eq!(xml.matches("algn=\"l\" rtl=\"1\"").count(), 1, "{xml}");
}

#[test]
fn a_text_on_the_left_of_a_centered_placeholder_stays_there() {
    let mut presentation = talk(vec![Paragraph { align: Some(Align::Left), ..Paragraph::plain("Left") }]);
    let mut layout = presentation.layouts()[0].clone();
    layout.placeholders.iter_mut().for_each(|own| own.style.align = Some(Align::Center));
    presentation.apply(decker_slides::Operation::SetLayout { name: layout.name.clone(), layout }).unwrap();
    assert_eq!(points(&back(&presentation)).paragraphs[0].align, Some(Align::Left));
}

#[test]
fn a_paragraph_goes_the_way_the_file_says() {
    let own = |rtl, words: &str| Paragraph { rtl, ..point(0, None, words) };
    // "The Navier equations", in Arabic: from the right though it starts in Latin letters. A name in a Hebrew
    // alphabet quoted in an English slide goes from the left.
    let mut presentation = talk(vec![
        own(Some(true), "Navier معادلات"),
        own(Some(true), "1822"),
        own(Some(false), "שלום is a word"),
        own(None, "معادلات Navier"),
    ]);
    let sides = |found: &Presentation| points(found).paragraphs.iter().map(|one| one.rtl).collect::<Vec<_>>();
    assert_eq!(sides(&back(&presentation)), [Some(true), Some(true), Some(false), None]);
    // A cell says it with a mark that is not seen, once however often it goes.
    let mut table = Table::new(1, 1);
    table.rows[0][0] = cell::joined(points(&presentation).paragraphs.clone());
    assert_eq!(
        table.rows[0][0].to_plain(),
        "• \u{200F}Navier معادلات\n• \u{200F}1822\n• \u{200E}שלום is a word\n• معادلات Navier"
    );
    let slide = Container::Slide(presentation.slides()[0].id);
    let boxed = TableBox { table: table.clone(), ..TableBox::default() };
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Table(boxed));
    assert_eq!(table_of(&back(&presentation)).table.rows, table.rows);
}
