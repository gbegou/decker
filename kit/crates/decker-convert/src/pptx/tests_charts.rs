//! Tests of charts in the PowerPoint export: which are charts of PowerPoint, and how they come back.

use decker_doc::Asked;
use decker_slides::{Container, ElementAttrs, ElementKind, Group, Presentation, Rect, SlideAttrs, SlidesPdf, TypstBox};

use super::tests::{part, parts};
use super::write;

/// The chart of columns of the samples, as the import writes it.
const COLUMNS: &str = include_str!("../from_pptx/charts/samples/columns.typ");

/// A chart like the one of the command Chart: its colors are the theme's.
fn of_the_theme() -> String {
    let (before, rest) = COLUMNS.split_once("#let colors = ").expect("its colors");
    let (_, after) = rest.split_once('\n').expect("a line");
    format!("{before}#let colors = (theme.accent, theme.quiet,)\n{after}")
}

/// A presentation of one slide with an element.
fn with(attrs: ElementAttrs, kind: ElementKind) -> Presentation {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    presentation.push_element(&Container::Slide(slide), attrs, kind);
    presentation
}

/// A Typst element.
fn typst(source: &str) -> ElementKind {
    ElementKind::Typst(TypstBox { source: source.to_string() })
}

/// The place of the elements.
fn attrs(rotation: f64) -> ElementAttrs {
    ElementAttrs { rect: Rect::new(40.0, 50.0, 400.0, 300.0), rotation, ..ElementAttrs::default() }
}

/// The element of the only slide of a PowerPoint file.
fn read_back(bytes: &[u8]) -> ElementKind {
    let read = crate::from_pptx::read(bytes).expect("read");
    read.presentation.slides()[0].elements[0].kind.clone()
}

#[test]
fn a_chart_is_a_chart_of_powerpoint_with_its_workbook() {
    let written = write(
        &with(attrs(0.0), typst(COLUMNS)).printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    assert_eq!(written.diagnostics, []);
    let parts = parts(&written.bytes);
    let slide = part(&parts, "ppt/slides/slide1.xml");
    assert!(slide.contains("<p:graphicFrame>") && !slide.contains("<p:pic>"), "{slide}");
    assert!(part(&parts, "ppt/slides/_rels/slide1.xml.rels").contains("../charts/chart1.xml"));
    let chart = part(&parts, "ppt/charts/chart1.xml");
    assert!(chart.contains("<c:f>Sheet1!$C$2:$C$"), "{chart}");
    assert!(part(&parts, "ppt/charts/_rels/chart1.xml.rels").contains("../embeddings/Microsoft_Excel_Sheet1.xlsx"));
    let types = part(&parts, "[Content_Types].xml");
    assert!(types.contains("Extension=\"xlsx\"") && types.contains("drawingml.chart+xml"), "{types}");
    let workbook = parts.get("ppt/embeddings/Microsoft_Excel_Sheet1.xlsx").expect("a workbook");
    let sheet = part(&super::tests::parts(workbook), "xl/worksheets/sheet1.xml");
    assert!(sheet.contains("<c r=\"B2\"><v>0.44</v></c>"), "{sheet}");
}

#[test]
fn a_chart_comes_back_as_it_was_unless_powerpoint_changed_it() {
    let source = of_the_theme();
    let written = write(
        &with(attrs(0.0), typst(&source)).printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        std::path::Path::new("."),
    )
    .expect("written");
    assert_eq!(read_back(&written.bytes), typst(&source), "the colors of the theme are still named");
    // Another number, as PowerPoint writes it in the part.
    let changed: Vec<(String, Vec<u8>)> = parts(&written.bytes)
        .into_iter()
        .map(|(name, bytes)| match name.as_str() {
            "ppt/charts/chart1.xml" => {
                let text = String::from_utf8(bytes).expect("text").replace("<c:v>0.44</c:v>", "<c:v>0.77</c:v>");
                (name, text.into_bytes())
            }
            _ => (name, bytes),
        })
        .collect();
    let ElementKind::Typst(back) = read_back(&crate::docx::package::zip(&changed).expect("zipped")) else {
        panic!("not a Typst element");
    };
    assert!(back.source.contains("0.77") && !back.source.contains("0.44"), "{}", back.source);
}

#[test]
fn a_chart_that_powerpoint_cannot_show_is_a_picture() {
    let picture = |presentation: &Presentation| {
        let written = write(
            &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
            std::path::Path::new("."),
        )
        .expect("written");
        let parts = parts(&written.bytes);
        assert!(!parts.iter().any(|(name, _)| name.starts_with("ppt/charts/")));
        part(&parts, "ppt/slides/slide1.xml").contains("<p:pic>")
    };
    assert!(picture(&with(attrs(20.0), typst(COLUMNS))), "turned");
    let drawn_on = COLUMNS.replace("plot.add-bar(", "plot.add(domain: (0, 2), x => x)\n        plot.add-bar(");
    assert_ne!(drawn_on, COLUMNS);
    assert!(picture(&with(attrs(0.0), typst(&drawn_on))), "a curve was drawn on it");
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let inside = ElementAttrs { rect: Rect::new(0.0, 0.0, 1.0, 1.0), ..ElementAttrs::default() };
    let inside = presentation.new_element(inside, typst(COLUMNS));
    let group = ElementKind::Group(Group { elements: vec![inside] });
    presentation.push_element(&Container::Slide(slide), attrs(30.0), group);
    assert!(picture(&presentation), "in a group that is turned");
}
