//! Tests of the presentation path: each kind of element is written, compiles, and is
//! where it should be.

use decker_doc::{Crop, Picture, Severity, Table};
use decker_slides::{
    Changes, Container, ElementAttrs, ElementId, ElementKind, Formula, Group, Layout, Mask, Outline, Paragraph,
    PathNode, PictureBox, Placeholder, PlaceholderStyle, Point, Presentation, Rect, References, Shape, ShapeKind,
    SlideAttrs, SlideId, Step, Stroke, TableBox, TextBody, TextBox, Theme, TypstBox, Video,
};
use decker_text::{Color, Inline, Text};

use super::{frames, hit, typeset, write, Options, Pages, Typeset};
use crate::{Engine, Files};

/// The picture the tests place.
const TANK: &[u8] = include_bytes!("../../tests/samples/tank.png");
/// A drawing, whose name has signs that mean something in an SVG.
pub(super) const WAVE: (&str, &str) = (
    "a & b's 50%.svg",
    "<?xml version='1.0'?><svg xmlns='http://www.w3.org/2000/svg' width='40' height='30'><path d='M0 0 L9 9 L0 9'/></svg>",
);

/// The rectangle most tests place their element in.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 200.0);

/// A presentation of one slide holding one element, and the ids of both.
fn one(kind: ElementKind) -> (Presentation, SlideId, ElementId) {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let attrs = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    let id = presentation.push_element(&Container::Slide(slide), attrs, kind).unwrap();
    (presentation, slide, id)
}

/// Typesets a presentation with the test pictures, and checks that nothing was set aside.
pub(super) fn sound(presentation: &Presentation, options: &Options) -> Typeset {
    let files = Files::none().with("tank.png", TANK.to_vec()).with(WAVE.0, WAVE.1.as_bytes().to_vec());
    let typeset = typeset(&Engine::new(), presentation, &files, options).unwrap_or_else(|errors| {
        panic!("{errors:?}\n{}", write(presentation, options).source);
    });
    assert!(typeset.failed.is_empty(), "{:?}\n{}", typeset.failed, typeset.written.source);
    typeset
}

/// Typesets a presentation of one element, and gives its source.
fn source_of(kind: ElementKind) -> String {
    let (presentation, _, _) = one(kind);
    let typeset = sound(&presentation, &Options::default());
    assert_eq!(typeset.compiled.page_count(), 1);
    typeset.written.source
}

#[test]
fn an_empty_presentation_has_no_pages_to_speak_of() {
    let written = write(&Presentation::new(), &Options::default());
    assert!(written.pages.is_empty());
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}

#[test]
fn an_element_is_placed_at_its_rectangle_rotated_by_its_rotation() {
    let (mut presentation, _, id) = one(ElementKind::Text(TextBox::default()));
    let attrs = ElementAttrs { rect: RECT, rotation: 30.0, ..ElementAttrs::default() };
    presentation.push_element(
        &Container::Slide(presentation.slides()[0].id),
        attrs,
        ElementKind::Group(Group::default()),
    );
    let typeset = sound(&presentation, &Options::default());
    let source = &typeset.written.source;
    assert!(source.contains("slides.element(x: 100pt, y: 80pt, width: 400pt, height: 200pt, rotation: 0"), "{source}");
    assert!(source.contains("rotation: 30"), "{source}");
    assert_eq!(typeset.written.elements[0].1.element, id);
}

#[test]
fn a_text_box_takes_the_style_of_its_placeholder() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Ocean", presentation.settings.size);
    theme.style.font = Some("Libertinus Serif".into());
    theme.placeholders[0].style.color = Some(Color { red: 0, green: 51, blue: 102 }.into());
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Ocean".into()), ..SlideAttrs::default() });
    let body = TextBody {
        paragraphs: vec![
            Paragraph::plain("Why the sea *rises* #1"),
            Paragraph { bullet: Some(1), size: Some(18.0), ..Paragraph::plain("Second") },
        ],
        ..TextBody::default()
    };
    let title = TextBox { placeholder: Some("title".into()), body, ..TextBox::default() };
    presentation.push_element(
        &Container::Slide(slide),
        ElementAttrs { rect: RECT, ..ElementAttrs::default() },
        ElementKind::Text(title),
    );
    let source = sound(&presentation, &Options::default()).written.source;
    // The title of the standard theme: 40 points, bold, the theme's font, its color.
    assert!(
        source.contains("size: 40pt, font: \"Libertinus Serif\", leading: 0.482em, color: rgb(\"#003366\")"),
        "{source}"
    );
    assert!(source.contains("bold: true"), "{source}");
    assert!(source.contains("bullet: 1, size: 18pt"), "{source}");
    // The text is escaped by the source tree.
    assert!(source.contains("Why the sea \\*rises\\* \\#1"), "{source}");
}

#[test]
fn the_bullet_of_a_box_nobody_has_written_in_is_not_printed() {
    let bullet = |words: &str| Paragraph { bullet: Some(0), ..Paragraph::plain(words) };
    let of = |paragraphs: Vec<Paragraph>| {
        source_of(ElementKind::Text(TextBox {
            body: TextBody { paragraphs, ..TextBody::default() },
            ..TextBox::default()
        }))
    };
    assert!(of(vec![bullet("")]).contains("hide(slides.paragraph("));
    // The next point of a list being written shows its bullet.
    assert!(!of(vec![bullet("One"), bullet("")]).contains("hide("));
}

#[test]
fn the_texts_of_a_text_box_are_noted_by_their_paragraph() {
    let body = TextBody::plain(&["One", "Two"]);
    let (presentation, _, id) = one(ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let written = write(&presentation, &Options::default());
    let parts: Vec<_> = written.texts.iter().map(|text| (text.element, text.part.clone(), text.len)).collect();
    let paragraph = |at| Some(decker_slides::Part::Paragraph(at));
    assert_eq!(parts, [(id, paragraph(0), 3), (id, paragraph(1), 3)]);
    assert_eq!(written.placed.len(), 2);
}

#[test]
fn a_text_with_a_note_a_formula_and_a_missing_citation_is_written_as_in_a_document() {
    let text = Text::from_inlines(vec![
        Inline::run("Waves ", decker_text::CharStyle::default()),
        Inline::math("c = sqrt(g h)"),
        Inline::note(Text::plain("Shallow water.")),
        Inline::new(decker_text::InlineKind::Citation(decker_text::Citation {
            items: vec![decker_text::CitationItem { key: "lost".into(), ..Default::default() }],
            form: decker_text::CitationForm::default(),
        })),
    ]);
    let body = TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() };
    let source = source_of(ElementKind::Text(TextBox { body, ..TextBox::default() }));
    assert!(source.contains("$c = sqrt(g h)$"), "{source}");
    assert!(source.contains("#slides.note(1, true, [Shallow water.])"), "{source}");
    assert!(source.contains("decker.missing(\"lost\")"), "{source}");
}

#[test]
fn shapes_of_every_kind_are_drawn() {
    let black = Some(Stroke::new(Color { red: 0, green: 0, blue: 0 }, 2.0));
    for kind in [ShapeKind::Rectangle, ShapeKind::Ellipse, ShapeKind::Line, ShapeKind::Arrow] {
        let shape = Shape { kind, stroke: black, body: TextBody::plain(&["Inside"]), flip: true, ..Shape::default() };
        let source = source_of(ElementKind::Shape(shape));
        assert!(source.contains("slides.shape("), "{source}");
    }
    let corner = |x, y| PathNode { point: Point { x, y }, ..PathNode::default() };
    let curved = PathNode { after: Some(Point { x: 0.25, y: 0.5 }), ..corner(1.0, 1.0) };
    let path = Shape {
        kind: ShapeKind::Path,
        path: vec![corner(0.0, 0.0), curved, corner(0.0, 1.0)],
        closed: true,
        fill: Some(Color { red: 200, green: 0, blue: 0 }.into()),
        ..Shape::default()
    };
    let source = source_of(ElementKind::Shape(path));
    // The control point is the node's point plus its handle, in points of the box.
    assert!(source.contains("\"after\": (500pt, 300pt)"), "{source}");
}

#[test]
fn a_picture_is_cut_masked_flipped_and_captioned() {
    let picture = Picture {
        source: "tank.png".into(),
        crop: Some(Crop { left: 10.0, ..Crop::default() }),
        caption: Text::plain("A tank"),
        alt: "A wave tank".into(),
        ..Picture::default()
    };
    let boxed = PictureBox { picture, mask: Mask::Ellipse, flip_horizontal: true, ..PictureBox::default() };
    let source = source_of(ElementKind::Picture(boxed));
    assert!(
        source
            .contains("slides.picture(\"tank.png\", radius: 0pt, flip-x: true, flip-y: false, ellipse: true, crop: (\"left\": 10pt"),
        "{source}"
    );
    assert!(source.contains("slides.captioned("), "{source}");
}

#[test]
fn a_video_shows_its_poster_or_a_box() {
    let source = source_of(ElementKind::Video(Video { source: "clip.mp4".into(), ..Video::default() }));
    assert!(source.contains("slides.video(\"clip.mp4\")"), "{source}");
    let with_poster = Video { source: "clip.mp4".into(), poster: Some("tank.png".into()), ..Video::default() };
    assert!(source_of(ElementKind::Video(with_poster))
        .contains("poster: [#slides.picture(\"tank.png\", alt: \"▶ clip.mp4\");]"));
}

#[test]
fn a_table_has_its_cells_merges_and_colors() {
    let mut table = Table::new(3, 2);
    table.rows[0][0] = Text::plain("Depth");
    table.rows[1][0] = Text::plain("merged");
    table.merges.push(decker_doc::Merge { row: 1, column: 0, rows: 1, columns: 2 });
    table.caption = Text::plain("Depths");
    let fill = decker_slides::CellFill { row: 2, column: 1, color: Color { red: 255, green: 255, blue: 0 }.into() };
    let boxed = TableBox { table, fills: vec![fill], size: Some(14.0), ..TableBox::default() };
    let source = source_of(ElementKind::Table(boxed));
    assert!(source.contains("\"colspan\": 2"), "{source}");
    assert!(source.contains("\"fill\": rgb(\"#ffff00\")"), "{source}");
    assert!(source.contains("columns: 2, rows: 3"), "{source}");
    assert!(source.contains("caption: [Depths]"), "{source}");
}

#[test]
fn a_formula_is_displayed_and_one_typst_cannot_read_is_shown_as_its_source() {
    let source =
        source_of(ElementKind::Formula(Formula { source: "E = m c^2".into(), size: Some(32.0), ..Formula::default() }));
    assert!(source.contains("slides.formula(size: 32pt, [$ E = m c^2 $])"), "{source}");
    let source = source_of(ElementKind::Formula(Formula { source: "sqrt(a".into(), ..Formula::default() }));
    assert!(source.contains("decker.broken-math(\"sqrt(a\")"), "{source}");
}

#[test]
fn typst_markup_is_put_in_as_it_is() {
    let source = source_of(ElementKind::Typst(TypstBox { source: "#circle(radius: 20pt)".into() }));
    assert!(source.contains("\n#circle(radius: 20pt)\n"), "{source}");
}

#[test]
fn typst_markup_is_in_the_color_of_the_slides_text() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Sea", presentation.settings.size);
    theme.style.color = Some(Color { red: 27, green: 42, blue: 58 });
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Sea".into()), ..SlideAttrs::default() });
    let kind = ElementKind::Typst(TypstBox { source: "Words".into() });
    presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, kind);
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("slides.typst-box(color: rgb(\"#1b2a3a\")"), "{source}");
}

#[test]
fn typst_markup_can_name_the_colors_of_the_theme() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Sea", presentation.settings.size);
    theme.style.accent = Some(Color { red: 27, green: 42, blue: 58 });
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Sea".into()), ..SlideAttrs::default() });
    let kind = ElementKind::Typst(TypstBox { source: "#text(fill: theme.accent)[Words]".into() });
    presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, kind);
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("accent: rgb(\"#1b2a3a\"),"), "{source}");
    // A preamble with a `theme` of its own keeps it.
    presentation.settings.preamble = "#let theme = (accent: red)".into();
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(!source.contains("#1b2a3a"), "{source}");
}

#[test]
fn typst_markup_can_name_the_size_of_its_box() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let kind = ElementKind::Typst(TypstBox { source: "#rect(width: frame.width, height: frame.height)".into() });
    let id = presentation.push_element(
        &Container::Slide(slide),
        ElementAttrs { rect: RECT, ..ElementAttrs::default() },
        kind,
    );
    let size = |presentation: &Presentation| {
        let source = sound(presentation, &Options::default()).written.source;
        source.split_once("#let frame = (").and_then(|(_, rest)| Some(rest.split_once(')')?.0.to_string()))
    };
    assert_eq!(size(&presentation), Some(format!("width: {}pt, height: {}pt", RECT.width, RECT.height)));
    let _ = id;
}

#[test]
fn a_caption_is_in_the_color_of_the_slides_text() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Night", presentation.settings.size);
    theme.background = Some(Color { red: 16, green: 20, blue: 32 }.into());
    theme.style.color = Some(Color { red: 230, green: 235, blue: 245 });
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Night".into()), ..SlideAttrs::default() });
    let picture = Picture { source: "tank.png".into(), caption: Text::plain("The tank"), ..Picture::default() };
    let kind = ElementKind::Picture(PictureBox { picture, ..PictureBox::default() });
    presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, kind);
    let source = write(&presentation, &Options::default()).source;
    assert!(source.contains("caption: [The tank], color: rgb(\"#e6ebf5\")"), "{source}");
}

#[test]
fn a_table_is_in_smaller_letters_than_the_text() {
    let mut presentation = Presentation::new();
    presentation.push_theme(Theme::standard("Sea", presentation.settings.size));
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Sea".into()), ..SlideAttrs::default() });
    for size in [None, Some(30.0)] {
        let kind = ElementKind::Table(TableBox { table: Table::new(1, 1), size, ..TableBox::default() });
        presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..Default::default() }, kind);
    }
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("size: 18pt") && source.contains("size: 30pt"), "{source}");
}

#[test]
fn a_damaged_picture_is_set_aside_and_the_other_elements_stay() {
    let (presentation, _, id) = one(ElementKind::Picture(PictureBox {
        picture: Picture { source: "cut.png".into(), ..Picture::default() },
        ..PictureBox::default()
    }));
    let files = Files::none().with("cut.png", b"no picture at all".to_vec());
    let done = typeset(&Engine::new(), &presentation, &files, &Options::default()).expect("the slide is typeset");
    assert!(done.failed.get(&id).is_some_and(|said| said.contains("cut.png")), "{:?}", done.failed);
}

#[test]
fn a_text_that_would_not_be_seen_on_a_dark_layout_is_white() {
    let dark = Some(Color { red: 11, green: 61, blue: 92 });
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Sea", presentation.settings.size);
    theme.style.color = Some(Color { red: 27, green: 42, blue: 58 });
    presentation.push_theme(theme);
    let on = |background| SlideAttrs { layout: Some("Sea".into()), background, ..SlideAttrs::default() };
    for (background, expected) in [(dark, "#ffffff"), (None, "#1b2a3a")] {
        let slide = presentation.push_slide(on(background.map(Into::into)));
        let kind = ElementKind::Formula(decker_slides::Formula { source: "x".into(), ..Default::default() });
        presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..Default::default() }, kind);
        let source = sound(&presentation, &Options::default()).written.source;
        assert!(source.contains(&format!("color: rgb(\"{expected}\")")), "{source}");
    }
}

#[test]
fn references_print_the_bibliography_once_without_a_title() {
    let (mut presentation, _, _) = one(ElementKind::References(References::default()));
    let without = write(&presentation, &Options::default()).source;
    assert!(without.contains("slides.references(size: 18pt, color: none, none)"), "{without}");
    sound(&presentation, &Options::default());
    presentation.meta.bibliography = vec!["works.bib".into()];
    let with = write(&presentation, &Options::default()).source;
    assert_eq!(with.matches("bibliography(").count(), 1, "{with}");
    assert!(with.contains("title: none"), "{with}");
}

#[test]
fn an_outline_stresses_the_section_of_its_slide() {
    let mut presentation = Presentation::new();
    let section = |title: &str| SlideAttrs { section: Some(title.into()), ..SlideAttrs::default() };
    presentation.push_slide(section("Tides"));
    let slide = presentation.push_slide(section("Waves"));
    presentation.push_slide(SlideAttrs { subsection: Some("Breaking".into()), ..SlideAttrs::default() });
    presentation.push_element(
        &Container::Slide(slide),
        ElementAttrs { rect: RECT, ..ElementAttrs::default() },
        ElementKind::Outline(Outline::default()),
    );
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("(\"level\": 1, \"title\": \"Tides\", \"current\": false)"), "{source}");
    assert!(source.contains("(\"level\": 1, \"title\": \"Waves\", \"current\": true)"), "{source}");
    assert!(source.contains("(\"level\": 2, \"title\": \"Breaking\", \"current\": false)"), "{source}");
}

#[test]
fn on_a_slide_before_the_first_section_no_entry_of_the_outline_is_gray() {
    let page = |own: Option<&str>, color| {
        let mut presentation = Presentation::new();
        let section = |title: Option<&str>| SlideAttrs { section: title.map(String::from), ..SlideAttrs::default() };
        let slide = presentation.push_slide(section(own));
        presentation.push_slide(section(Some("Waves")));
        let attrs = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
        let outline = ElementKind::Outline(Outline { color, ..Outline::default() });
        presentation.push_element(&Container::Slide(slide), attrs, outline);
        let page = sound(&presentation, &Options::default()).compiled.svg(0).expect("a page");
        page.contains("#8c8c8c")
    };
    assert!(!page(None, None), "gray before the first section");
    assert!(page(Some("Tides"), None), "the other sections are gray in one");
    let gray = decker_text::Color { red: 140, green: 140, blue: 140 };
    assert!(page(None, Some(gray.into())), "a color chosen is kept");
}

#[test]
fn the_elements_of_a_group_are_placed_in_fractions_of_it() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let half = ElementAttrs { rect: Rect::new(0.5, 0.0, 0.5, 1.0), ..ElementAttrs::default() };
    let child =
        presentation.new_element(half, ElementKind::Formula(Formula { source: "x".into(), ..Formula::default() }));
    let child_id = child.id;
    let attrs = ElementAttrs { rect: RECT, rotation: 90.0, ..ElementAttrs::default() };
    let group = presentation
        .push_element(&Container::Slide(slide), attrs, ElementKind::Group(Group { elements: vec![child] }))
        .unwrap();
    let typeset = sound(&presentation, &Options::default());
    assert!(typeset.written.source.contains("slides.element(x: 200pt, y: 0pt, width: 200pt, height: 200pt"));
    // The frame of the child is carried out of the group and rotated with it about the
    // group's center (300, 180): its center (400, 180) goes to (300, 280).
    let found = frames(&presentation, slide, None);
    assert_eq!(found.len(), 2);
    let inner = found[1];
    assert_eq!((inner.element, inner.group, inner.rotation), (child_id, Some(group), 90.0));
    assert!((inner.rect.x - 200.0).abs() < 1e-9 && (inner.rect.y - 180.0).abs() < 1e-9, "{:?}", inner.rect);
    // A click selects the group, whole.
    assert_eq!(hit(&found, Point { x: 300.0, y: 270.0 }), Some(group));
}

#[test]
fn a_rotated_frame_holds_what_is_under_it_once_rotated() {
    let (mut presentation, slide, id) = one(ElementKind::Text(TextBox::default()));
    // A tall thin box rotated a quarter is wide and flat.
    let tall = Rect::new(290.0, 80.0, 20.0, 200.0);
    let attrs = ElementAttrs { rect: tall, rotation: 90.0, ..ElementAttrs::default() };
    presentation.apply(decker_slides::Operation::SetElementAttrs { element: id, attrs }).unwrap();
    let found = frames(&presentation, slide, None);
    assert_eq!(hit(&found, Point { x: 380.0, y: 180.0 }), Some(id));
    assert_eq!(hit(&found, Point { x: 300.0, y: 100.0 }), None);
}

#[test]
fn builds_give_one_page_a_click_and_hide_what_is_not_yet_shown() {
    let (mut presentation, slide, _) =
        one(ElementKind::Text(TextBox { body: TextBody::plain(&["Always"]), ..TextBox::default() }));
    let hidden = Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() };
    let attrs = ElementAttrs { rect: RECT, steps: vec![hidden, Step::appear(2)], ..ElementAttrs::default() };
    let later = presentation
        .push_element(
            &Container::Slide(slide),
            attrs,
            ElementKind::Text(TextBox { body: TextBody::plain(&["Later"]), ..TextBox::default() }),
        )
        .unwrap();
    let options = Options { pages: Pages::Clicks, ..Options::default() };
    let typeset = sound(&presentation, &options);
    assert_eq!(typeset.compiled.page_count(), 3);
    let clicks: Vec<_> = typeset.written.pages.iter().map(|page| page.click).collect();
    assert_eq!(clicks, [Some(0), Some(1), Some(2)]);
    assert_eq!(typeset.written.source.matches("[Later]").count(), 1);
    // The canvas does not find it before it is shown.
    assert!(!frames(&presentation, slide, Some(1)).iter().any(|frame| frame.element == later));
    assert!(frames(&presentation, slide, Some(2)).iter().any(|frame| frame.element == later));
    // One page a slide shows every element.
    let typeset = sound(&presentation, &Options::default());
    assert_eq!(typeset.compiled.page_count(), 1);
    assert_eq!(typeset.written.pages[0].click, None);
}

#[test]
fn a_theme_gives_the_background_and_a_footer_with_the_number_of_each_slide() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Ocean", presentation.settings.size);
    theme.background = Some(Color { red: 244, green: 248, blue: 251 }.into());
    let footer = TextBox { body: TextBody::plain(&["{{slide}} / {{slides}} {{section}}"]), ..TextBox::default() };
    theme.elements.push(
        presentation.new_element(ElementAttrs { rect: RECT, ..ElementAttrs::default() }, ElementKind::Text(footer)),
    );
    presentation.push_theme(theme);
    let mut layout = Layout::preset("Content", decker_slides::Preset::Content, presentation.settings.size);
    layout.theme = Some("Ocean".into());
    layout.placeholders.push(Placeholder {
        name: "body9".into(),
        style: PlaceholderStyle::default(),
        ..Placeholder::default()
    });
    presentation.push_layout(layout);
    for title in ["Tides", "Waves"] {
        presentation.push_slide(SlideAttrs {
            layout: Some("Content".into()),
            section: Some(title.into()),
            ..SlideAttrs::default()
        });
    }
    let typeset = sound(&presentation, &Options::default());
    let source = &typeset.written.source;
    assert!(source.contains("background: rgb(\"#f4f8fb\")"), "{source}");
    assert!(source.contains("[1 / 2 Tides]") && source.contains("[2 / 2 Waves]"), "{source}");
    assert_eq!(typeset.compiled.page_count(), 2);
    assert!(typeset.compiled.svg(1).is_some_and(|svg| svg.starts_with("<svg")));
    assert!(typeset.compiled.pdf("", None).unwrap().starts_with(b"%PDF"));
}

#[test]
fn a_broken_element_is_set_aside_named_and_the_rest_typeset() {
    let (mut presentation, slide, _) =
        one(ElementKind::Formula(Formula { source: "x^2".into(), ..Formula::default() }));
    let broken = ElementKind::Typst(TypstBox { source: "#no-such-function()".into() });
    let wrong = presentation
        .push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, broken)
        .unwrap();
    let missing = ElementKind::Picture(PictureBox {
        picture: Picture { source: "gone.png".into(), ..Picture::default() },
        ..PictureBox::default()
    });
    let gone = presentation
        .push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, missing)
        .unwrap();
    let typeset = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).unwrap();
    assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [wrong, gone]);
    // Code that only takes long is not wrong.
    let mut slow = typeset.clone();
    slow.failed.insert(wrong, "its Typst code is still tried, as it takes long".into());
    let severities =
        |done: &Typeset| done.diagnostics(&presentation).iter().map(|one| one.severity).collect::<Vec<_>>();
    assert_eq!(severities(&typeset), [Severity::Error, Severity::Error]);
    assert_eq!(severities(&slow), [Severity::Warning, Severity::Error]);
    assert!(typeset.written.source.contains("slides.broken(\"Unknown variable: no-such-function.\")"));
    let diagnostics = typeset.diagnostics(&presentation);
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].message, "Could not typeset this element: unknown variable: no-such-function.");
    assert_eq!(diagnostics[0].place, decker_doc::Place::Slide { slide: slide.0, element: Some(wrong.0) });
    assert_eq!(diagnostics[0].code, "slides.element-refused");
    assert_eq!(typeset.compiled.page_count(), 1);
}

#[test]
fn a_preamble_typst_refuses_is_left_out() {
    let (mut presentation, _, _) = one(ElementKind::Formula(Formula { source: "x".into(), ..Formula::default() }));
    presentation.settings.preamble = "#let = 1".into();
    let typeset = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).unwrap();
    assert!(typeset.preamble_problem.is_some());
    assert!(typeset.diagnostics(&presentation).iter().any(|found| found.code == "slides.preamble-refused"));
}

#[test]
fn a_preamble_defines_names_formulas_use() {
    let (mut presentation, _, _) = one(ElementKind::Formula(Formula { source: "rho".into(), ..Formula::default() }));
    presentation.settings.preamble = "#let rho = $ρ$".into();
    sound(&presentation, &Options::default());
}

#[test]
fn the_variables_of_a_text_are_filled_run_by_run() {
    let variables = super::Variables { slide: "4".into(), section: "Tides".into(), ..super::Variables::default() };
    let text = Text::from_inlines(vec![Inline::run("{{section}} — {{slide}}", decker_text::CharStyle::default())]);
    assert_eq!(variables.text(&text).to_plain(), "Tides — 4");
    // Inside an element that is not a layout's, nothing is filled.
    let body = TextBody::plain(&["{{slide}}"]);
    let source = source_of(ElementKind::Text(TextBox { body, ..TextBox::default() }));
    assert!(source.contains("{{slide}}"), "{source}");
}

#[test]
fn a_slide_counts_in_its_place_for_the_number_and_says_the_section_before_its_title() {
    let mut presentation = Presentation::new();
    let place =
        |name: &str, prefix: &str| Placeholder { name: name.into(), prefix: prefix.into(), ..Placeholder::default() };
    let placeholders = vec![place("number", ""), place("title", "{{slides}} slide: ")];
    presentation.push_layout(Layout { name: "Own".into(), placeholders, ..Layout::default() });
    let attrs = SlideAttrs { layout: Some("Own".into()), ..SlideAttrs::default() };
    let slide = Container::Slide(presentation.push_slide(attrs));
    for (name, words) in [("number", "No. {{slide}}"), ("title", "Tides {{slide}}")] {
        let text = TextBox { placeholder: Some(name.into()), body: TextBody::plain(&[words]), ..TextBox::default() };
        presentation.push_element(
            &slide,
            ElementAttrs { rect: RECT, ..ElementAttrs::default() },
            ElementKind::Text(text),
        );
    }
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("No. 1"), "{source}");
    assert!(source.contains("1 slide: "), "{source}");
    assert!(source.contains("Tides {{slide}}"), "{source}");
}

#[test]
fn a_list_has_the_signs_and_the_numbers_of_its_levels() {
    let mut presentation = Presentation::new();
    let mut theme = Theme::standard("Ocean", presentation.settings.size);
    theme.background = decker_text::Paint::parse("#ffffff to #dde8f4 at 90");
    let body = theme.placeholders.iter_mut().find(|own| own.name == "body").expect("a body");
    let color = decker_text::Paint::parse("accent");
    body.style.levels = vec![decker_slides::LevelStyle { size: Some(17.0), color, mark: Some("→".into()) }];
    presentation.push_theme(theme);
    let slide = presentation.push_slide(SlideAttrs { layout: Some("Ocean".into()), ..SlideAttrs::default() });
    let point = |level, numbers: Option<&str>| Paragraph {
        bullet: Some(level),
        numbers: numbers.map(String::from),
        ..Paragraph::plain("Point")
    };
    let paragraphs = vec![point(0, Some("(a)")), point(1, None), point(0, Some("(a)"))];
    let body = TextBody { paragraphs, ..TextBody::default() };
    let kind = ElementKind::Text(TextBox { placeholder: Some("body".into()), body, ..TextBox::default() });
    presentation.push_element(&Container::Slide(slide), ElementAttrs { rect: RECT, ..ElementAttrs::default() }, kind);
    let source = sound(&presentation, &Options::default()).written.source;
    assert!(source.contains("bullet: 0, mark: \"(a)\", numbered: true"), "{source}");
    assert!(source.contains("bullet: 0, mark: \"(b)\", numbered: true"), "{source}");
    assert!(
        source.contains("bullet: 1, mark: \"→\", numbered: false, color: rgb(\"#1f4e8c\"), size: 17pt"),
        "{source}"
    );
    assert!(
        source.contains("background: slides.blend((rgb(\"#ffffff\"), 0%), (rgb(\"#dde8f4\"), 100%), angle: 90)"),
        "{source}"
    );
}

/// The box on the slide and the list of problems name the value, and not the `val` that only Typst sees.
#[test]
fn a_value_the_file_does_not_have_is_named() {
    let (presentation, _, wrong) =
        one(ElementKind::Formula(Formula { source: "P = val.P".into(), ..Formula::default() }));
    let done = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
    assert_eq!(done.failed[&wrong], "no value is named P in values.toml");
    assert!(done.written.source.contains("slides.broken(\"No value is named P in values.toml.\")"));
    let said = &done.diagnostics(&presentation)[0];
    assert_eq!(said.message, "Could not typeset this element: no value is named P in values.toml.");
    assert_eq!(said.hint.as_deref(), Some("Check the name, or add the value to values.toml."));
}

/// A formula that Typst cannot read is not only shown as its source: the list of problems says it, with why.
#[test]
fn a_formula_on_its_own_that_cannot_be_read_is_said() {
    let wrong = |source: &str| {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let kind = ElementKind::Formula(Formula { source: source.into(), ..Formula::default() });
        presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), kind);
        let done = typeset(&Engine::new(), &presentation, &Files::none(), &Options::default()).expect("typeset");
        done.diagnostics(&presentation).into_iter().map(|one| one.message).collect::<Vec<_>>()
    };
    assert_eq!(wrong("sqrt(a"), ["Could not typeset the formula “sqrt(a”: unclosed delimiter “(”."]);
    assert!(wrong("a^2").is_empty() && wrong("").is_empty());
}
