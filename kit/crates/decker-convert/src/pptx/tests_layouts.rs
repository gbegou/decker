//! What a slide takes from its layout and its theme, and what PowerPoint cannot work out by itself: the
//! section in a footer, the look of a title, citations, films.

use decker_doc::{Align, Asked, Table};
use decker_slides::{
    Changes, Container, ElementAttrs, ElementKind, Layout, Placeholder, PlaceholderStyle, Play, Presentation, Rect,
    References, SlideAttrs, SlidesPdf, Step, TableBox, TextBody, TextBox, Theme, VerticalAlign, Video,
};
use decker_text::{Citation, CitationItem, Color, Inline, InlineKind, Text};

use super::tests::{part, parts, PICTURE};
use super::{write, Written};

/// The color of the accent and of the titles of these tests.
const BLUE: Color = Color { red: 0x0b, green: 0x6e, blue: 0x99 };

/// A presentation with a theme (a footer, a title in blue), a layout that only names the theme, and two
/// slides on it, the second in another section.
fn talk() -> Presentation {
    let mut presentation = Presentation::new();
    presentation.meta.title = Text::plain("Tides");
    let style = PlaceholderStyle {
        size: Some(40.0),
        color: Some(BLUE.into()),
        align: Some(Align::Center),
        vertical: Some(VerticalAlign::Middle),
        ..PlaceholderStyle::default()
    };
    let title = Placeholder { name: "title".into(), rect: Some(at(0.0, 0.0).rect), style, ..Placeholder::default() };
    let mut theme = Theme { name: "Ocean".into(), placeholders: vec![title], ..Theme::default() };
    theme.style.accent = Some(BLUE);
    presentation.push_theme(theme);
    let footer = text(&["{{section}}: {{slide}} / {{slides}}, {{presentation}}"]);
    presentation.push_element(&Container::Theme("Ocean".into()), at(0.0, 500.0), footer);
    presentation.push_element(
        &Container::Theme("Ocean".into()),
        at(0.0, 400.0),
        text(&["{{presentation}} {{slides}}"]),
    );
    let layout = Layout { name: "Plain".into(), theme: Some("Ocean".into()), ..Layout::default() };
    presentation.push_layout(layout);
    for section in ["Moon", "Sun"] {
        let attrs = SlideAttrs { layout: Some("Plain".into()), section: Some(section.into()), ..SlideAttrs::default() };
        let slide = presentation.push_slide(attrs);
        let mut title = TextBox { body: TextBody::plain(&["Pulls"]), ..TextBox::default() };
        title.placeholder = Some("title".into());
        presentation.push_element(&Container::Slide(slide), at(0.0, 0.0), ElementKind::Text(title));
    }
    presentation
}

/// A place on a slide.
fn at(x: f64, y: f64) -> ElementAttrs {
    ElementAttrs { rect: Rect::new(x, y, 300.0, 50.0), ..ElementAttrs::default() }
}

/// A text box of plain lines.
fn text(lines: &[&str]) -> ElementKind {
    ElementKind::Text(TextBox { body: TextBody::plain(lines), ..TextBox::default() })
}

/// The second slide of a presentation.
fn second(presentation: &Presentation) -> Container {
    Container::Slide(presentation.slides()[1].id)
}

/// The codes of what was reported.
fn codes(written: &Written) -> Vec<&str> {
    written.diagnostics.iter().map(|one| one.code).collect()
}

#[test]
fn a_footer_with_the_section_is_on_each_slide_and_the_rest_in_the_master() {
    let written =
        write(&talk().printed(SlidesPdf::Everything, Asked::default()).expect("slides"), std::path::Path::new("."))
            .expect("written");
    let parts = parts(&written.bytes);
    let master = part(&parts, "ppt/slideMasters/slideMaster1.xml");
    assert!(master.contains("<a:t>Tides 2</a:t>") && !master.contains("{{"), "{master}");
    for (rank, section) in ["Moon", "Sun"].into_iter().enumerate() {
        let slide = part(&parts, &format!("ppt/slides/slide{}.xml", rank + 1));
        assert!(slide.contains(&format!("<a:t>{section}: </a:t>")), "{slide}");
        assert!(slide.contains("type=\"slidenum\"") && slide.contains("<a:t> / 2, Tides</a:t>"), "{slide}");
        assert!(!slide.contains("{{"), "{slide}");
    }
    assert_eq!(codes(&written), ["pptx.variables"]);
}

#[test]
fn a_title_only_the_theme_has_is_a_title_with_its_look() {
    let written =
        write(&talk().printed(SlidesPdf::Everything, Asked::default()).expect("slides"), std::path::Path::new("."))
            .expect("written");
    let parts = parts(&written.bytes);
    let layout = part(&parts, "ppt/slideLayouts/slideLayout1.xml");
    assert!(layout.contains("type=\"title\"") && layout.contains("sz=\"4000\""), "{layout}");
    let slide = part(&parts, "ppt/slides/slide1.xml");
    assert!(slide.contains("<p:ph type=\"title\"/>"), "{slide}");
    assert!(slide.contains("anchor=\"ctr\"") && slide.contains("algn=\"ctr\""), "{slide}");
    // Text that fills no placeholder has the size of the PDF.
    assert!(part(&parts, "ppt/presentation.xml").contains("<a:lvl1pPr><a:defRPr sz=\"2000\">"));
}

#[test]
fn the_header_of_a_table_has_the_accent_and_bold_white_text() {
    let mut presentation = talk();
    let mut table = Table::new(2, 1);
    table.rows = vec![vec![Text::plain("Depth")], vec![Text::plain("1 m")]];
    table.header_rows = 1;
    let slide = second(&presentation);
    presentation.push_element(&slide, at(0.0, 100.0), ElementKind::Table(TableBox { table, ..TableBox::default() }));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide2.xml");
    let (head, rest) = slide.split_once("Depth").expect("the header");
    assert!(head.contains(" b=\"1\"") && head.contains("<a:srgbClr val=\"FFFFFF\"/>"), "{head}");
    assert!(rest.contains("<a:schemeClr val=\"accent1\"/></a:solidFill></a:tcPr>"), "{rest}");
    // It comes back as a header, without the color decker gives it by itself.
    let back = crate::from_pptx::read(&written.bytes).expect("read").presentation;
    let ElementKind::Table(table) = &back.slides()[1].elements.last().expect("the table").kind else {
        panic!("a table");
    };
    assert_eq!((table.table.header_rows, table.fills.len()), (1, 0));
    assert_eq!(table.table.rows[0][0], Text::plain("Depth"));
}

#[test]
fn citations_are_numbers_and_the_list_is_written_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let works = "@book{b, author={Lamb, H.}, title={Waves}, year={1932}}";
    std::fs::write(folder.path().join("works.bib"), works).expect("written");
    let mut presentation = talk();
    presentation.meta.bibliography = vec!["works.bib".into()];
    let slide = second(&presentation);
    let item = |key: &str| CitationItem { key: key.into(), prefix: String::new(), locator: String::new() };
    let citation = Citation { items: vec![item("b"), item("lost")], form: decker_text::CitationForm::Parenthetical };
    let mut body = TextBody::plain(&["Known "]);
    body.paragraphs[0].text.append(Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))]));
    presentation.push_element(&slide, at(0.0, 100.0), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    presentation.push_element(&slide, at(0.0, 200.0), ElementKind::References(References::default()));
    presentation.push_element(&slide, at(0.0, 300.0), ElementKind::References(References::default()));
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder.path())
        .expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide2.xml");
    assert!(slide.contains("<a:t>[1, ?lost]</a:t>"), "{slide}");
    assert_eq!(slide.matches("H. Lamb").count(), 1, "{slide}");
    assert!(slide.contains(" i=\"1\"") && slide.contains("Waves"), "the title in italics: {slide}");
    assert_eq!(codes(&written), ["pptx.variables", "pptx.citation", "pptx.references"]);
}

#[test]
fn a_film_goes_in_the_file_and_plays_when_it_is_shown() {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("wave.mp4"), b"film").expect("written");
    std::fs::write(folder.path().join("dot.png"), PICTURE).expect("written");
    let mut presentation = talk();
    let slide = second(&presentation);
    let film = Video { source: "wave.mp4".into(), looping: true, ..Video::default() };
    let shown_later =
        |opacity, at| Step { at, changes: Changes { opacity: Some(opacity), ..Changes::default() }, ..Step::default() };
    let later = ElementAttrs { steps: vec![shown_later(0.0, 0), shown_later(1.0, 1)], ..at(0.0, 200.0) };
    let clicked =
        Video { play: Play::OnClick, sound: true, poster: Some("dot.png".into()), looping: false, ..film.clone() };
    presentation.push_element(&slide, at(0.0, 100.0), ElementKind::Video(film.clone()));
    presentation.push_element(&slide, later, ElementKind::Video(film));
    presentation.push_element(&slide, at(0.0, 300.0), ElementKind::Video(clicked));
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder.path())
        .expect("written");
    let files = parts(&written.bytes);
    assert_eq!(files.keys().filter(|name| name.ends_with(".mp4")).count(), 1, "the film is in the file once");
    assert!(part(&files, "[Content_Types].xml").contains("ContentType=\"video/mp4\""));
    let slide = part(&files, "ppt/slides/slide2.xml");
    assert_eq!(slide.matches("<a:videoFile").count(), 3, "{slide}");
    // One plays with the slide, one with the click that shows it, one when the presenter asks.
    assert_eq!(slide.matches("playFrom(0.0)").count(), 2, "{slide}");
    assert_eq!(slide.matches("evt=\"onBegin\"").count(), 1, "{slide}");
    assert_eq!((slide.matches(" mute=\"1\"").count(), slide.matches("repeatCount").count()), (2, 2), "{slide}");
    let back = crate::from_pptx::read(&written.bytes).expect("read").presentation;
    let films = back.slides()[1].elements.iter().filter(|one| matches!(one.kind, ElementKind::Video(_))).count();
    assert_eq!(films, 3, "they come back as videos");
}

#[test]
fn a_draft_does_not_count_in_the_numbers_written() {
    let mut presentation = talk();
    let mut attrs = presentation.slides()[0].attrs.clone();
    attrs.only = vec!["draft".into()];
    let slide = presentation.slides()[0].id;
    presentation.apply(decker_slides::Operation::SetSlideAttrs { slide, attrs }).expect("changed");
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    // PowerPoint would say 2: the draft is a hidden slide of the file. The PDF has only one slide.
    let slide = part(&parts(&written.bytes), "ppt/slides/slide2.xml");
    assert!(slide.contains("<a:t>1</a:t>") && slide.contains("<a:t> / 1, Tides</a:t>"), "{slide}");
    assert!(!slide.contains("slidenum"), "{slide}");
}
