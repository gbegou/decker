//! Tests of the shapes drawn by hand in a Word file.

use decker_doc::BlockKind;
use decker_slides::{Element, ElementKind, Presentation};

use super::tests::{docx, p, r};
use super::{read, Imported};
use crate::from_pptx::smartart::EDGE;

/// The names of the namespaces of shapes.
const SPACES: &str = "xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\" \
                      xmlns:wpg=\"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup\" \
                      xmlns:wpc=\"http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas\" \
                      xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

/// A place and a size in points, as a transformation.
fn xfrm([x, y, width, height]: [i32; 4]) -> String {
    let emu = |points: i32| points * 12_700;
    format!(
        "<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
        emu(x),
        emu(y),
        emu(width),
        emu(height)
    )
}

/// A shape of a form, with words in Word's paragraphs (none when empty).
fn shape(form: &str, place: [i32; 4], words: &str) -> String {
    let words = if words.is_empty() {
        String::new()
    } else {
        format!("<wps:txbx><w:txbxContent>{words}</w:txbxContent></wps:txbx>")
    };
    format!(
        "<wps:wsp><wps:cNvSpPr/><wps:spPr>{}<a:prstGeom prst=\"{form}\"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr \
         val=\"123456\"/></a:solidFill></wps:spPr>{words}<wps:bodyPr/></wps:wsp>",
        xfrm(place)
    )
}

/// A picture of a group.
fn picture(place: [i32; 4]) -> String {
    format!(
        "<pic:pic><pic:nvPicPr><pic:cNvPr id=\"3\" name=\"Tank\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip \
         r:embed=\"rId9\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr>{}<a:prstGeom \
         prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>",
        xfrm(place)
    )
}

/// A drawing in a run: of a kind of content, in the line, or floating at a corner.
fn drawing(kind: &str, inner: &str, at: Option<(i32, i32)>, [width, height]: [i32; 2]) -> String {
    let extent = format!("<wp:extent cx=\"{}\" cy=\"{}\"/>", width * 12_700, height * 12_700);
    let graphic = format!(
        "<wp:docPr id=\"1\" name=\"Drawing 1\"/><a:graphic><a:graphicData \
         uri=\"http://schemas.microsoft.com/office/word/2010/{kind}\">{inner}</a:graphicData></a:graphic>"
    );
    let drawing = match at {
        None => format!("<wp:inline>{extent}{graphic}</wp:inline>"),
        Some((x, y)) => {
            let place = |name: &str, edge: &str, offset: i32| {
                let offset = offset * 12_700;
                format!("<wp:{name} relativeFrom=\"{edge}\"><wp:posOffset>{offset}</wp:posOffset></wp:{name}>")
            };
            let places = place("positionH", "column", x) + &place("positionV", "paragraph", y);
            format!("<wp:anchor>{places}{extent}{graphic}</wp:anchor>")
        }
    };
    format!("<w:r><w:drawing {SPACES}>{drawing}</w:drawing></w:r>")
}

/// Reads a body whose picture is `rId9`.
fn import(body: &str) -> Imported {
    let links = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship \
                 Id=\"rId9\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" \
                 Target=\"media/image1.png\"/></Relationships>";
    read(&docx(body, &[("word/_rels/document.xml.rels", links)])).expect("read")
}

/// The elements of the only drawing read, and its size, without the edge left around the shapes for their lines.
fn elements(imported: &Imported) -> (Vec<Element>, [f64; 2]) {
    let files: Vec<_> = imported.files.iter().filter(|file| file.name.ends_with("/presentation.toml")).collect();
    let [file] = files.as_slice() else { panic!("one drawing: {}", files.len()) };
    let text = String::from_utf8(file.content.clone()).expect("text");
    let drawing: Presentation = decker_slides::format::read(&text, &Default::default()).expect("a presentation");
    let size = drawing.settings.size;
    let mut elements = drawing.slides()[0].elements.clone();
    for element in &mut elements {
        element.attrs.rect.x -= EDGE;
        element.attrs.rect.y -= EDGE;
    }
    (elements, [size.width - 2.0 * EDGE, size.height - 2.0 * EDGE])
}

/// The words of the shapes, in order, and where each is.
fn words(elements: &[Element]) -> Vec<(String, [f64; 4])> {
    let one = |element: &Element| {
        let rect = element.attrs.rect;
        let text = match &element.kind {
            ElementKind::Shape(shape) => shape.body.to_plain(),
            ElementKind::Text(own) => own.body.to_plain(),
            other => other.word().to_string(),
        };
        (text, [rect.x, rect.y, rect.width, rect.height].map(f64::round))
    };
    elements.iter().map(one).collect()
}

/// Plain words at a place.
fn at(text: &str, place: [f64; 4]) -> (String, [f64; 4]) {
    (text.to_string(), place)
}

/// The codes of what was said.
fn codes(imported: &Imported) -> Vec<&str> {
    imported.diagnostics.iter().map(|said| said.code).collect()
}

#[test]
fn a_shape_in_the_line_is_a_drawing_with_its_words() {
    let red = "<w:r><w:rPr><w:b/><w:sz w:val=\"28\"/><w:color w:val=\"FF0000\"/></w:rPr><w:t>Pump</w:t></w:r>";
    let shape = shape("ellipse", [0, 0, 120, 60], &p("", red));
    let body = p("", &drawing("wordprocessingShape", &shape, None, [120, 60])) + &p("Caption", &r("Figure 1: A pump."));
    let imported = import(&body);
    let BlockKind::Figure(figure) = &imported.document.blocks()[0].kind else { panic!("a figure") };
    assert_eq!((figure.caption.to_plain().as_str(), imported.document.blocks().len()), ("A pump.", 1));
    let (elements, size) = elements(&imported);
    assert_eq!((words(&elements), size), (vec![at("Pump", [0.0, 0.0, 120.0, 60.0])], [120.0, 60.0]));
    let ElementKind::Shape(shape) = &elements[0].kind else { panic!("a shape") };
    let decker_text::InlineKind::Run(run) = &shape.body.paragraphs[0].text.inlines()[0].kind else { panic!("words") };
    assert!(run.style.bold && run.style.color.is_some(), "{:?}", run.style);
    assert_eq!(codes(&imported), ["docx.shapes"]);
}

#[test]
fn a_group_and_a_sheet_keep_their_places() {
    let inside = shape("rect", [100, 100, 50, 50], &p("", &r("In"))) + &picture([150, 100, 50, 50]);
    // The group shows 100 by 50 points of its own, from (100, 100), in twice the size.
    let group = format!(
        "<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"2540000\" cy=\"1270000\"/>\
         <a:chOff x=\"1270000\" y=\"1270000\"/><a:chExt cx=\"1270000\" cy=\"635000\"/></a:xfrm></wpg:grpSpPr>{inside}</wpg:wgp>"
    );
    let imported = import(&p("", &drawing("wordprocessingGroup", &group, None, [200, 100])));
    let (own, size) = elements(&imported);
    let [whole] = own.as_slice() else { panic!("a group: {own:?}") };
    let ElementKind::Group(group) = &whole.kind else { panic!("a group: {whole:?}") };
    assert_eq!((words(&own)[0].1, size), ([0.0, 0.0, 200.0, 100.0], [200.0, 100.0]));
    // In fractions of it.
    let places: Vec<f64> = group.elements.iter().map(|element| (element.attrs.rect.x * 10.0).round()).collect();
    assert_eq!((words(&group.elements)[0].0.as_str(), places), ("In", vec![0.0, 5.0]));
    assert!(matches!(group.elements[1].kind, ElementKind::Picture(_)));

    let sheet = format!(
        "<wpc:wpc><wpc:bg/><wpc:whole/>{}{}</wpc:wpc>",
        shape("rect", [10, 20, 50, 30], &p("", &r("One"))),
        shape("rightArrow", [70, 20, 50, 30], "")
    );
    let imported = import(&p("", &drawing("wordprocessingCanvas", &sheet, None, [300, 200])));
    let (own, size) = elements(&imported);
    let expected = [at("One", [0.0, 0.0, 50.0, 30.0]), at("", [60.0, 0.0, 50.0, 30.0])];
    assert_eq!((words(&own), size), (expected.to_vec(), [110.0, 30.0]), "its empty margins are left out");
}

#[test]
fn shapes_that_float_beside_a_paragraph_are_one_drawing() {
    let one = |form: &str, x: i32, name: &str| {
        let words = p("", &r(name));
        drawing("wordprocessingShape", &shape(form, [0, 0, 40, 40], &words), Some((x, 30)), [40, 40])
    };
    let body = p("", &(r("Around.") + &one("ellipse", 20, "A") + &one("diamond", 100, "B")));
    let imported = import(&body);
    let (own, size) = elements(&imported);
    assert_eq!(words(&own), [at("A", [0.0, 0.0, 40.0, 40.0]), at("B", [80.0, 0.0, 40.0, 40.0])]);
    assert_eq!(size, [120.0, 40.0]);
    let plain: Vec<String> = imported
        .document
        .blocks()
        .iter()
        .filter_map(|block| match &block.kind {
            BlockKind::Paragraph(paragraph) => Some(paragraph.text.to_plain()),
            _ => None,
        })
        .collect();
    assert_eq!(plain, ["Around."], "the words of the shapes are not said again");
}

#[test]
fn a_box_with_a_caption_and_text_boxes_are_no_drawing() {
    let boxed = shape("rect", [0, 0, 80, 40], &p("", &r("Beside"))).replace("cNvSpPr/>", "cNvSpPr txBox=\"1\"/>");
    let imported = import(&p("", &(r("Around.") + &drawing("wordprocessingShape", &boxed, Some((0, 0)), [80, 40]))));
    assert!(imported.files.iter().all(|file| !file.name.ends_with("/presentation.toml")));
    assert_eq!(imported.document.blocks().len(), 2);

    let caption = shape("rect", [0, 60, 80, 20], &p("Caption", &r("Figure 1: Two.")))
        .replace("cNvSpPr/>", "cNvSpPr txBox=\"1\"/>");
    let sheet = format!("<wpc:wpc>{}{caption}</wpc:wpc>", shape("ellipse", [0, 0, 80, 50], ""));
    let imported = import(&p("", &drawing("wordprocessingCanvas", &sheet, None, [80, 80])));
    let (own, _) = elements(&imported);
    assert_eq!(words(&own), [at("", [0.0, 0.0, 80.0, 50.0])]);
    let figure = imported.document.blocks().iter().find_map(|block| match &block.kind {
        BlockKind::Figure(figure) => Some(figure.caption.to_plain()),
        _ => None,
    });
    assert_eq!(figure.as_deref(), Some("Two."), "{:?}", imported.document.blocks());
}
