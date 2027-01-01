//! Tests of the file format: presentations written and read back.

use std::collections::BTreeSet;

use decker_doc::{
    Align, Author, Credit, CreditPlace, Crop, FileDate, FileMetadata, Merge, Metadata, Picture, PictureInfo, Table,
};
use decker_text::markdown::{self, Names};
use decker_text::{Color, Paint, Text};

use super::{read, write, FormatError};
use crate::animation::{Changes, Easing, Step, Trigger};
use crate::editions::SlideNumbers;
use crate::element::{ElementAttrs, ElementKind};
use crate::geometry::{Point, Rect, Size};
use crate::kinds::{
    CellFill, Formula, Group, Mask, Outline, PictureBox, Play, SymbolList, TableBox, TextBox, TypstBox, Video,
};
use crate::operation::Operation;
use crate::presentation::{Container, Presentation, Settings};
use crate::reveal::{Reveal, RevealBy};
use crate::shape::{Arrowheads, PathNode, Shape, ShapeKind};
use crate::sheets::SlidesPages;
use crate::slide::{Effect, SlideAttrs, Transition};
use crate::style::{Dash, Stroke, Style};
use crate::text::{Paragraph, TextBody, VerticalAlign};
use crate::theme::{Layout, PlaceholderStyle, Preset, Theme};

/// A text from its Markdown.
fn text(source: &str) -> Text {
    markdown::read(source, &Names::default())
}

/// A color from `#rrggbb`.
fn color(hex: &str) -> Color {
    Color::from_hex(hex).unwrap()
}

/// Checks that a presentation is written as `expected` (when given), and that reading it
/// gives it back.
fn check(presentation: &Presentation, expected: Option<&str>) {
    let written = write(presentation).expect("the presentation is written");
    if let Some(expected) = expected {
        assert_eq!(written, expected, "written:\n{written}");
    }
    let back = read(&written, &BTreeSet::new()).expect("the file is read");
    // Ids are not saved: they are given again in the order of the file.
    assert_eq!(back.renumbered(), presentation.renumbered(), "read back from:\n{written}");
}

#[test]
fn a_small_presentation_is_written_as_expected() {
    let mut presentation = Presentation::new();
    presentation.meta.title = text("Why the sea *rises*");
    let attrs = SlideAttrs { layout: Some("Content".into()), section: Some("Tides".into()), ..SlideAttrs::default() };
    let slide = presentation.push_slide(attrs);
    let title = TextBox {
        placeholder: Some("title".into()),
        body: TextBody {
            paragraphs: vec![Paragraph { text: text("The moon *pulls*"), ..Paragraph::default() }],
            ..TextBody::default()
        },
        ..TextBox::default()
    };
    let rect = Rect::new(60.0, 30.0, 840.0, 80.0);
    presentation.push_element(
        &Container::Slide(slide),
        ElementAttrs { rect, ..ElementAttrs::default() },
        ElementKind::Text(title),
    );
    let expected = "\
title = \"Why the sea *rises*\"
width = 960.0
height = 540.0

[[slides]]
layout = \"Content\"
section = \"Tides\"

[[slides.elements]]
type = \"text\"
rect = [60.0, 30.0, 840.0, 80.0]
placeholder = \"title\"

[[slides.elements.paragraphs]]
text = \"The moon *pulls*\"
";
    check(&presentation, Some(expected));
}

#[test]
fn the_title_block_and_settings_come_back() {
    let mut presentation = Presentation::new();
    presentation.meta = Metadata {
        title: text("Tides"),
        authors: vec![Author { name: "Ana".into(), affiliations: vec![0], corresponding: true, ..Author::default() }],
        affiliations: vec!["University of Brest".into()],
        summary: text("We look at the sea.\nThen at the moon."),
        keywords: vec!["tides".into()],
        date: "2026-12-09".into(),
        language: "fr".into(),
        bibliography: vec!["references.bib".into()],
        track_changes: true,
        numbers_on_demand: false,
        hide_authors: true,
        file: FileMetadata {
            title: Some("The sea".into()),
            keywords: Some(Vec::new()),
            date: FileDate::On { year: 2026, month: 12, day: 9 },
            ..FileMetadata::default()
        },
        pictures: vec![PictureInfo {
            file: "figures/wave.png".into(),
            caption: text("A *breaking* wave"),
            credit: Credit { author: "Ana".into(), license: "CC BY 4.0".into(), link: "https://example.org".into() },
            ..PictureInfo::default()
        }],
        ..Metadata::default()
    };
    presentation.settings = Settings {
        size: Size { width: 720.0, height: 540.0 },
        preamble: "#let rho = $ρ$".into(),
        citation_style: "apa".into(),
        pdf_standard: "a-2b".into(),
        pdf_slides: SlidesPages::Clicks,
        slide_numbers: SlideNumbers::Each,
    };
    check(&presentation, None);
}

#[test]
fn themes_and_layouts_come_back() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Ocean", Size::default());
    theme.background = Some(color("#f4f8fb").into());
    theme.style =
        Style { font: Some("Fira Sans".into()), palette: vec![color("#003366"), color("#cc0000")], ..Style::default() };
    theme.placeholders[0].prefix = "{{section}}: ".into();
    theme.elements.push(
        presentation.new_element(ElementAttrs::default(), ElementKind::Typst(TypstBox { source: "#line()".into() })),
    );
    presentation.push_theme(theme);
    let mut layout = Layout::preset("Content", Preset::Content, Size::default());
    layout.theme = Some("Ocean".into());
    layout.hide_theme_elements = true;
    layout.placeholders[1].rect = None;
    layout.placeholders[1].style = PlaceholderStyle {
        color: Some(color("#333333").into()),
        vertical: Some(VerticalAlign::Middle),
        align: Some(Align::Right),
        space_before: Some(4.0),
        space_after: Some(2.5),
        line_spacing: Some(0.9),
        ..PlaceholderStyle::default()
    };
    presentation.push_layout(layout);
    check(&presentation, None);
}

/// A table with a merged cell, a colored cell and a caption.
fn table_box() -> TableBox {
    let mut table = Table::new(2, 2);
    table.rows[0][0] = text("*Depth*");
    table.columns[1].align = Align::Right;
    table.columns[1].width = Some(0.25);
    table.merges.push(Merge { row: 1, column: 0, rows: 1, columns: 2 });
    table.caption = text("The runs");
    let stroke = Some(Stroke::new(color("#000000"), 0.75));
    let fills = vec![CellFill { row: 0, column: 1, color: color("#eeeeee").into() }];
    TableBox { table, fills, stroke, size: Some(14.0), heights: vec![0.25, 0.75], rtl: true }
}

/// A text of two paragraphs, with most of their fields set.
fn body() -> TextBody {
    let paragraph = Paragraph {
        text: text("**Lift** $L = 1/2 rho v^2$"),
        align: Some(Align::Center),
        bullet: Some(1),
        size: Some(18.0),
        font: Some("Lato".into()),
        numbers: Some("a)".into()),
        start: Some(3),
        mark: Some("→".into()),
        rtl: Some(true),
        space_before: Some(6.0),
        space_after: Some(0.0),
        line_spacing: Some(1.5),
        click: Some(2),
        ..Paragraph::default()
    };
    TextBody {
        paragraphs: vec![paragraph, Paragraph::plain("Drag")],
        align: Some(VerticalAlign::Bottom),
        shrink: true,
        no_wrap: true,
        not_bold: true,
    }
}

/// A picture with everything a picture can have on a slide.
fn picture() -> Picture {
    Picture {
        unread: None,
        source: "figures/wave.png".into(),
        caption: text("A wave"),
        label: None,
        alt: "A breaking wave".into(),
        crop: Some(Crop { left: 1.0, bottom: 2.0, right: 3.0, top: 4.0 }),
        credit: CreditPlace::Corner,
        width: None,
    }
}

/// One element of each kind but groups, with most of their fields set.
fn every_kind() -> Vec<ElementKind> {
    let stroke = Some(Stroke { dash: Dash::DashDotted, ..Stroke::new(color("#000000"), 0.75) });
    let body = body();
    let node = PathNode { point: Point { x: 0.0, y: 1.0 }, before: None, after: Some(Point { x: 0.2, y: -0.1 }) };
    vec![
        ElementKind::Text(TextBox {
            placeholder: Some("body".into()),
            body: body.clone(),
            fill: Some(color("#ffffff").into()),
            stroke,
        }),
        ElementKind::Picture(PictureBox {
            picture: picture(),
            mask: Mask::Rounded(0.2),
            flip_horizontal: true,
            flip_vertical: false,
            plate: Some(true),
            opacity: Some(0.4),
        }),
        ElementKind::Picture(PictureBox { mask: Mask::Ellipse, ..PictureBox::default() }),
        ElementKind::Picture(PictureBox { mask: Mask::Path(vec![node]), ..PictureBox::default() }),
        ElementKind::Video(Video {
            source: "clip.mp4".into(),
            poster: Some("clip.png".into()),
            play: Play::OnClick,
            looping: true,
            duration: Some(3.5),
            sound: true,
        }),
        ElementKind::Shape(Shape {
            kind: ShapeKind::Path,
            fill: Some(color("#00ff00").into()),
            stroke,
            body,
            flip: true,
            reverse: true,
            path: vec![node, PathNode::default()],
            closed: true,
            heads: Arrowheads::Both,
            area: Some(Rect::new(0.25, 0.5, 0.5, 0.5)),
        }),
        ElementKind::Table(table_box()),
        ElementKind::Formula(Formula {
            source: "E = m c^2".into(),
            size: Some(30.0),
            color: Some(color("#123456").into()),
            alt: "energy".into(),
        }),
        ElementKind::Typst(TypstBox { source: "#import \"@preview/cetz:0.3.4\"\n#cetz.canvas({})".into() }),
        ElementKind::Outline(Outline {
            size: Some(20.0),
            color: None,
            highlight: Some(color("#ff0000").into()),
            subsections: false,
        }),
        ElementKind::Outline(Outline::default()),
    ]
}

#[test]
fn every_kind_of_element_comes_back_with_its_attributes() {
    let mut presentation = Presentation::new();
    let transition = Transition { effect: Effect::Fade, duration: 0.5 };
    let slide = presentation.push_slide(SlideAttrs {
        name: "first".into(),
        background: Some(color("#101010").into()),
        transition,
        only: vec!["talk".into()],
        ..SlideAttrs::default()
    });
    let step = Step {
        at: 2,
        changes: Changes {
            rect: Some(Rect::new(1.0, 2.0, 3.0, 4.0)),
            rotation: Some(90.0),
            opacity: Some(0.5),
            fill: Some(color("#ff00ff").into()),
            color: Some(color("#00ffff").into()),
        },
        duration: 1.0,
        delay: 0.25,
        easing: Easing::Linear,
        trigger: Trigger::After,
        order: 3,
        ..Step::default()
    };
    for (rank, kind) in every_kind().into_iter().enumerate() {
        let offset = rank as f64;
        let attrs = ElementAttrs {
            name: format!("element {rank}"),
            rect: Rect::new(offset, 2.0 * offset, 100.0, 50.5),
            rotation: offset * 10.0,
            steps: vec![Step::appear(1), step.clone()],
            reveal: [RevealBy::Paragraphs, RevealBy::Rows, RevealBy::Columns, RevealBy::Steps(4)]
                .get(rank % 5)
                .map(|by| Reveal { by: *by, from: 1 }),
            language: (rank % 2 == 1).then(|| "fr-CA".to_string()),
            locked: rank % 3 == 0,
            hidden: rank % 4 == 1,
            ..ElementAttrs::default()
        };
        presentation.push_element(&Container::Slide(slide), attrs, kind);
    }
    check(&presentation, None);
}

#[test]
fn groups_and_notes_come_back() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let inner = presentation.new_element(
        ElementAttrs { rect: Rect::new(0.0, 0.0, 0.5, 1.0), ..ElementAttrs::default() },
        ElementKind::Formula(Formula::default()),
    );
    let nested = presentation.new_element(ElementAttrs::default(), ElementKind::Group(Group { elements: vec![inner] }));
    let outer = ElementKind::Group(Group { elements: vec![nested] });
    presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), outer);
    let notes =
        Operation::ReplaceNotes { slide, start: 0, end: 0, with: text("Say hello.\nThen show the [@knuth1984] book.") };
    presentation.apply(notes).unwrap();
    check(&presentation, None);
}

#[test]
fn what_cannot_be_read_says_why() {
    let cases = [
        ("width = 1.0\nheight = 1.0\n[[slides]]\nname = 3\n", "line 4"),
        ("width = 1.0\nheight = 1.0\n[[slides]]\nbackground = \"red\"\n", "the color \"red\" cannot be read"),
        ("width = 1.0\nheight = 1.0\n[[slides]]\n[[slides.elements]]\ntype = \"sound\"\nrect = [0, 0, 1, 1]\n", "the type \"sound\""),
        ("width = 1.0\nheight = 1.0\n[[slides]]\n[[slides.elements]]\ntype = \"picture\"\nrect = [0, 0, 1, 1]\nmask = \"star\"\n", "the mask \"star\""),
    ];
    for (source, message) in cases {
        let error: FormatError = read(source, &BTreeSet::new()).unwrap_err();
        assert!(error.to_string().contains(message), "{error} should say {message}");
    }
}

#[test]
fn a_table_written_without_its_columns_keeps_its_words() {
    let source = "[[slides]]\n[[slides.elements]]\ntype = \"table\"\nrows = [[\"Run\", \"Seen\"], [\"1\"]]\n";
    let found = read(source, &BTreeSet::new()).expect("read");
    let ElementKind::Table(found) = &found.slides()[0].elements[0].kind else { panic!("a table") };
    assert_eq!((found.table.columns.len(), found.table.rows[0][1].to_plain()), (2, String::from("Seen")));
    assert_eq!(found.table.rows[1].len(), 2, "a short row is filled");
}

#[test]
fn an_acronym_is_told_from_a_citation() {
    let source = "width = 1.0\nheight = 1.0\n[[slides]]\nnotes = \"@cfd and @knuth1984\"\n";
    let acronyms = BTreeSet::from(["cfd".to_string()]);
    let presentation = read(source, &acronyms).unwrap();
    let kinds: Vec<&str> = presentation.slides()[0]
        .notes
        .inlines()
        .iter()
        .map(|inline| match &inline.kind {
            decker_text::InlineKind::Acronym(_) => "acronym",
            decker_text::InlineKind::Citation(_) => "citation",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["acronym", "other", "citation"]);
}

#[test]
fn the_editions_and_the_tags_of_the_slides_are_written_and_come_back() {
    let mut presentation = Presentation::new();
    for only in ["", "talk", "talk short"] {
        presentation.push_slide(SlideAttrs { only: decker_doc::tags_in([only]), ..SlideAttrs::default() });
    }
    let shows = vec!["short".to_string()];
    let short = decker_doc::Edition { id: "short".into(), name: "Short version".into(), shows, ..Default::default() };
    presentation.meta.editions = vec![short];
    let expected = "\
format = 7
width = 960.0
height = 540.0

[editions.short]
name = \"Short version\"
shows = [\"short\"]

[[slides]]

[[slides]]
only = [\"talk\"]

[[slides]]
only = [\"talk\", \"short\"]
";
    check(&presentation, Some(expected));
}

#[test]
fn a_presentation_painted_with_its_theme_says_its_format_first() {
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let first = |presentation: &Presentation| {
        let written = write(presentation).expect("written");
        assert_eq!(read(&written, &BTreeSet::new()).expect("read").renumbered(), presentation.renumbered());
        written.lines().next().unwrap_or_default().to_string()
    };
    let shape = |fill: &str| ElementKind::Shape(Shape { fill: Paint::parse(fill), ..Shape::default() });
    presentation.push_element(&slide, ElementAttrs::default(), shape("#1f4e8c"));
    assert_eq!(first(&presentation), "width = 960.0", "every decker reads it");
    let mut toned = presentation.clone();
    let group = Group { elements: vec![toned.new_element(ElementAttrs::default(), shape("accent+40"))] };
    toned.push_element(&slide, ElementAttrs::default(), ElementKind::Group(group));
    assert_eq!(first(&toned), "format = 3");
    let mut blended = presentation.clone();
    blended.push_element(&slide, ElementAttrs::default(), shape("#1f4e8c to #ffffff at 90"));
    assert_eq!(first(&blended), "format = 4");
    let mut numbered = presentation.clone();
    let paragraphs = vec![Paragraph { bullet: Some(0), numbers: Some("1.".into()), ..Paragraph::plain("x") }];
    let body = TextBody { paragraphs, ..TextBody::default() };
    numbered.push_element(&slide, ElementAttrs::default(), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    assert_eq!(first(&numbered), "format = 4");
    let mut dashed = presentation.clone();
    let stroke = Some(Stroke { dash: Dash::Dashed, ..Stroke::new(color("#000000"), 1.0) });
    dashed.push_element(&slide, ElementAttrs::default(), ElementKind::Shape(Shape { stroke, ..Shape::default() }));
    assert_eq!(first(&dashed), "format = 5");
    let mut spaced = presentation.clone();
    let body = TextBody {
        paragraphs: vec![Paragraph { space_after: Some(6.0), ..Paragraph::plain("x") }],
        ..TextBody::default()
    };
    spaced.push_element(&slide, ElementAttrs::default(), ElementKind::Text(TextBox { body, ..TextBox::default() }));
    assert_eq!(first(&spaced), "format = 5");
    let mut counted = presentation.clone();
    counted.settings.slide_numbers = SlideNumbers::Each;
    assert_eq!(first(&counted), "format = 5");
    let mut listed = presentation.clone();
    listed.push_element(&slide, ElementAttrs::default(), ElementKind::Symbols(SymbolList::default()));
    assert_eq!(first(&listed), "format = 6");
    assert_eq!(read(&write(&listed).expect("written"), &BTreeSet::new()).expect("read"), listed);
    let mut plated = presentation.clone();
    let picture = PictureBox { plate: Some(false), ..PictureBox::default() };
    plated.push_element(&slide, ElementAttrs::default(), ElementKind::Picture(picture));
    assert_eq!(first(&plated), "format = 3");
    presentation
        .push_theme(Theme { style: Style { quiet: Some(color("#565e70")), ..Style::default() }, ..Theme::default() });
    assert_eq!(first(&presentation), "format = 3");
}

#[test]
fn a_file_of_a_newer_decker_is_refused_with_what_to_do() {
    for more in ["", "sparkle = true\n"] {
        let source = format!("# A talk\nformat = 8\n{more}width = 960.0\nheight = 540.0\n");
        let said = read(&source, &BTreeSet::new()).expect_err("too new").to_string();
        assert!(said.contains("newer version of decker (format 8). Update decker"), "{said}");
    }
    let said = read("format = 3\nwidth = \"wide\"\n", &BTreeSet::new()).expect_err("a wrong value").to_string();
    assert!(said.contains("line 2"), "{said}");
}

#[test]
fn an_empty_line_in_the_notes_is_kept() {
    let source =
        "width = 1.0\nheight = 1.0\n[[slides]]\nnotes = \"\"\"\nStart with\nthe tank.\n\nThen *pause*.\n\"\"\"\n";
    let presentation = read(source, &BTreeSet::new()).expect("a presentation");
    assert_eq!(presentation.slides()[0].notes.to_plain(), "Start with the tank.\n\nThen pause.");
    check(&presentation, None);
    // Empty lines more, at the start or between, stay too.
    for typed in ["One.\n\n\nTwo.", "\nOne.\nTwo.", "One.\n\n\n\nTwo.\nThree."] {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let notes = Operation::ReplaceNotes { slide, start: 0, end: 0, with: Text::plain(typed) };
        presentation.apply(notes).expect("set");
        check(&presentation, None);
    }
}
