//! Tests of the PowerPoint export, one kind of element at a time: each is put alone on a
//! slide and the slide's XML is checked.

use decker_doc::{Align, Asked, Diagnostic, Merge, Picture, Table};
use decker_science::NotationSet;
use decker_slides::{
    Changes, Container, Dash, Easing, Effect, ElementAttrs, ElementKind, Formula, Group, Layout, Mask, Outline,
    Paragraph, PathNode, PictureBox, Point, Presentation, Rect, Shape, ShapeKind, SlideAttrs, SlidesPdf, Step, Stroke,
    SymbolList, TableBox, TextBody, TextBox, Transition, Trigger, TypstBox, Video,
};
use decker_text::{CharStyle, Inline, Text};

use super::tests::{color, part, parts, PICTURE};
use super::write;

/// A slide holding one element, written: the XML of the slide, and the diagnostics.
fn alone(attrs: ElementAttrs, kind: ElementKind) -> (String, Vec<Diagnostic>) {
    on_slide(SlideAttrs::default(), attrs, kind)
}

/// [`alone`], on a slide of given attributes.
fn on_slide(slide: SlideAttrs, attrs: ElementAttrs, kind: ElementKind) -> (String, Vec<Diagnostic>) {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("dot.png"), PICTURE).expect("written");
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(slide);
    presentation.push_element(&Container::Slide(slide), attrs, kind);
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
        .expect("written");
    (part(&parts(&written.bytes), "ppt/slides/slide1.xml"), written.diagnostics)
}

/// Attributes of an element in a rectangle.
fn at(x: f64, y: f64, width: f64, height: f64) -> ElementAttrs {
    ElementAttrs { rect: Rect::new(x, y, width, height), ..ElementAttrs::default() }
}

/// A text box of paragraphs.
fn text_box(paragraphs: Vec<Paragraph>) -> ElementKind {
    ElementKind::Text(TextBox { body: TextBody { paragraphs, ..TextBody::default() }, ..TextBox::default() })
}

/// The codes of diagnostics.
fn codes(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|diagnostic| diagnostic.code).collect()
}

#[test]
fn a_text_box_has_its_runs_their_styles_its_lists_and_alignment() {
    let bold = CharStyle { bold: true, color: Some(color(1, 2, 3).into()), ..CharStyle::default() };
    let words = Text::from_inlines(vec![Inline::run("plain ", CharStyle::default()), Inline::run("bold", bold)]);
    let paragraphs = vec![
        Paragraph {
            text: words,
            align: Some(Align::Right),
            size: Some(30.0),
            font: Some("Lato".into()),
            ..Paragraph::default()
        },
        Paragraph { bullet: Some(2), ..Paragraph::plain("deep") },
    ];
    let (slide, diagnostics) = alone(at(10.0, 20.0, 300.0, 100.0), text_box(paragraphs));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(slide.contains("<p:cNvSpPr txBox=\"1\"/>"), "{slide}");
    assert!(slide.contains("<a:off x=\"127000\" y=\"254000\"/><a:ext cx=\"3810000\" cy=\"1270000\"/>"), "{slide}");
    assert!(slide.contains("algn=\"r\""), "{slide}");
    assert!(slide.contains("<a:rPr sz=\"3000\" b=\"1\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"010203\"/></a:solidFill><a:latin typeface=\"Lato\"/>"), "{slide}");
    assert!(slide.contains("<a:t>plain </a:t>"), "{slide}");
    assert!(slide.contains("lvl=\"2\""), "{slide}");
    assert!(slide.contains("<a:buChar"), "{slide}");
}

#[test]
fn the_slide_number_is_a_field() {
    let (slide, _) = alone(at(0.0, 0.0, 50.0, 20.0), text_box(vec![Paragraph::plain("Page {{slide}}")]));
    assert!(slide.contains("<a:t>Page </a:t>"), "{slide}");
    assert!(slide.contains("type=\"slidenum\""), "{slide}");
}

#[test]
fn the_numbers_are_those_of_the_pdf_when_slides_are_hidden() {
    let mut presentation = Presentation::new();
    presentation.push_layout(Layout { name: "Foot".into(), ..Layout::default() });
    let foot = text_box(vec![Paragraph::plain("{{slide}} of {{slides}}")]);
    presentation.push_element(&Container::Layout("Foot".into()), at(0.0, 500.0, 80.0, 20.0), foot);
    for tags in ["", "handout", ""] {
        let only = decker_doc::tags_in([tags]);
        presentation.push_slide(SlideAttrs { layout: Some("Foot".into()), only, ..SlideAttrs::default() });
    }
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let parts = parts(&written.bytes);
    assert!(!part(&parts, "ppt/slideLayouts/slideLayout1.xml").contains("slidenum"), "on each slide instead");
    for (rank, number) in ["1", "1.1", "2"].into_iter().enumerate() {
        let slide = part(&parts, &format!("ppt/slides/slide{}.xml", rank + 1));
        assert!(slide.contains(&format!("<a:t>{number}</a:t>")) && slide.contains("<a:t> of 2</a:t>"), "{slide}");
        assert!(!slide.contains("slidenum"), "{slide}");
    }
    assert_eq!(written.diagnostics.iter().map(|one| one.code).collect::<Vec<_>>(), ["pptx.numbers"]);
}

#[test]
fn a_picture_is_cropped_masked_flipped_and_rotated() {
    let picture = PictureBox {
        picture: Picture {
            source: "dot.png".into(),
            crop: Some(decker_doc::Crop { left: 0.0, top: 0.5, right: 0.25, bottom: 0.0 }),
            ..Picture::default()
        },
        mask: Mask::Ellipse,
        flip_vertical: true,
        ..PictureBox::default()
    };
    let attrs = ElementAttrs { rotation: 90.0, ..at(0.0, 0.0, 100.0, 100.0) };
    let (slide, diagnostics) = alone(attrs, ElementKind::Picture(picture));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(slide.contains("<p:pic>"), "{slide}");
    // The picture is one point wide: a quarter of a point is a quarter of it.
    assert!(slide.contains("<a:srcRect l=\"0\" t=\"50000\" r=\"25000\" b=\"0\"/>"), "{slide}");
    assert!(slide.contains("prst=\"ellipse\""), "{slide}");
    assert!(slide.contains("<a:xfrm rot=\"5400000\" flipV=\"1\">"), "{slide}");
}

#[test]
fn a_picture_powerpoint_cannot_show_is_a_stand_in_and_reported() {
    let picture =
        PictureBox { picture: Picture { source: "plot.svg".into(), ..Picture::default() }, ..PictureBox::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 100.0, 100.0), ElementKind::Picture(picture));
    assert_eq!(codes(&diagnostics), ["pptx.picture"]);
    assert!(diagnostics[0].message.starts_with("Slide 1: "), "{diagnostics:?}");
    assert!(!slide.contains("<p:pic>"), "{slide}");
}

#[test]
fn shapes_have_their_geometry_fill_and_outline() {
    let shape = Shape {
        kind: ShapeKind::Rectangle,
        fill: Some(color(0xff, 0, 0).into()),
        stroke: Some(Stroke::new(color(0, 0, 0xff), 3.0)),
        ..Shape::default()
    };
    let (slide, _) = alone(at(0.0, 0.0, 100.0, 50.0), ElementKind::Shape(shape));
    assert!(slide.contains("<a:prstGeom prst=\"rect\">"), "{slide}");
    assert!(slide.contains("<a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill>"), "{slide}");
    assert!(slide.contains("<a:ln w=\"38100\"><a:solidFill><a:srgbClr val=\"0000FF\"/>"), "{slide}");
    let stroke = Some(Stroke { dash: Dash::Dotted, ..Stroke::new(color(0, 0, 0), 1.0) });
    let dotted = Shape { kind: ShapeKind::Arrow, stroke, ..Shape::default() };
    let (slide, _) = alone(at(0.0, 0.0, 100.0, 50.0), ElementKind::Shape(dotted));
    assert!(slide.contains("</a:solidFill><a:prstDash val=\"sysDot\"/><a:tailEnd"), "the schema orders them: {slide}");
    let line = Shape { kind: ShapeKind::Line, stroke: Some(Stroke::new(color(0, 0, 0), 1.0)), ..Shape::default() };
    let (slide, _) = alone(at(0.0, 0.0, 100.0, 50.0), ElementKind::Shape(line));
    assert!(slide.contains("prst=\"line\""), "{slide}");
    assert!(!slide.contains("tailEnd"), "a line has no arrowhead: {slide}");
}

#[test]
fn a_paragraph_has_its_spaces_before_its_sign() {
    let spaced = Paragraph {
        bullet: Some(0),
        space_before: Some(6.0),
        space_after: Some(12.5),
        line_spacing: Some(1.5),
        ..Paragraph::plain("Tide")
    };
    let (slide, _) = alone(at(0.0, 0.0, 100.0, 50.0), text_box(vec![spaced, Paragraph::plain("Wave")]));
    let spaces = "<a:lnSpc><a:spcPct val=\"150000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"600\"/></a:spcBef>\
                  <a:spcAft><a:spcPts val=\"1250\"/></a:spcAft><a:bu";
    assert!(slide.contains(spaces), "{slide}");
    assert_eq!(slide.matches("spcPts").count(), 2, "the other says none: {slide}");
}

#[test]
fn a_table_has_its_grid_its_merges_and_its_fills() {
    let mut table = Table::new(2, 3);
    table.rows[0] = vec![Text::plain("wide"), Text::new(), Text::plain("c")];
    table.merges =
        vec![Merge { row: 0, column: 0, rows: 1, columns: 2 }, Merge { row: 0, column: 2, rows: 2, columns: 1 }];
    let table = TableBox { table, ..TableBox::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 300.0, 60.0), ElementKind::Table(table));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(slide.matches("<a:gridCol w=\"1270000\"/>").count(), 3, "{slide}");
    assert!(slide.contains("<a:tc gridSpan=\"2\">"), "{slide}");
    assert!(slide.contains("<a:tc hMerge=\"1\">"), "{slide}");
    assert!(slide.contains("<a:tc rowSpan=\"2\">"), "{slide}");
    assert!(slide.contains("<a:tc vMerge=\"1\">"), "{slide}");
    assert!(slide.contains("<a:tblPr firstRow=\"1\"/>"), "{slide}");
}

#[test]
fn a_rotated_table_is_written_upright_and_reported() {
    let attrs = ElementAttrs { rotation: 10.0, ..at(0.0, 0.0, 100.0, 40.0) };
    let (slide, diagnostics) =
        alone(attrs, ElementKind::Table(TableBox { table: Table::new(1, 1), ..TableBox::default() }));
    assert_eq!(codes(&diagnostics), ["pptx.table"]);
    assert!(!slide.contains("rot="), "{slide}");
}

#[test]
fn a_group_holds_its_elements_in_its_own_frame_and_rotates() {
    let place = tempfile::tempdir().expect("a folder");
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let half = |x: f64| ElementAttrs { rect: Rect::new(x, 0.0, 0.5, 1.0), ..ElementAttrs::default() };
    let inside = vec![
        presentation.new_element(half(0.0), ElementKind::Shape(Shape::default())),
        presentation.new_element(half(0.5), ElementKind::Shape(Shape::default())),
    ];
    let attrs = ElementAttrs { rotation: 45.0, ..at(100.0, 100.0, 200.0, 100.0) };
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Group(Group { elements: inside }));
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
        .expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    assert!(slide.contains("<p:grpSp>"), "{slide}");
    assert!(slide.contains("<a:xfrm rot=\"2700000\"><a:off x=\"1270000\" y=\"1270000\"/>"), "{slide}");
    assert!(slide.contains("<a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"2540000\" cy=\"1270000\"/>"), "{slide}");
    assert!(slide.contains("<a:off x=\"1270000\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/>"), "{slide}");
}

#[test]
fn a_formula_is_office_math_with_a_picture_beside() {
    let formula = Formula { source: "x^2".into(), ..Formula::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 200.0, 50.0), ElementKind::Formula(formula));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(slide.contains("<mc:Choice Requires=\"a14\">"), "{slide}");
    assert!(slide.contains("<a14:m><m:oMathPara>"), "{slide}");
    assert!(slide.contains("<m:sSup>"), "{slide}");
    assert!(slide.contains("<mc:Fallback>"), "{slide}");
    let (_, beside) = slide.split_once("<mc:Fallback>").expect("a picture for programs without Office math");
    assert!(beside.contains("<p:pic>") && beside.contains("<a:blip r:embed="), "{slide}");
}

#[test]
fn a_formula_word_math_cannot_hold_is_its_source_and_reported() {
    let formula = Formula { source: "nothing_known(x)".into(), ..Formula::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 200.0, 50.0), ElementKind::Formula(formula));
    assert_eq!(codes(&diagnostics), ["pptx.formula"]);
    assert!(!slide.contains("a14:m"), "{slide}");
    assert!(slide.contains("<a:t>nothing_known(x)</a:t>"), "{slide}");
}

#[test]
fn a_formula_in_text_is_office_math_in_the_paragraph() {
    let words = Text::from_inlines(vec![Inline::run("so ", CharStyle::default()), Inline::math("a/b")]);
    let (slide, _) =
        alone(at(0.0, 0.0, 200.0, 50.0), text_box(vec![Paragraph { text: words, ..Paragraph::default() }]));
    assert!(slide.contains("<a14:m><m:oMath><m:f>"), "{slide}");
    let (_, beside) = slide.split_once("<mc:Fallback>").expect("a picture for programs without Office math");
    assert!(beside.contains("<p:pic>") && beside.contains("descr=\"so "), "{slide}");
}

#[test]
fn typst_markup_is_a_picture_and_its_source_the_description() {
    let typst = TypstBox { source: "#circle(radius: 1cm)".into() };
    let (slide, diagnostics) = alone(at(10.0, 10.0, 100.0, 100.0), ElementKind::Typst(typst));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(slide.contains("descr=\"#circle(radius: 1cm)\" title=\"Typst drawing\""), "{slide}");
    assert!(slide.contains("asvg:svgBlip") && !slide.contains("prstDash"), "a vector picture: {slide}");
    // Two points wider on each side, for the lines along the edge.
    assert!(slide.contains("<a:off x=\"101600\" y=\"101600\"/><a:ext cx=\"1320800\" cy=\"1320800\"/>"), "{slide}");
}

#[test]
fn typst_markup_that_is_refused_is_a_placeholder_and_says_why() {
    let typst = TypstBox { source: "#no-such-function()".into() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 100.0, 100.0), ElementKind::Typst(typst));
    assert_eq!(codes(&diagnostics), ["pptx.typst"]);
    assert!(diagnostics[0].message.contains("unknown variable: no-such-function"), "{diagnostics:?}");
    assert!(slide.contains("prstDash") && slide.contains("#no-such-function()"), "a dashed frame: {slide}");
}

#[test]
fn an_outline_is_its_text_and_reported_once() {
    let outline = Outline { size: None, color: None, highlight: None, subsections: false };
    let (_, diagnostics) = alone(at(0.0, 0.0, 100.0, 100.0), ElementKind::Outline(outline));
    assert_eq!(codes(&diagnostics), ["pptx.outline"]);
}

#[test]
fn a_video_is_its_poster_or_a_stand_in_and_reported() {
    let video = Video { source: "clip.mp4".into(), poster: Some("dot.png".into()), ..Video::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 100.0, 100.0), ElementKind::Video(video));
    assert_eq!(codes(&diagnostics), ["pptx.video"]);
    assert!(slide.contains("<p:pic>"), "the poster: {slide}");
    let bare = Video { source: "clip.mp4".into(), ..Video::default() };
    let (slide, diagnostics) = alone(at(0.0, 0.0, 100.0, 100.0), ElementKind::Video(bare));
    assert_eq!(codes(&diagnostics), ["pptx.video"]);
    assert!(!slide.contains("<p:pic>"), "a stand-in: {slide}");
}

#[test]
fn a_webm_video_is_the_mp4_beside_it_or_says_what_to_do() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::create_dir(place.path().join("media")).expect("made");
    std::fs::write(place.path().join("media/tide.webm"), b"webm").expect("written");
    let video = Video { source: "media/tide.webm".into(), ..Video::default() };
    let attrs = at(0.0, 0.0, 100.0, 100.0);
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Video(video));
    let diagnostics =
        write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
            .expect("written")
            .diagnostics;
    assert_eq!(codes(&diagnostics), ["pptx.video"]);
    let said = &diagnostics[0].message;
    assert!(said.contains("Convert it to MP4") && said.contains("media/tide.mp4"), "{said}");
    std::fs::write(place.path().join("media/tide.mp4"), b"mp4").expect("written");
    let written = write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path())
        .expect("written");
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    assert!(parts(&written.bytes).iter().any(|(name, bytes)| name.ends_with(".mp4") && bytes == b"mp4"));
}

#[test]
fn transitions_are_powerpoint_s_with_their_length() {
    let slide = |effect, duration| SlideAttrs { transition: Transition { effect, duration }, ..SlideAttrs::default() };
    let (fade, _) = on_slide(slide(Effect::Fade, 0.8), at(0.0, 0.0, 1.0, 1.0), ElementKind::Shape(Shape::default()));
    assert!(fade.contains("<p:transition spd=\"med\" p14:dur=\"800\"><p:fade/></p:transition>"), "{fade}");
    let (push, _) = on_slide(slide(Effect::Push, 2.0), at(0.0, 0.0, 1.0, 1.0), ElementKind::Shape(Shape::default()));
    assert!(push.contains("<p:push dir=\"l\"/>"), "{push}");
    let (cut, _) = on_slide(slide(Effect::Cut, 0.0), at(0.0, 0.0, 1.0, 1.0), ElementKind::Shape(Shape::default()));
    assert!(!cut.contains("p:transition"), "{cut}");
}

#[test]
fn builds_are_animations_of_the_main_sequence() {
    let steps = vec![
        Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() },
        Step::appear(1),
        Step {
            at: 2,
            changes: Changes { rotation: Some(90.0), ..Changes::default() },
            easing: Easing::Linear,
            duration: 1.0,
            ..Step::default()
        },
        Step {
            at: 2,
            changes: Changes { fill: Some(color(0, 0xff, 0).into()), ..Changes::default() },
            trigger: Trigger::After,
            order: 1,
            duration: 0.5,
            ..Step::default()
        },
        Step::disappear(3),
    ];
    let attrs = ElementAttrs { steps, ..at(0.0, 0.0, 100.0, 100.0) };
    let (slide, diagnostics) = alone(attrs, ElementKind::Shape(Shape::default()));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(slide.contains("nodeType=\"mainSeq\""), "{slide}");
    assert_eq!(slide.matches("<p:cond delay=\"indefinite\"/>").count(), 3, "three clicks: {slide}");
    assert!(slide.contains("presetClass=\"entr\""), "{slide}");
    assert!(slide.contains("<p:animRot by=\"5400000\">"), "{slide}");
    assert!(slide.contains("nodeType=\"afterEffect\""), "{slide}");
    assert!(slide.contains("<p:cond delay=\"1000\"/>"), "the fill waits for the rotation: {slide}");
    assert!(slide.contains("<p:attrName>fillcolor</p:attrName>"), "{slide}");
    assert!(slide.contains("presetClass=\"exit\""), "{slide}");
    assert!(!slide.contains("hidden=\"1\""), "it is shown later: {slide}");
}

#[test]
fn a_move_is_a_motion_path_and_a_scale() {
    let bigger = Rect::new(100.0, 0.0, 200.0, 100.0);
    let steps = vec![Step { at: 1, changes: Changes { rect: Some(bigger), ..Changes::default() }, ..Step::default() }];
    let attrs = ElementAttrs { steps, ..at(0.0, 0.0, 100.0, 100.0) };
    let (slide, _) = alone(attrs, ElementKind::Shape(Shape::default()));
    assert!(slide.contains("<p:animMotion"), "{slide}");
    assert!(slide.contains("<p:by x=\"200000\" y=\"100000\"/>"), "{slide}");
}

#[test]
fn an_element_never_shown_is_hidden_and_a_change_before_the_first_click_is_reported() {
    let hide = Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() };
    let attrs = ElementAttrs { steps: vec![hide], ..at(0.0, 0.0, 10.0, 10.0) };
    let (slide, diagnostics) = alone(attrs, ElementKind::Shape(Shape::default()));
    assert!(slide.contains("hidden=\"1\""), "{slide}");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let turn = Step { changes: Changes { rotation: Some(10.0), ..Changes::default() }, ..Step::default() };
    let attrs = ElementAttrs { steps: vec![turn], ..at(0.0, 0.0, 10.0, 10.0) };
    let (_, diagnostics) = alone(attrs, ElementKind::Shape(Shape::default()));
    assert_eq!(codes(&diagnostics), ["pptx.build"]);
}

#[test]
fn a_slide_on_a_missing_layout_is_reported() {
    let slide = SlideAttrs { layout: Some("Nowhere".into()), ..SlideAttrs::default() };
    let (_, diagnostics) = on_slide(slide, at(0.0, 0.0, 1.0, 1.0), ElementKind::Shape(Shape::default()));
    assert_eq!(codes(&diagnostics), ["pptx.layout"]);
}

#[test]
fn a_line_is_attached_to_the_boxes_it_touches() {
    let mut presentation = Presentation::new();
    let on = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let shape = |kind| ElementKind::Shape(Shape { kind, ..Shape::default() });
    presentation.push_element(&on, at(100.0, 100.0, 80.0, 40.0), shape(ShapeKind::Rectangle));
    presentation.push_element(&on, at(300.0, 200.0, 80.0, 40.0), shape(ShapeKind::Ellipse));
    // From the right side of the box to the left of the ellipse, and one that touches nothing.
    presentation.push_element(&on, at(180.0, 120.0, 120.0, 100.0), shape(ShapeKind::Arrow));
    presentation.push_element(&on, at(500.0, 120.0, 120.0, 100.0), shape(ShapeKind::Line));
    let node = |x, y| PathNode { point: Point { x, y }, before: None, after: None };
    let path = vec![node(0.0, 1.0), node(0.25, 1.0), node(0.25, 0.0), node(1.0, 0.0)];
    let bent = Shape { kind: ShapeKind::Path, path, ..Shape::default() };
    presentation.push_element(&on, at(500.0, 300.0, 100.0, 50.0), ElementKind::Shape(bent));
    let written = write(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    let (first, second) = (id_of(&slide, "Shape 2"), id_of(&slide, "Shape 3"));
    let ends = format!("<a:stCxn id=\"{first}\" idx=\"3\"/><a:endCxn id=\"{second}\" idx=\"2\"/>");
    assert!(slide.contains(&ends), "{slide}");
    assert_eq!((slide.matches("<p:cxnSp>").count(), slide.matches("<a:stCxn").count()), (3, 1));
    assert!(slide.contains("bentConnector3\"><a:avLst><a:gd name=\"adj1\" fmla=\"val 25000\"/>"), "{slide}");
}

/// The id of the shape of a name.
fn id_of(slide: &str, name: &str) -> String {
    let before = slide.split(&format!("\" name=\"{name}\"")).next().expect("the shape");
    before.rsplit('"').next().unwrap_or_default().to_string()
}

#[test]
fn a_text_that_shrinks_says_how_much() {
    let fit = |lines: usize| {
        let mut presentation = Presentation::new();
        let on = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let paragraphs =
            vec![Paragraph { font: Some("Fira Sans".into()), size: Some(20.0), ..Paragraph::plain("tide") }; lines];
        let body = TextBody { paragraphs, shrink: true, ..TextBody::default() };
        let text = ElementKind::Text(TextBox { body, ..TextBox::default() });
        presentation.push_element(&on, at(100.0, 100.0, 400.0, 400.0), text);
        let written = write(
            &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
            std::path::Path::new("."),
        )
        .expect("written");
        let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
        slide.split("<a:normAutofit").nth(1).and_then(|rest| rest.split("/>").next()).map(String::from)
    };
    assert_eq!(fit(2).as_deref(), Some(""));
    assert_eq!(fit(26).as_deref(), Some(" fontScale=\"77500\" lnSpcReduction=\"20000\""));
}

/// Two groups; one notation is used by no slide, and one has arguments and a formula in its meaning.
const NOTATIONS: &str = "languages = ['en']\n[groups.flow]\ntitle = 'Flow'\n[notations.depth]\nsymbol = 'h'\n\
    description = 'Depth'\nunits = 'm/s'\n[notations.average]\ngroup = 'flow'\narguments = 1\n\
    symbol = 'overline(#1)'\ndescription = 'Mean over $depth$'\n[notations.unused]\ngroup = 'flow'\nsymbol = 'z'\n\
    description = 'Never'\n";

#[test]
fn the_list_of_symbols_is_a_table_of_those_the_slides_use() {
    let set = NotationSet::from_toml(NOTATIONS).expect("notations");
    let mut presentation = Presentation::new();
    let shown = presentation.push_slide(SlideAttrs::default());
    let formula = Formula { source: "average(depth)".into(), ..Formula::default() };
    presentation.push_element(&Container::Slide(shown), at(0.0, 0.0, 300.0, 60.0), ElementKind::Formula(formula));
    let listing = presentation.push_slide(SlideAttrs::default());
    let list = ElementKind::Symbols(SymbolList::default());
    presentation.push_element(&Container::Slide(listing), at(50.0, 100.0, 800.0, 400.0), list.clone());
    let place = std::path::Path::new(".");
    let written = write(
        &presentation
            .printed(SlidesPdf::Everything, Asked { notations: Some(&set), ..Default::default() })
            .expect("slides"),
        place,
    )
    .expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide2.xml");
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    for said in ["<a:t>Depth</a:t>", "<a:t>Mean over </a:t>", "<a:t>Flow</a:t>", "gridSpan=\"3\""] {
        assert!(slide.contains(said), "{said}: {slide}");
    }
    assert!(!slide.contains("Never"), "{slide}");
    assert_eq!(slide.matches("<a:tr ").count(), 4, "two notations, a title, and the rest of the box: {slide}");
    // Without notations it is a box with nothing in it.
    let written =
        write(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place).expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide2.xml");
    assert!(!slide.contains("<a:tbl>"), "{slide}");
}
