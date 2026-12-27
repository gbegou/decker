//! Tests of the charts, the SmartArt and the text boxes of a Word file.

use decker_doc::BlockKind;
use decker_slides::ElementKind;

use super::tests::{docx, p, r};
use super::{read, Imported};

/// The relationships of a file with a chart and a diagram.
const RELATIONSHIPS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="diagrams/data1.xml"/><Relationship Id="rId3" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="diagrams/drawing1.xml"/><Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#;

/// A theme with two colors.
const THEME: &str = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="Own"><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:accent1><a:srgbClr val="123456"/></a:accent1></a:clrScheme></a:themeElements></a:theme>"#;

/// A chart of one series.
const CHART: &str = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:ser><c:tx><c:strRef><c:strCache><c:pt idx="0"><c:v>Speed</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Top</c:v></c:pt></c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache><c:pt idx="0"><c:v>0.44</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;

/// The texts of a diagram, a cycle of two; `extension` names the part of its shapes.
fn texts(extension: &str) -> String {
    let text = |id: u32, words: &str| {
        format!("<dgm:pt modelId=\"{id}\"><dgm:t><a:p><a:r><a:t>{words}</a:t></a:r></a:p></dgm:t></dgm:pt>")
    };
    format!(
        "<dgm:dataModel xmlns:dgm=\"http://schemas.openxmlformats.org/drawingml/2006/diagram\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><dgm:ptLst><dgm:pt modelId=\"0\" type=\"doc\">\
         <dgm:prSet loTypeId=\"urn:microsoft.com/office/officeart/2005/8/layout/cycle2\"/></dgm:pt>{}{}</dgm:ptLst>\
         <dgm:cxnLst><dgm:cxn srcId=\"0\" destId=\"2\" srcOrd=\"1\"/><dgm:cxn srcId=\"0\" destId=\"1\" srcOrd=\"0\"/>\
         </dgm:cxnLst>{extension}</dgm:dataModel>",
        text(1, "Plan"),
        text(2, "Check")
    )
}

/// The extension of the texts that names the part of the shapes.
const EXTENSION: &str = r#"<dgm:extLst><a:ext uri="x"><dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="rId3"/></a:ext></dgm:extLst>"#;

/// The shapes of the diagram: one, with white words by its style.
const SHAPES: &str = r#"<dsp:drawing xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dsp:spTree><dsp:nvGrpSpPr/><dsp:grpSpPr/><dsp:sp modelId="{1}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm><a:off x="1270000" y="127000"/><a:ext cx="2540000" cy="1270000"/></a:xfrm><a:prstGeom prst="chevron"><a:avLst/></a:prstGeom></dsp:spPr><dsp:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dsp:style><dsp:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="1400"/><a:t>Plan</a:t></a:r></a:p></dsp:txBody></dsp:sp></dsp:spTree></dsp:drawing>"#;

/// A drawing of 400 by 200 points around a graphic of the kind `uri`.
fn drawing(uri: &str, inner: &str) -> String {
    format!(
        "<w:drawing><wp:inline><wp:extent cx=\"5080000\" cy=\"2540000\"/><wp:docPr id=\"1\" name=\"Chart 1\" descr=\"What \
         it shows\"/><a:graphic><a:graphicData uri=\"{uri}\">{inner}</a:graphicData></a:graphic></wp:inline></w:drawing>"
    )
}

/// The drawing of the chart.
fn chart() -> String {
    drawing(
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "<c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId1\"/>",
    )
}

/// The drawing of the diagram.
fn diagram() -> String {
    drawing(
        "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        "<dgm:relIds xmlns:dgm=\"http://schemas.openxmlformats.org/drawingml/2006/diagram\" r:dm=\"rId2\"/>",
    )
}

/// A picture, as in a fallback.
fn picture() -> String {
    drawing("http://schemas.openxmlformats.org/drawingml/2006/picture", "<a:blip r:embed=\"rId9\"/>")
}

/// A choice between a new way and an old one.
fn choice(new: &str, old: &str) -> String {
    format!(
        "<w:r><mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice \
         Requires=\"x\">{new}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent></w:r>"
    )
}

/// Reads a body, with the parts of the chart and of the diagram, its texts being `texts`.
fn import(body: &str, texts: &str) -> Imported {
    import_with(body, texts, SHAPES)
}

/// The same, with other shapes for the diagram.
fn import_with(body: &str, texts: &str, shapes: &str) -> Imported {
    let extra = [
        ("word/_rels/document.xml.rels", RELATIONSHIPS),
        ("word/theme/theme1.xml", THEME),
        ("word/charts/chart1.xml", CHART),
        ("word/diagrams/data1.xml", texts),
        ("word/diagrams/drawing1.xml", shapes),
    ];
    read(&docx(body, &extra)).expect("read")
}

/// The element of a drawing among the files read, of which there is one.
fn drawn(imported: &Imported, name: &str) -> decker_slides::Element {
    let file = imported.files.iter().find(|file| file.name == format!("{name}/presentation.toml")).expect("a drawing");
    let text = String::from_utf8(file.content.clone()).expect("text");
    let drawing = decker_slides::format::read(&text, &Default::default()).expect("a presentation");
    let [element] = drawing.slides()[0].elements.as_slice() else { panic!("one element: {text}") };
    element.clone()
}

/// The codes of what was said.
fn codes(imported: &Imported) -> Vec<&str> {
    imported.diagnostics.iter().map(|said| said.code).collect()
}

#[test]
fn a_chart_is_a_figure_with_its_numbers() {
    let body = p("", &format!("<w:r>{}</w:r>", chart())) + &p("Caption", &r("Figure 1: The speeds."));
    let imported = import(&body, "");
    let blocks = imported.document.blocks();
    let BlockKind::Figure(figure) = &blocks[0].kind else { panic!("a figure: {blocks:?}") };
    assert_eq!(figure.pictures[0].source, "figures/chart1.drawing");
    assert_eq!(figure.pictures[0].alt, "What it shows");
    assert_eq!((figure.caption.to_plain().as_str(), figure.width), ("The speeds.", None));
    let ElementKind::Typst(typst) = drawn(&imported, "figures/chart1.drawing").kind else { panic!("Typst") };
    assert!(typst.source.contains("(\"Top\", 0.44)") && typst.source.contains("rgb(\"#123456\")"), "{}", typst.source);
    assert_eq!(codes(&imported), ["docx.graphic"]);
}

#[test]
fn a_diagram_is_a_drawing_of_its_shapes() {
    let imported = import(&p("", &format!("<w:r>{}</w:r>", diagram())), &texts(EXTENSION));
    let element = drawn(&imported, "figures/diagram1.drawing");
    assert_eq!(element.attrs.rect, decker_slides::Rect::new(100.0, 10.0, 200.0, 100.0));
    let ElementKind::Shape(shape) = element.kind else { panic!("a shape") };
    assert_eq!((shape.path.len(), shape.closed), (6, true), "a chevron");
    assert_eq!(shape.fill.and_then(decker_text::Paint::fixed).map(|color| color.to_hex()).as_deref(), Some("#123456"));
    let decker_text::InlineKind::Run(run) = &shape.body.paragraphs[0].text.inlines()[0].kind else { panic!("words") };
    assert_eq!(
        (run.text.as_str(), run.style.color.and_then(decker_text::Paint::fixed).map(|color| color.to_hex())),
        ("Plan", Some("#ffffff".into()))
    );
}

#[test]
fn a_diagram_without_shapes_is_drawn_from_its_texts() {
    let imported = import(&p("", &format!("<w:r>{}</w:r>", diagram())), &texts(""));
    let ElementKind::Typst(typst) = drawn(&imported, "figures/diagram1.drawing").kind else { panic!("Typst") };
    assert!(typst.source.contains("#let items = (\n  (\"Plan\",),\n  (\"Check\",),\n)"), "{}", typst.source);
    for layout in ["cycle2", "hierarchy1", "process1", "default"] {
        let imported = import(&p("", &format!("<w:r>{}</w:r>", diagram())), &texts("").replace("cycle2", layout));
        let text = String::from_utf8(imported.files[0].content.clone()).expect("text");
        let engine = decker_typeset::Engine::new();
        let done = decker_typeset::typeset_drawing(&engine, &text, None, "a.drawing", &[]).expect("typeset");
        assert_eq!(done.problems, Vec::<String>::new(), "{layout}");
    }
}

/// A chart of Office 2016 of a kind, with a picture of it for older programs.
fn newer_chart(kind: &str) -> Imported {
    let uri = "http://schemas.microsoft.com/office/drawing/2014/chartex";
    let new = drawing(uri, &format!("<cx:chart xmlns:cx=\"{uri}\" r:id=\"rId10\"/>"));
    let part = format!(
        "<cx:chartSpace xmlns:cx=\"{uri}\"><cx:chartData><cx:data id=\"0\"><cx:strDim type=\"cat\"><cx:lvl><cx:pt \
         idx=\"0\">Seen</cx:pt><cx:pt idx=\"1\">Kept</cx:pt></cx:lvl></cx:strDim><cx:numDim type=\"val\"><cx:lvl><cx:pt \
         idx=\"0\">9</cx:pt><cx:pt idx=\"1\">2</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart>\
         <cx:plotArea><cx:plotAreaRegion><cx:series layoutId=\"{kind}\"><cx:dataId val=\"0\"/></cx:series>\
         </cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"
    );
    let link = "<Relationship Id=\"rId10\" Type=\"http://schemas.microsoft.com/office/2014/relationships/chartEx\" \
                Target=\"charts/chartEx1.xml\"/></Relationships>";
    let links = RELATIONSHIPS.replace("</Relationships>", link);
    let extra = [("word/_rels/document.xml.rels", links.as_str()), ("word/charts/chartEx1.xml", part.as_str())];
    read(&docx(&p("", &choice(&new, &picture())), &extra)).expect("read")
}

#[test]
fn a_chart_of_office_2016_is_drawn_from_its_numbers_and_a_map_is_its_picture() {
    let imported = newer_chart("funnel");
    let ElementKind::Typst(typst) = drawn(&imported, "figures/chart1.drawing").kind else { panic!("Typst") };
    assert!(typst.source.contains("(\"Kept\", 2)"), "{}", typst.source);
    let imported = newer_chart("regionMap");
    let blocks = imported.document.blocks();
    let BlockKind::Figure(figure) = &blocks[0].kind else { panic!("a figure: {blocks:?}") };
    assert_eq!(figure.pictures[0].source, "media/image1.png");
    assert!(codes(&imported).contains(&"docx.chart-picture"), "{:?}", codes(&imported));
}

#[test]
fn a_text_box_is_paragraphs_after_its_paragraph() {
    let light = "<w:r><w:rPr><w:color w:val=\"FFFFFF\"/></w:rPr><w:t>Beside</w:t></w:r>";
    let boxed = format!(
        "<w:txbxContent>{}{}</w:txbxContent>",
        p("", light),
        p("", &format!("<w:r>{}</w:r>", picture())) + &p("Caption", &r("Figure 1: In a box."))
    );
    let shape = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
    let old = format!("<w:pict>{boxed}</w:pict>");
    let body = p("", &(r("Around.") + &choice(&drawing(shape, &boxed), &old))) + &p("", &r("After."));
    let imported = import(&body, "");
    let blocks = imported.document.blocks();
    let [BlockKind::Paragraph(first), BlockKind::Paragraph(beside), BlockKind::Figure(figure), BlockKind::Paragraph(_)] =
        [&blocks[0].kind, &blocks[1].kind, &blocks[2].kind, &blocks[3].kind]
    else {
        panic!("{blocks:?}")
    };
    assert_eq!((first.text.to_plain().as_str(), beside.text.to_plain().as_str()), ("Around.", "Beside"));
    // White words would be lost on the page.
    assert_eq!(
        beside.text,
        decker_text::Text::from_inlines(vec![decker_text::Inline::run("Beside", Default::default())])
    );
    assert_eq!(figure.caption.to_plain(), "In a box.");
    assert_eq!((blocks.len(), codes(&imported)), (4, vec!["docx.text-box"]));
}

#[test]
fn the_words_of_a_diagram_stand_where_it_says() {
    let words = |place: &str| {
        let shapes = SHAPES.replace("</dsp:txBody>", &format!("</dsp:txBody><dsp:txXfrm{place}</dsp:txXfrm>"));
        let imported = import_with(&p("", &format!("<w:r>{}</w:r>", diagram())), &texts(EXTENSION), &shapes);
        let file = imported.files.iter().find(|file| file.name.ends_with("/presentation.toml")).expect("a drawing");
        let text = String::from_utf8(file.content.clone()).expect("text");
        let drawing = decker_slides::format::read(&text, &Default::default()).expect("a presentation");
        let elements = &drawing.slides()[0].elements;
        elements
            .iter()
            .map(|element| match &element.kind {
                ElementKind::Shape(shape) => (shape.body.to_plain(), element.attrs.rect.x, element.attrs.rotation),
                ElementKind::Text(own) => (own.body.to_plain(), element.attrs.rect.x, element.attrs.rotation),
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    let plain = |text: &str, x: f64, turned: f64| (text.to_string(), x, turned);
    // Beside the shape: a text of its own.
    let beside = "><a:off x=\"3937000\" y=\"127000\"/><a:ext cx=\"1016000\" cy=\"1270000\"/>";
    assert_eq!(words(beside), [plain("", 100.0, 0.0), plain("Plan", 310.0, 0.0)]);
    // Turned on it.
    let turned = " rot=\"5400000\"><a:off x=\"1270000\" y=\"127000\"/><a:ext cx=\"2540000\" cy=\"1270000\"/>";
    assert_eq!(words(turned), [plain("", 100.0, 0.0), plain("Plan", 100.0, 90.0)]);
    // On the shape, but for its margins: they stay in it.
    let inside = "><a:off x=\"1295400\" y=\"152400\"/><a:ext cx=\"2489200\" cy=\"1219200\"/>";
    assert_eq!(words(inside), [plain("Plan", 100.0, 0.0)]);
}
