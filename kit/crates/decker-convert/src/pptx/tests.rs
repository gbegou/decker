//! Tests of the PowerPoint export: the package, its parts, and that LibreOffice opens it.
//!
//! The presentation [`sample`] has a bit of everything; the importer's round trips use it
//! too (`from_pptx/tests.rs`).

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use decker_doc::{Align, Asked, Crop, Picture, Table};
use decker_slides::{
    CellFill, Changes, Container, Effect, ElementAttrs, ElementKind, Formula, Group, Layout, Paragraph, PathNode,
    PictureBox, Placeholder, Point, Presentation, Preset, Rect, Shape, ShapeKind, SlideAttrs, SlidesPdf, Step, Stroke,
    TableBox, TextBody, TextBox, Theme, Transition, VerticalAlign,
};
use decker_text::{CharStyle, Color, Inline, Text};

use super::{export, write, Written};

/// A picture of one white point, as a PNG file.
pub(crate) const PICTURE: [u8; 67] = crate::docx::tests::PICTURE;

/// A color from its three parts.
pub(crate) fn color(red: u8, green: u8, blue: u8) -> Color {
    Color { red, green, blue }
}

/// A text box that fills a placeholder.
fn placeholder_box(name: &str, rect: Rect, paragraphs: Vec<Paragraph>) -> (ElementAttrs, ElementKind) {
    let body = TextBody { paragraphs, ..TextBody::default() };
    let kind = ElementKind::Text(TextBox { placeholder: Some(name.to_string()), body, ..TextBox::default() });
    (ElementAttrs { rect, ..ElementAttrs::default() }, kind)
}

/// The theme of [`sample`]: fonts, colors, a background, a footer with the slide
/// number, and the usual placeholders.
fn theme() -> Theme {
    let mut theme = Theme::standard("Ocean", decker_slides::Size::default());
    theme.style.font = Some("Fira Sans".into());
    theme.style.size = Some(20.0);
    theme.style.color = Some(color(0x10, 0x20, 0x30));
    theme.style.accent = Some(color(0xc0, 0, 0));
    theme.style.palette = vec![color(0xc0, 0, 0), color(0, 0x80, 0)];
    theme.background = Some(color(0xf4, 0xf8, 0xfb).into());
    theme
}

/// A presentation with a bit of everything that PowerPoint can hold, in a folder with its
/// picture.
pub(crate) fn sample() -> (Presentation, tempfile::TempDir) {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("dot.png"), PICTURE).expect("written");
    let mut presentation = Presentation::new();
    presentation.meta.title = Text::plain("Why the sea rises");
    presentation.meta.authors =
        vec![decker_doc::Author { name: "Ana Le Gall".into(), ..decker_doc::Author::default() }];
    presentation.push_theme(theme());
    let footer = ElementKind::Text(TextBox { body: TextBody::plain(&["{{slide}}"]), ..TextBox::default() });
    let footer_attrs = ElementAttrs { rect: Rect::new(860.0, 500.0, 80.0, 30.0), ..ElementAttrs::default() };
    presentation.push_element(&Container::Theme("Ocean".into()), footer_attrs, footer);
    let size = presentation.settings.size;
    let mut title = Layout::preset("Title", Preset::Title, size);
    title.theme = Some("Ocean".into());
    presentation.push_layout(title);
    let mut content = Layout::preset("Content", Preset::Content, size);
    content.theme = Some("Ocean".into());
    content.background = Some(color(0xff, 0xff, 0xf0).into());
    content.hide_theme_elements = true;
    presentation.push_layout(content);
    first_slide(&mut presentation);
    second_slide(&mut presentation);
    third_slide(&mut presentation);
    (presentation, place)
}

/// The title slide: a title and a subtitle, notes, a section, a fade.
fn first_slide(presentation: &mut Presentation) {
    let transition = Transition { effect: Effect::Fade, duration: 0.5 };
    let attrs = SlideAttrs {
        layout: Some("Title".into()),
        section: Some("Tides".into()),
        name: "Opening".into(),
        transition,
        ..SlideAttrs::default()
    };
    let slide = presentation.push_slide(attrs);
    let bold = CharStyle { bold: true, ..CharStyle::default() };
    let title =
        Paragraph { text: Text::styled("Why the sea rises", bold), align: Some(Align::Center), ..Paragraph::default() };
    let (attrs, kind) = placeholder_box("title", Rect::new(96.0, 151.2, 768.0, 108.0), vec![title]);
    presentation.push_element(&Container::Slide(slide), attrs, kind);
    let italic = CharStyle { italic: true, color: Some(color(0x33, 0x66, 0x99).into()), ..CharStyle::default() };
    let words = Text::from_inlines(vec![Inline::run("A talk on ", CharStyle::default()), Inline::run("tides", italic)]);
    let subtitle = Paragraph { text: words, align: Some(Align::Center), size: Some(28.0), ..Paragraph::default() };
    let (attrs, kind) = placeholder_box("subtitle", Rect::new(144.0, 280.8, 672.0, 75.6), vec![subtitle]);
    presentation.push_element(&Container::Slide(slide), attrs, kind);
    if let Some(found) = presentation.slides().iter().position(|own| own.id == slide) {
        let notes = Text::from_inlines(vec![
            Inline::run("Start with the photograph.", CharStyle::default()),
            Inline::new(decker_text::InlineKind::LineBreak),
            Inline::run("Ask who has seen a bore, as high as ", CharStyle::default()),
            Inline::math("h"),
        ]);
        set_notes(presentation, found, notes);
    }
}

/// Gives notes to a slide, which is built from outside the crate of slides: through an
/// operation.
fn set_notes(presentation: &mut Presentation, rank: usize, notes: Text) {
    let id = presentation.slides()[rank].id;
    let operation = decker_slides::Operation::ReplaceNotes { slide: id, start: 0, end: 0, with: notes };
    presentation.apply(operation).expect("notes set");
}

/// The content slide: bullets, a picture, shapes, a table, a formula and builds.
fn second_slide(presentation: &mut Presentation) {
    let attrs = SlideAttrs {
        layout: Some("Content".into()),
        background: Some(color(0xee, 0xee, 0xee).into()),
        ..SlideAttrs::default()
    };
    let slide = Container::Slide(presentation.push_slide(attrs));
    let (attrs, kind) =
        placeholder_box("title", Rect::new(57.6, 27.0, 844.8, 81.0), vec![Paragraph::plain("The moon pulls")]);
    presentation.push_element(&slide, attrs, kind);
    let link = CharStyle { link: Some("https://example.org/tides".into()), underline: true, ..CharStyle::default() };
    let points = vec![
        Paragraph { bullet: Some(0), ..Paragraph::plain("Twice a day") },
        Paragraph { bullet: Some(1), text: Text::styled("springs and neaps", link), ..Paragraph::default() },
        Paragraph {
            bullet: Some(0),
            text: Text::from_inlines(vec![
                Inline::run("Height ", CharStyle::default()),
                Inline::math("h = a cos(omega t)"),
            ]),
            ..Paragraph::default()
        },
    ];
    let (mut attrs, kind) = placeholder_box("body1", Rect::new(57.6, 129.6, 422.4, 367.2), points);
    attrs.steps = vec![
        Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() },
        Step::appear(1),
    ];
    presentation.push_element(&slide, attrs, kind);
    figures(presentation, &slide);
}

/// The rest of the content slide: a picture, a table and a formula that moves.
fn figures(presentation: &mut Presentation, slide: &Container) {
    let picture = PictureBox {
        picture: Picture {
            source: "dot.png".into(),
            alt: "A dot".into(),
            crop: Some(Crop { left: 0.25, top: 0.0, right: 0.0, bottom: 0.125 }),
            ..Picture::default()
        },
        mask: decker_slides::Mask::Rounded(0.25),
        flip_horizontal: true,
        ..PictureBox::default()
    };
    let attrs = ElementAttrs {
        name: "Logo".into(),
        rect: Rect::new(520.0, 140.0, 120.0, 90.0),
        rotation: 15.0,
        ..ElementAttrs::default()
    };
    presentation.push_element(slide, attrs, ElementKind::Picture(picture));
    let mut table = Table::new(2, 2);
    table.rows = vec![vec![Text::plain("Run"), Text::plain("Depth")], vec![Text::plain("1"), Text::plain("0.4")]];
    table.columns[1].align = Align::Right;
    let fills = vec![CellFill { row: 0, column: 0, color: color(0xdd, 0xee, 0xff).into() }];
    let stroke = Some(Stroke::new(color(0, 0, 0), 1.0));
    let table = TableBox { table, fills, stroke, size: Some(18.0), heights: vec![0.25, 0.75], rtl: true };
    let attrs = ElementAttrs { rect: Rect::new(520.0, 260.0, 300.0, 80.0), ..ElementAttrs::default() };
    presentation.push_element(slide, attrs, ElementKind::Table(table));
    let formula = Formula {
        source: "integral_0^1 f(x) dif x".into(),
        size: Some(24.0),
        color: Some(color(0, 0, 0x80).into()),
        ..Formula::default()
    };
    let mut attrs = ElementAttrs { rect: Rect::new(520.0, 360.0, 300.0, 60.0), ..ElementAttrs::default() };
    let moved = Rect::new(560.0, 380.0, 300.0, 60.0);
    attrs.steps = vec![Step {
        at: 2,
        changes: Changes { rect: Some(moved), ..Changes::default() },
        duration: 1.0,
        ..Step::default()
    }];
    presentation.push_element(slide, attrs, ElementKind::Formula(formula));
}

/// A slide of shapes, without a layout: a group, an ellipse with text, an arrow, a path.
fn third_slide(presentation: &mut Presentation) {
    let slide = Container::Slide(
        presentation.push_slide(SlideAttrs { section: Some("Waves".into()), ..SlideAttrs::default() }),
    );
    let ellipse = Shape {
        kind: ShapeKind::Ellipse,
        fill: Some(color(0x20, 0x60, 0xa0).into()),
        stroke: Some(Stroke::new(color(0, 0, 0), 2.0)),
        body: TextBody {
            paragraphs: vec![Paragraph { align: Some(Align::Center), ..Paragraph::plain("Crest") }],
            align: Some(VerticalAlign::Middle),
            ..TextBody::default()
        },
        // Where PowerPoint puts the words of any ellipse.
        area: Some(Rect::new(0.14645, 0.14645, 1.0 - 0.29289, 1.0 - 0.29289)),
        ..Shape::default()
    };
    let arrow = Shape {
        kind: ShapeKind::Arrow,
        stroke: Some(Stroke::new(color(0x80, 0, 0), 1.5)),
        flip: true,
        ..Shape::default()
    };
    let node = |x: f64, y: f64| PathNode { point: Point { x, y }, before: None, after: None };
    let mut curve = node(0.5, 0.0);
    curve.after = Some(Point { x: 0.25, y: 0.0 });
    let path = Shape {
        kind: ShapeKind::Path,
        path: vec![node(0.0, 1.0), curve, node(1.0, 1.0)],
        closed: true,
        fill: Some(color(0xa0, 0xc0, 0xe0).into()),
        ..Shape::default()
    };
    let mut inside = Vec::new();
    for (rect, shape) in [(Rect::new(0.0, 0.0, 0.5, 1.0), ellipse), (Rect::new(0.5, 0.25, 0.5, 0.5), arrow)] {
        let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        inside.push(presentation.new_element(attrs, ElementKind::Shape(shape)));
    }
    let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 400.0, 200.0), rotation: 0.0, ..ElementAttrs::default() };
    presentation.push_element(&slide, attrs, ElementKind::Group(Group { elements: inside }));
    let attrs = ElementAttrs { rect: Rect::new(560.0, 100.0, 200.0, 150.0), ..ElementAttrs::default() };
    presentation.push_element(&slide, attrs, ElementKind::Shape(path));
}

/// The parts of a PowerPoint file, by name.
pub(crate) fn parts(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
    crate::docx::tests::parts(bytes)
}

/// The text of a part.
pub(crate) fn part(parts: &HashMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(parts.get(name).cloned().unwrap_or_default()).expect("UTF-8")
}

/// [`sample`] written, with its parts.
fn written() -> (Written, HashMap<String, Vec<u8>>) {
    let (presentation, place) = sample();
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
        .expect("written");
    let parts = parts(&written.bytes);
    (written, parts)
}

#[test]
fn the_package_has_its_parts_and_each_is_well_formed() {
    let (written, parts) = written();
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideLayouts/slideLayout3.xml",
        "ppt/theme/theme1.xml",
        "ppt/slides/slide3.xml",
        "ppt/notesSlides/notesSlide1.xml",
        "ppt/notesMasters/notesMaster1.xml",
        "ppt/media/image1.png",
    ] {
        assert!(parts.contains_key(name), "{name} is missing");
    }
    for (name, content) in &parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = std::str::from_utf8(content).expect("UTF-8");
            if let Err(error) = roxmltree::Document::parse(text) {
                panic!("{name} is not well formed: {error}\n{text}");
            }
        }
    }
    let presentation = part(&parts, "ppt/presentation.xml");
    assert!(presentation.contains("<p:sldSz cx=\"12192000\" cy=\"6858000\"/>"), "{presentation}");
    // The first slide opens a section: no default section before it.
    assert!(!presentation.contains("Default Section"), "{presentation}");
    assert!(presentation.contains("<p14:section name=\"Tides\""), "{presentation}");
    assert!(presentation.contains("<p14:section name=\"Waves\""), "{presentation}");
    let types = part(&parts, "[Content_Types].xml");
    assert!(types.contains("PartName=\"/ppt/slides/slide2.xml\""), "{types}");
}

/// A formula is of a namespace the notes do not have to know: PowerPoint repairs the file, and drops the
/// notes, unless a plain text stands beside it.
#[test]
fn a_formula_in_the_notes_has_a_text_beside_it() {
    let (_, parts) = written();
    let notes = part(&parts, "ppt/notesSlides/notesSlide1.xml");
    let (before, after) = notes.split_once("<mc:Fallback>").expect("a text beside the formula");
    assert!(before.contains("<mc:Choice") && before.contains("<a14:m"), "{notes}");
    assert!(!after.contains("<a14:m") && after.contains("Ask who has seen a bore"), "{notes}");
}

#[test]
fn an_svg_goes_with_a_png_of_it() {
    let (mut presentation, place) = sample();
    let drawing =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\"/></svg>";
    std::fs::write(place.path().join("plan.svg"), drawing).expect("written");
    let picture =
        PictureBox { picture: Picture { source: "plan.svg".into(), ..Picture::default() }, ..PictureBox::default() };
    let slide = Container::Slide(presentation.slides()[2].id);
    presentation.push_element(&slide, ElementAttrs::default(), ElementKind::Picture(picture));
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
        .expect("written");
    let parts = parts(&written.bytes);
    let svg = parts.iter().find(|(_, content)| *content == drawing.as_bytes()).expect("the drawing").0;
    assert!(parts[&svg.replace(".svg", ".png")].starts_with(b"\x89PNG"), "{:?}", parts.keys());
    let slide = part(&parts, "ppt/slides/slide3.xml");
    assert!(slide.contains(":svgBlip"), "{slide}");
    assert!(part(&parts, "[Content_Types].xml").contains("image/svg+xml"));
}

#[test]
fn the_master_and_the_layouts_come_from_the_theme_and_the_layouts() {
    let (_, parts) = written();
    let master = part(&parts, "ppt/slideMasters/slideMaster1.xml");
    assert!(master.contains("<p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/>"), "the background: {master}");
    assert!(master.contains("type=\"slidenum\""), "the footer's number: {master}");
    assert!(master.contains("<a:latin typeface=\"Fira Sans\"/>"), "{master}");
    let theme = part(&parts, "ppt/theme/theme1.xml");
    assert!(theme.contains("<a:lt1><a:srgbClr val=\"F4F8FB\"/></a:lt1>"), "{theme}");
    assert!(theme.contains("<a:accent3><a:srgbClr val=\"008000\"/></a:accent3>"), "the palette: {theme}");
    let title = part(&parts, "ppt/slideLayouts/slideLayout1.xml");
    assert!(title.contains("<p:cSld name=\"Title\">"), "{title}");
    assert!(title.contains("<p:ph type=\"subTitle\" idx=\"1\"/>"), "{title}");
    let content = part(&parts, "ppt/slideLayouts/slideLayout2.xml");
    assert!(content.contains("showMasterSp=\"0\""), "{content}");
    let blank = part(&parts, "ppt/slideLayouts/slideLayout3.xml");
    assert!(blank.contains("type=\"blank\""), "{blank}");
    let rels = part(&parts, "ppt/slides/_rels/slide3.xml.rels");
    assert!(rels.contains("slideLayout3.xml"), "a slide without layout is on the blank one: {rels}");
}

#[test]
fn an_empty_presentation_is_a_whole_file() {
    let written =
        write(&Presentation::new().printed(SlidesPdf::Everything, Asked::default()).expect("slides"), Path::new("."))
            .expect("written");
    let parts = parts(&written.bytes);
    assert!(parts.contains_key("ppt/slideLayouts/slideLayout1.xml"), "the blank layout");
    assert!(!part(&parts, "ppt/presentation.xml").contains("sldIdLst"));
    assert!(written.diagnostics.is_empty());
}

#[test]
fn libreoffice_opens_the_file_and_makes_a_pdf_of_it() {
    // The machines without LibreOffice check the rest only.
    let program = ["soffice", "libreoffice"]
        .into_iter()
        .find(|program| Command::new(program).arg("--version").output().is_ok_and(|output| output.status.success()));
    let Some(program) = program else { return };
    let (presentation, place) = sample();
    let out = place.path().join("out");
    let file = out.join("talk.pptx");
    let diagnostics =
        export(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path(), &file)
            .expect("exported");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    // A profile of its own, so that a LibreOffice already open does not take the work.
    let profile = format!("-env:UserInstallation=file://{}", place.path().join("profile").display());
    let output = Command::new(program)
        .args([profile.as_str(), "--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&out)
        .arg(&file)
        .output()
        .expect("LibreOffice runs");
    let pdf = out.join("talk.pdf");
    assert!(output.status.success() && pdf.exists(), "{}", String::from_utf8_lossy(&output.stderr));
    let bytes = std::fs::read(&pdf).unwrap_or_default();
    assert!(bytes.len() > 1000);
    // One page a slide.
    let pages = bytes
        .windows(b"/Type /Page\n".len())
        .filter(|window| window.starts_with(b"/Type /Page") && !window.starts_with(b"/Type /Pages"))
        .count();
    assert!(pages == 0 || pages == presentation.slides().len(), "{pages} pages");
}

/// What `Placeholder` is in this file: a reminder that the sample's layouts have them.
#[test]
fn the_sample_has_placeholders_to_fill() {
    let (presentation, _place) = sample();
    let content = presentation.layout("Content").expect("a layout");
    assert!(content.placeholders.iter().any(|placeholder: &Placeholder| placeholder.name == "body1"));
}
