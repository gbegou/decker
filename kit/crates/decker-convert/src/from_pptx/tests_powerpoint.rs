//! Files as PowerPoint and LibreOffice write them, read.
//!
//! [`powerpoint`] builds by hand a small file in the shape PowerPoint gives its own: an
//! Office theme, placeholders that inherit their place and style from the layout and the
//! master, shapes whose colors come from the theme's styles, a chart, a fly-in and a
//! spin, notes with PowerPoint's placeholders, and sections.

use std::process::Command;

use decker_doc::Align;
use decker_slides::{ElementKind, ShapeKind};

use super::read;
use crate::pptx::tests::{color, PICTURE};

/// The start of every part: the XML declaration and PowerPoint's namespaces.
const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
     xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";

/// The relationships of a part, from (id, type, target).
fn rels(list: &[(&str, &str, &str)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (id, kind, target) in list {
        out.push_str(&format!(
            "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" \
             Target=\"{target}\"/>"
        ));
    }
    out.push_str("</Relationships>");
    out
}

/// A placeholder shape: its name, its `p:ph`, its frame (empty to inherit) and its text.
fn placeholder(id: u32, name: &str, ph: &str, frame: &str, text: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
         <p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{frame}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{text}</p:txBody></p:sp>"
    )
}

/// A frame in English Metric Units.
pub(super) fn xfrm(x: u64, y: u64, cx: u64, cy: u64) -> String {
    format!("<a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>")
}

/// A paragraph of one run, as PowerPoint writes it.
fn paragraph(properties: &str, words: &str) -> String {
    format!("<a:p>{properties}<a:r><a:rPr lang=\"en-GB\" dirty=\"0\"/><a:t>{words}</a:t></a:r></a:p>")
}

/// The theme part of Office.
fn theme() -> String {
    let accents = ["4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47"]
        .iter()
        .enumerate()
        .map(|(rank, value)| format!("<a:accent{n}><a:srgbClr val=\"{value}\"/></a:accent{n}>", n = rank + 1))
        .collect::<String>();
    format!(
        "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Office Theme\">\
         <a:themeElements><a:clrScheme name=\"Office\"><a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>\
         <a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1><a:dk2><a:srgbClr val=\"44546A\"/></a:dk2>\
         <a:lt2><a:srgbClr val=\"E7E6E6\"/></a:lt2>{accents}<a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink>\
         <a:folHlink><a:srgbClr val=\"954F72\"/></a:folHlink></a:clrScheme><a:fontScheme name=\"Office\"><a:majorFont>\
         <a:latin typeface=\"Calibri Light\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/></a:minorFont>\
         </a:fontScheme></a:themeElements></a:theme>"
    )
}

/// The slide master: Office's placeholders and text styles.
fn master() -> String {
    let title =
        placeholder(2, "Title Placeholder 1", "<p:ph type=\"title\"/>", &xfrm(838200, 365125, 10515600, 1325563), "");
    let body = placeholder(
        3,
        "Text Placeholder 2",
        "<p:ph type=\"body\" idx=\"1\"/>",
        &xfrm(838200, 1825625, 10515600, 4351338),
        "",
    );
    let number = placeholder(
        4,
        "Slide Number Placeholder 3",
        "<p:ph type=\"sldNum\" sz=\"quarter\" idx=\"4\"/>",
        &xfrm(8610600, 6356350, 2743200, 365125),
        "",
    );
    format!(
        "<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>\
         <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{title}{body}{number}\
         </p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" \
         accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>\
         <p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/><p:sldLayoutId id=\"2147483650\" r:id=\"rId2\"/>\
         </p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:buNone/><a:defRPr sz=\"4400\"><a:solidFill>\
         <a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle>\
         <p:bodyStyle><a:lvl1pPr marL=\"228600\" indent=\"-228600\"><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>\
         <a:defRPr sz=\"2800\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr>\
         </a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz=\"1800\"><a:solidFill><a:schemeClr val=\"tx1\"/>\
         </a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"
    )
}

/// A layout: a centered title slide, or a title and content that place nothing.
fn layout(title_slide: bool) -> String {
    let (name, kind, shapes) = if title_slide {
        let centred = "<a:lstStyle><a:lvl1pPr algn=\"ctr\"><a:defRPr sz=\"6000\"/></a:lvl1pPr></a:lstStyle>";
        let title =
            placeholder(2, "Title 1", "<p:ph type=\"ctrTitle\"/>", &xfrm(1524000, 1122363, 9144000, 2387600), "")
                .replace("<a:lstStyle/>", centred);
        let subtitle = placeholder(
            3,
            "Subtitle 2",
            "<p:ph type=\"subTitle\" idx=\"1\"/>",
            &xfrm(1524000, 3602038, 9144000, 1655762),
            "",
        )
        .replace(
            "<a:lstStyle/>",
            "<a:lstStyle><a:lvl1pPr marL=\"0\" indent=\"0\" algn=\"ctr\"><a:buNone/></a:lvl1pPr></a:lstStyle>",
        );
        ("Title Slide", "title", format!("{title}{subtitle}"))
    } else {
        let title = placeholder(2, "Title 1", "<p:ph type=\"title\"/>", "", "");
        let content = placeholder(3, "Content Placeholder 2", "<p:ph idx=\"1\"/>", "", "");
        ("Title and Content", "obj", format!("{title}{content}"))
    };
    format!(
        "<p:sldLayout {NS} type=\"{kind}\" preserve=\"1\"><p:cSld name=\"{name}\"><p:spTree><p:nvGrpSpPr>\
         <p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>\
         <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
    )
}

/// The first slide: a centered title and a subtitle that inherit everything, and a wipe.
fn first_slide() -> String {
    let title = placeholder(2, "Title 1", "<p:ph type=\"ctrTitle\"/>", "", &paragraph("", "Tides"));
    let subtitle =
        placeholder(3, "Subtitle 2", "<p:ph type=\"subTitle\" idx=\"1\"/>", "", &paragraph("", "An overview"));
    format!(
        "<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr/>{title}{subtitle}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>\
         <p:transition spd=\"slow\"><p:wipe/></p:transition></p:sld>"
    )
}

/// The shapes of the second slide but its placeholders: a picture, a chart, a rectangle
/// colored by its style, an arrow, a group of two ellipses in a space of its own.
fn second_slide_shapes() -> String {
    let picture = format!(
        "<p:pic><p:nvPicPr><p:cNvPr id=\"4\" name=\"Picture 3\" descr=\"A dot\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>\
         <p:blipFill><a:blip r:embed=\"rId3\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
        xfrm(127000, 127000, 254000, 254000)
    );
    let chart = "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"5\" name=\"Chart 4\"/><p:cNvGraphicFramePr/><p:nvPr/>\
         </p:nvGraphicFramePr><p:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"1\" cy=\"1\"/></p:xfrm><a:graphic><a:graphicData \
         uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"/></a:graphic></p:graphicFrame>";
    let style = "<p:style><a:lnRef idx=\"2\"><a:schemeClr val=\"accent1\"><a:shade val=\"50000\"/></a:schemeClr></a:lnRef>\
         <a:fillRef idx=\"1\"><a:schemeClr val=\"accent1\"/></a:fillRef><a:effectRef idx=\"0\"><a:schemeClr val=\"accent1\"/>\
         </a:effectRef><a:fontRef idx=\"minor\"><a:schemeClr val=\"lt1\"/></a:fontRef></p:style>";
    let rectangle = format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"6\" name=\"Rectangle 5\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>{style}<p:txBody><a:bodyPr rtlCol=\"0\" anchor=\"ctr\"/>\
         <a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:endParaRPr lang=\"en-GB\" dirty=\"0\"/></a:p></p:txBody></p:sp>",
        xfrm(2540000, 2540000, 1270000, 635000)
    );
    let arrow = format!(
        "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"7\" name=\"Straight Arrow Connector 6\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>\
         <p:spPr>{}<a:prstGeom prst=\"straightConnector1\"><a:avLst/></a:prstGeom><a:ln w=\"28575\"><a:solidFill>\
         <a:srgbClr val=\"FF0000\"/></a:solidFill><a:tailEnd type=\"triangle\"/></a:ln></p:spPr></p:cxnSp>",
        xfrm(0, 0, 1270000, 1270000).replace("<a:xfrm>", "<a:xfrm flipH=\"1\">")
    );
    let ellipse = |id: u32, x: u64| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Oval {id}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}\
             <a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val=\"00FF00\"/></a:solidFill>\
             <a:ln><a:noFill/></a:ln></p:spPr></p:sp>",
            xfrm(x, 0, 100, 100)
        )
    };
    let group = format!(
        "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"8\" name=\"Waves\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>\
         <a:xfrm><a:off x=\"1270000\" y=\"1270000\"/><a:ext cx=\"2540000\" cy=\"1270000\"/><a:chOff x=\"1000\" y=\"0\"/>\
         <a:chExt cx=\"200\" cy=\"100\"/></a:xfrm></p:grpSpPr>{}{}</p:grpSp>",
        ellipse(9, 1000),
        ellipse(10, 1100)
    );
    format!("{picture}{chart}{rectangle}{arrow}{group}")
}

/// The animations of the second slide: the body flies in at the first click, the
/// rectangle spins with it.
const SECOND_TIMING: &str = "<p:timing><p:tnLst><p:par><p:cTn id=\"1\" dur=\"indefinite\" restart=\"never\" \
     nodeType=\"tmRoot\"><p:childTnLst><p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"2\" dur=\"indefinite\" \
     nodeType=\"mainSeq\"><p:childTnLst><p:par><p:cTn id=\"3\" fill=\"hold\"><p:stCondLst><p:cond delay=\"indefinite\"/>\
     </p:stCondLst><p:childTnLst><p:par><p:cTn id=\"4\" fill=\"hold\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst>\
     <p:childTnLst><p:par><p:cTn id=\"5\" presetID=\"2\" presetClass=\"entr\" presetSubtype=\"4\" fill=\"hold\" \
     grpId=\"0\" nodeType=\"clickEffect\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr>\
     <p:cTn id=\"6\" dur=\"1\" fill=\"hold\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst></p:cTn><p:tgtEl>\
     <p:spTgt spid=\"3\"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>\
     <p:to><p:strVal val=\"visible\"/></p:to></p:set><p:anim calcmode=\"lin\" valueType=\"num\"><p:cBhvr \
     additive=\"base\"><p:cTn id=\"7\" dur=\"500\" fill=\"hold\"/><p:tgtEl><p:spTgt spid=\"3\"/></p:tgtEl>\
     <p:attrNameLst><p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:anim></p:childTnLst></p:cTn></p:par>\
     <p:par><p:cTn id=\"8\" presetID=\"8\" presetClass=\"emph\" presetSubtype=\"0\" fill=\"hold\" grpId=\"0\" \
     nodeType=\"withEffect\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst><p:animRot by=\"21600000\">\
     <p:cBhvr><p:cTn id=\"9\" dur=\"2000\" fill=\"hold\"/><p:tgtEl><p:spTgt spid=\"6\"/></p:tgtEl><p:attrNameLst>\
     <p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot></p:childTnLst></p:cTn></p:par></p:childTnLst>\
     </p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst/><p:nextCondLst/></p:seq>\
     </p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>";

/// The second slide: a title, a body of two levels, and [`second_slide_shapes`].
fn second_slide() -> String {
    let title = placeholder(2, "Title 1", "<p:ph type=\"title\"/>", "", &paragraph("", "Results"));
    let points = format!("{}{}", paragraph("", "High water"), paragraph("<a:pPr lvl=\"1\"/>", "twice a day"));
    let body = placeholder(3, "Content Placeholder 2", "<p:ph idx=\"1\"/>", "", &points);
    format!(
        "<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr/>{title}{body}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{SECOND_TIMING}</p:sld>",
        second_slide_shapes()
    )
}

/// The notes of the second slide, with PowerPoint's placeholders.
fn notes() -> String {
    let image = placeholder(2, "Slide Image Placeholder 1", "<p:ph type=\"sldImg\"/>", "", "")
        .replace("<p:txBody><a:bodyPr/><a:lstStyle/></p:txBody>", "");
    let body =
        placeholder(3, "Notes Placeholder 2", "<p:ph type=\"body\" idx=\"1\"/>", "", &paragraph("", "Say hello."));
    let number =
        placeholder(4, "Slide Number Placeholder 3", "<p:ph type=\"sldNum\" idx=\"5\"/>", "", &paragraph("", "2"));
    format!(
        "<p:notes {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr/>{image}{body}{number}</p:spTree></p:cSld></p:notes>"
    )
}

/// The presentation part: two slides of 16:9, in two sections.
fn presentation_part() -> String {
    format!(
        "<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>\
         <p:sldIdLst><p:sldId id=\"256\" r:id=\"rId2\"/><p:sldId id=\"257\" r:id=\"rId3\"/></p:sldIdLst>\
         <p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/><p:extLst>\
         <p:ext uri=\"{{521415D9-36F7-43E2-AB2F-B90AF26B5E84}}\"><p14:sectionLst \
         xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\"><p14:section name=\"Default Section\" \
         id=\"{{A}}\"><p14:sldIdLst><p14:sldId id=\"256\"/></p14:sldIdLst></p14:section><p14:section name=\"Results\" \
         id=\"{{B}}\"><p14:sldIdLst><p14:sldId id=\"257\"/></p14:sldIdLst></p14:section></p14:sectionLst></p:ext>\
         </p:extLst></p:presentation>"
    )
}

/// The small file of PowerPoint's shape.
fn powerpoint() -> Vec<u8> {
    crate::docx::package::zip(&powerpoint_parts()).expect("zipped")
}

/// The parts of that file, by their names.
fn powerpoint_parts() -> Vec<(String, Vec<u8>)> {
    let core = "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>Tides</dc:title><dc:creator>Ana Le Gall; Tom Roy</dc:creator>\
         <cp:keywords>tides, moon</cp:keywords></cp:coreProperties>";
    vec![
        ("ppt/presentation.xml", presentation_part()),
        (
            "ppt/_rels/presentation.xml.rels",
            rels(&[
                ("rId1", "slideMaster", "slideMasters/slideMaster1.xml"),
                ("rId2", "slide", "slides/slide1.xml"),
                ("rId3", "slide", "slides/slide2.xml"),
            ]),
        ),
        ("ppt/slideMasters/slideMaster1.xml", master()),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            rels(&[
                ("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                ("rId2", "slideLayout", "../slideLayouts/slideLayout2.xml"),
                ("rId3", "theme", "../theme/theme1.xml"),
            ]),
        ),
        ("ppt/slideLayouts/slideLayout1.xml", layout(true)),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]),
        ),
        ("ppt/slideLayouts/slideLayout2.xml", layout(false)),
        (
            "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
            rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]),
        ),
        ("ppt/theme/theme1.xml", theme()),
        ("ppt/slides/slide1.xml", first_slide()),
        ("ppt/slides/_rels/slide1.xml.rels", rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")])),
        ("ppt/slides/slide2.xml", second_slide()),
        (
            "ppt/slides/_rels/slide2.xml.rels",
            rels(&[
                ("rId1", "slideLayout", "../slideLayouts/slideLayout2.xml"),
                ("rId2", "notesSlide", "../notesSlides/notesSlide2.xml"),
                ("rId3", "image", "../media/image1.png"),
            ]),
        ),
        ("ppt/notesSlides/notesSlide2.xml", notes()),
        ("docProps/core.xml", core.to_string()),
    ]
    .into_iter()
    .map(|(name, text)| (name.to_string(), text.into_bytes()))
    .chain([(String::from("ppt/media/image1.png"), PICTURE.to_vec())])
    .collect()
}

/// That file with a picture and a band on its master, and other words in the parts named.
fn over_a_picture(changes: &[(&str, &str, &str)]) -> decker_slides::Presentation {
    let mut parts = powerpoint_parts();
    let band =
        "<p:sp><p:nvSpPr><p:cNvPr id=\"9\" name=\"Band\"/><p:cNvSpPr/><p:nvPr userDrawn=\"1\"/></p:nvSpPr><p:spPr>\
                <a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"900000\" cy=\"90000\"/></a:xfrm><a:prstGeom prst=\"rect\"/>\
                <a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></p:spPr></p:sp></p:spTree>";
    let picture =
        "<p:bgPr><a:blipFill><a:blip r:embed=\"rId9\"/><a:stretch><a:fillRect/></a:stretch></a:blipFill></p:bgPr>";
    let master = [
        ("ppt/slideMasters/slideMaster1.xml", "<p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>", picture),
        ("ppt/slideMasters/slideMaster1.xml", "</p:spTree>", band),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            "</Relationships>",
            "<Relationship Id=\"rId9\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" \
             Target=\"../media/image1.png\"/></Relationships>",
        ),
    ];
    for (name, from, to) in master.iter().chain(changes) {
        let part = parts.iter_mut().find(|(own, _)| own == name).expect("the part");
        let text = String::from_utf8_lossy(&part.1).into_owned();
        assert!(text.contains(from), "{name} has {from}");
        part.1 = text.replacen(from, to, 1).into_bytes();
    }
    read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read").presentation
}

/// What the shapes `shapes` are read as, alone on the second slide.
pub(super) fn with_shapes(shapes: &str) -> super::Imported {
    with_shapes_on(shapes, ["", ""])
}

/// The same, on a master where the first of two texts was replaced with the other.
pub(super) fn with_shapes_on(shapes: &str, [from, to]: [&str; 2]) -> super::Imported {
    let mut parts = powerpoint_parts();
    let master = parts.iter_mut().find(|(name, _)| name == "ppt/slideMasters/slideMaster1.xml").expect("the master");
    master.1 = String::from_utf8_lossy(&master.1).replace(from, to).into_bytes();
    let slide = parts.iter_mut().find(|(name, _)| name == "ppt/slides/slide2.xml").expect("the slide");
    let whole = format!(
        "<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr/>{shapes}</p:spTree></p:cSld></p:sld>"
    );
    slide.1 = whole.into_bytes();
    read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read")
}

/// The kinds of what the layout and the theme draw on a slide: a picture, a shape.
fn drawn(presentation: &decker_slides::Presentation, rank: usize) -> Vec<&'static str> {
    let layout = presentation.layout_of(&presentation.slides()[rank]).expect("a layout");
    let kind = |element: &decker_slides::Element| match element.kind {
        ElementKind::Picture(_) => "picture",
        _ => "band",
    };
    layout.elements.iter().map(kind).collect()
}

/// A background of one color, before the shapes of a slide or a layout.
const OWN: &str = "<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"00FF00\"/></a:solidFill></p:bgPr></p:bg><p:spTree>";

#[test]
fn a_slide_with_its_own_background_has_not_the_picture_of_its_master() {
    let slide = "ppt/slides/slide1.xml";
    assert_eq!(drawn(&over_a_picture(&[]), 0), ["picture", "band"]);
    let presentation = over_a_picture(&[(slide, "<p:spTree>", OWN)]);
    assert_eq!((drawn(&presentation, 0), drawn(&presentation, 1)), (vec!["band"], vec!["picture", "band"]));
    assert_eq!(presentation.slides()[0].attrs.background, Some(color(0, 255, 0).into()));
    // The place of its texts is still that of its layout.
    let layout = presentation.layout_of(&presentation.slides()[0]).expect("a layout");
    assert_eq!((layout.name.as_str(), layout.placeholders.len()), ("Title Slide 2", 2));
    // "Hide background graphics": the background stays.
    let hides = over_a_picture(&[(slide, "<p:sld ", "<p:sld showMasterSp=\"0\" ")]);
    assert_eq!(drawn(&hides, 0), ["picture"]);
}

#[test]
fn a_layout_takes_the_background_of_its_master_or_gives_its_own() {
    let layout = "ppt/slideLayouts/slideLayout1.xml";
    let own = over_a_picture(&[(layout, "<p:spTree>", OWN)]);
    assert_eq!(drawn(&own, 0), ["band"]);
    let hides = over_a_picture(&[(layout, "<p:sldLayout ", "<p:sldLayout showMasterSp=\"0\" ")]);
    assert_eq!(drawn(&hides, 0), ["picture"]);
}

#[test]
fn powerpoint_s_master_and_layouts_are_a_theme_and_its_layouts() {
    let imported = read(&powerpoint()).expect("read");
    let presentation = &imported.presentation;
    let theme = &presentation.themes()[0];
    assert_eq!(theme.name, "Office Theme");
    // Office's colors and fonts are no choice; the size and color of text are.
    assert_eq!((theme.style.font.as_deref(), theme.style.size), (None, Some(18.0)));
    assert_eq!(theme.style.color, Some(color(0, 0, 0)));
    assert!(theme.style.palette.is_empty());
    let names: Vec<&str> = theme.placeholders.iter().map(|placeholder| placeholder.name.as_str()).collect();
    assert_eq!(names, ["title", "body", "number"]);
    assert_eq!(theme.placeholders[0].style.size, Some(44.0));
    assert_eq!(theme.placeholders[1].style.bullets, Some(true));
    let layouts: Vec<&str> = presentation.layouts().iter().map(|layout| layout.name.as_str()).collect();
    assert_eq!(layouts, ["Title Slide", "Title and Content"]);
    let title = presentation.layout("Title Slide").and_then(|layout| layout.placeholder("title")).expect("a title");
    assert_eq!((title.style.align, title.style.size), (Some(Align::Center), Some(60.0)));
    // The subtitle is in the color and size of the texts of the master, but for what the layout says.
    let subtitle = presentation.layout("Title Slide").and_then(|layout| layout.placeholder("subtitle"));
    assert_eq!(subtitle.map(|own| (own.style.size, own.style.bullets)), Some((Some(28.0), Some(false))));
    assert_eq!(presentation.layouts()[1].placeholders[1].name, "body1");
    assert_eq!(presentation.settings.size, decker_slides::Size { width: 960.0, height: 540.0 });
    assert_eq!(presentation.meta.title.to_plain(), "Tides");
    assert_eq!(presentation.meta.authors.len(), 2);
    assert_eq!(presentation.meta.keywords, ["tides", "moon"]);
}

#[test]
fn powerpoint_s_placeholders_take_their_place_and_style_from_the_layout() {
    let imported = read(&powerpoint()).expect("read");
    let slides = imported.presentation.slides();
    assert_eq!(slides[0].attrs.layout.as_deref(), Some("Title Slide"));
    assert_eq!(slides[0].attrs.section, None, "the default section is none");
    assert_eq!(slides[0].attrs.transition.effect, decker_slides::Effect::Fade);
    let ElementKind::Text(title) = &slides[0].elements[0].kind else { panic!("a text box") };
    assert_eq!(title.placeholder.as_deref(), Some("title"));
    assert_eq!(title.body.paragraphs[0].align, Some(Align::Center));
    let rect = slides[0].elements[0].attrs.rect;
    assert_eq!((rect.x, rect.width), (120.0, 720.0), "the place comes from the layout");
    assert_eq!(slides[1].attrs.section.as_deref(), Some("Results"));
    let ElementKind::Text(body) = &slides[1].elements[1].kind else { panic!("a text box") };
    let bullets: Vec<Option<u8>> = body.body.paragraphs.iter().map(|paragraph| paragraph.bullet).collect();
    assert_eq!(bullets, [Some(0), Some(1)], "bullets come from the master's body");
    assert_eq!(slides[1].elements[1].attrs.rect.width, 828.0, "the place comes from the master");
    assert_eq!(slides[1].notes.to_plain(), "Say hello.");
}

#[test]
fn powerpoint_s_shapes_pictures_and_groups_are_elements() {
    let imported = read(&powerpoint()).expect("read");
    let elements = &imported.presentation.slides()[1].elements;
    let kinds: Vec<&str> = elements.iter().map(|element| element.kind.word()).collect();
    assert_eq!(kinds.len(), 6, "the chart is left out: {kinds:?}");
    let ElementKind::Picture(picture) = &elements[2].kind else { panic!("a picture") };
    assert_eq!((picture.picture.source.as_str(), picture.picture.alt.as_str()), ("media/image1.png", "A dot"));
    assert_eq!(elements[2].attrs.name, "", "PowerPoint's own name is not kept");
    let ElementKind::Shape(rectangle) = &elements[3].kind else { panic!("a shape") };
    assert_eq!(rectangle.fill, Some(color(0x44, 0x72, 0xC4).into()), "the fill of the theme's style");
    assert!(rectangle.stroke.is_some() && rectangle.body.paragraphs.is_empty());
    let ElementKind::Shape(arrow) = &elements[4].kind else { panic!("a shape") };
    assert_eq!((arrow.kind, arrow.flip, arrow.reverse), (ShapeKind::Arrow, true, true));
    assert_eq!(arrow.stroke.map(|stroke| stroke.width), Some(2.25));
    let ElementKind::Group(group) = &elements[5].kind else { panic!("a group") };
    assert_eq!(elements[5].attrs.name, "Waves");
    let rects: Vec<decker_slides::Rect> = group.elements.iter().map(|element| element.attrs.rect).collect();
    assert_eq!(rects, [decker_slides::Rect::new(0.0, 0.0, 0.5, 1.0), decker_slides::Rect::new(0.5, 0.0, 0.5, 1.0)]);
    assert_eq!(imported.files.len(), 1);
}

#[test]
fn powerpoint_s_animations_are_builds_and_what_is_not_read_is_said() {
    let imported = read(&powerpoint()).expect("read");
    let elements = &imported.presentation.slides()[1].elements;
    let body: Vec<(u32, Option<f64>)> =
        elements[1].attrs.steps.iter().map(|step| (step.at, step.changes.opacity)).collect();
    assert_eq!(body, [(0, Some(0.0)), (1, Some(1.0))], "hidden, then flown in");
    assert_eq!(elements[1].attrs.steps[1].duration, 0.5);
    let spin = &elements[3].attrs.steps;
    assert_eq!((spin[0].at, spin[0].changes.rotation, spin[0].duration), (1, Some(360.0), 2.0));
    let codes: Vec<&str> = imported.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, ["pptx.transition", "pptx.graphic", "pptx.animation-kind"]);
    let chart = &imported.diagnostics[1].message;
    assert!(chart.starts_with("Slide 2: ") && chart.contains("chart"), "{chart}");
}

#[test]
fn a_file_libreoffice_wrote_is_read() {
    // The machines without LibreOffice check the rest only.
    let program = ["soffice", "libreoffice"]
        .into_iter()
        .find(|program| Command::new(program).arg("--version").output().is_ok_and(|output| output.status.success()));
    let Some(program) = program else { return };
    let (presentation, place) = crate::pptx::tests::sample();
    let first = place.path().join("first");
    std::fs::create_dir_all(&first).expect("a folder");
    let file = first.join("talk.pptx");
    crate::pptx::export(&presentation.every_slide(), place.path(), &file).expect("exported");
    // LibreOffice opens decker's file and writes it again as its own.
    let out = place.path().join("again");
    let profile = format!("-env:UserInstallation=file://{}", place.path().join("profile").display());
    let status = Command::new(program)
        .args([profile.as_str(), "--headless", "--convert-to", "pptx:Impress MS PowerPoint 2007 XML", "--outdir"])
        .arg(&out)
        .arg(&file)
        .output()
        .expect("LibreOffice ran");
    assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stderr));
    let bytes = std::fs::read(out.join("talk.pptx")).expect("LibreOffice wrote the file");
    let imported = read(&bytes).expect("read");
    let found = &imported.presentation;
    assert_eq!(found.slides().len(), 3);
    assert_eq!(found.settings.size, presentation.settings.size);
    // The text of a slide's title placeholder.
    let title = |presentation: &decker_slides::Presentation, rank: usize| {
        let elements = &presentation.slides()[rank].elements;
        let found = elements.iter().find_map(|element| match &element.kind {
            ElementKind::Text(text) if text.placeholder.as_deref() == Some("title") => Some(text.body.to_plain()),
            _ => None,
        });
        found.unwrap_or_default()
    };
    for rank in 0..3 {
        assert_eq!(title(found, rank), title(&presentation, rank), "slide {}", rank + 1);
    }
    // LibreOffice keeps of a formula in the notes the text beside it.
    let notes = presentation.slides()[0].notes.to_plain().replace('\u{fffc}', "h");
    assert_eq!(found.slides()[0].notes.to_plain(), notes);
    // One is the slide's own, the others are its formulas.
    let pictures = found.slides()[1].elements.iter().filter(|element| matches!(element.kind, ElementKind::Picture(_)));
    assert_eq!(pictures.count(), 3);
}

#[test]
fn an_object_of_another_program_is_the_picture_shown_of_it() {
    let object = "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"7\" name=\"Object 2\"/><p:cNvGraphicFramePr/><p:nvPr/>\
        </p:nvGraphicFramePr><p:xfrm><a:off x=\"127000\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/></p:xfrm><a:graphic>\
        <a:graphicData uri=\"http://schemas.openxmlformats.org/presentationml/2006/ole\"><p:oleObj name=\"Image\"><p:embed/>\
        <p:pic><p:nvPicPr><p:cNvPr id=\"0\" name=\"Object 2\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>\
        <a:blip r:embed=\"rId3\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"127000\" y=\"0\"/>\
        <a:ext cx=\"1270000\" cy=\"1270000\"/></a:xfrm><a:prstGeom prst=\"rect\"/></p:spPr></p:pic></p:oleObj></a:graphicData>\
        </a:graphic></p:graphicFrame>";
    let presentation = over_a_picture(&[("ppt/slides/slide2.xml", "</p:spTree>", &format!("{object}</p:spTree>"))]);
    let last = presentation.slides()[1].elements.last().expect("the object");
    assert!(matches!(&last.kind, ElementKind::Picture(own) if own.picture.source == "media/image1.png"));
    assert_eq!(last.attrs.rect, decker_slides::Rect::new(10.0, 0.0, 100.0, 100.0));
}

#[test]
fn what_an_import_leaves_out_or_changes_is_said() {
    let mut parts = powerpoint_parts();
    parts.push(("ppt/vbaProject.bin".into(), vec![0]));
    let slide = parts.iter_mut().find(|(name, _)| name == "ppt/slides/slide1.xml").expect("the slide");
    slide.1 =
        String::from_utf8(slide.1.clone()).expect("text").replacen("<p:sld ", "<p:sld show=\"0\" ", 1).into_bytes();
    let imported = read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read");
    let said = |code: &str| imported.diagnostics.iter().find(|one| one.code == code).map(|one| one.message.clone());
    assert!(said("pptx.macros").is_some());
    assert!(said("pptx.hidden").is_some_and(|message| message.contains("One hidden slide is")));
}

#[test]
fn a_picture_in_two_colors_is_saved_in_them() {
    let picture = |change: &str| {
        let frame = xfrm(0, 0, 1_270_000, 1_270_000);
        with_shapes(&format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"5\" name=\"Picture 4\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>\
             <a:blip r:embed=\"rId3\">{change}</a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{frame}\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>"
        ))
    };
    let two = "<a:duotone><a:srgbClr val=\"200000\"/><a:srgbClr val=\"FFCC00\"/></a:duotone>";
    let imported = picture(two);
    let of = |imported: &super::Imported| match &imported.presentation.slides()[1].elements[0].kind {
        ElementKind::Picture(picture) => picture.picture.source.clone(),
        other => panic!("a picture: {other:?}"),
    };
    let name = of(&imported);
    assert!(name.ends_with("-recolored.png"), "{name}");
    let file = imported.files.iter().find(|file| file.name == name).expect("the file");
    let mut reader = png::Decoder::new(std::io::Cursor::new(&file.content)).read_info().expect("a picture");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
    reader.next_frame(&mut pixels).expect("its pixels");
    // The white of the file is the light one of the two colors.
    assert!(pixels[0] > 250 && pixels[1].abs_diff(0xCC) < 4 && pixels[2] < 5, "{:?}", &pixels[..4]);

    let other = picture("<a:biLevel thresh=\"50000\"/>");
    assert!(of(&other).ends_with("image1.png"));
    assert!(other.diagnostics.iter().any(|one| one.code == "pptx.recolor"));
}

#[test]
fn the_room_between_the_points_of_a_body_is_its_placeholder_s() {
    let mut parts = powerpoint_parts();
    let master = parts.iter_mut().find(|(name, _)| name == "ppt/slideMasters/slideMaster1.xml").expect("the master");
    let text = String::from_utf8(master.1.clone()).expect("text");
    let (before, body) = text.split_once("<p:bodyStyle>").expect("the style of the bodies");
    let end = body.find('>').expect("the first level") + 1;
    let room = "<a:spcBef><a:spcPct val=\"20000\"/></a:spcBef>";
    master.1 = format!("{before}<p:bodyStyle>{}{room}{}", &body[..end], &body[end..]).into_bytes();
    let imported = read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read");
    let theme = &imported.presentation.themes()[0];
    let body = theme.placeholders.iter().find(|one| one.name == "body").expect("a body");
    let size = body.style.size.expect("a size");
    let room = body.style.space_before.expect("room above");
    assert!((room - 0.24 * size).abs() < 0.06, "{room} for {size}");
    // The second level says none: it has none, and its paragraph says so.
    let ElementKind::Text(text) = &imported.presentation.slides()[1].elements[1].kind else { panic!("a text box") };
    let rooms: Vec<_> = text.body.paragraphs.iter().map(|paragraph| paragraph.space_before).collect();
    assert_eq!(rooms, [None, Some(0.0)]);
}

#[test]
fn a_talk_in_calibri_is_shown_in_carlito_and_exported_in_calibri() {
    let mut parts = powerpoint_parts();
    let theme = &mut parts.iter_mut().find(|(name, _)| name.contains("theme1")).expect("a theme").1;
    // As PowerPoint writes it: with the fonts of other scripts.
    let whole = "<a:latin typeface=\"Calibri\"/><a:font script=\"Jpan\" typeface=\"Yu Gothic\"/>";
    *theme = String::from_utf8_lossy(theme).replace("<a:latin typeface=\"Calibri\"/>", whole).into_bytes();
    let presentation = read(&crate::docx::package::zip(&parts).expect("zipped")).expect("read").presentation;
    assert_eq!(presentation.themes()[0].style.font.as_deref(), Some("Calibri"));

    let (engine, files) = (decker_typeset::Engine::new(), decker_typeset::Files::none());
    let missing = decker_typeset::missing_presentation_fonts(&engine, &files, &presentation);
    assert!(missing.iter().all(|font| font.fallback == "Carlito"), "{missing:?}");
    let options = decker_typeset::slides::Options::default();
    let done = decker_typeset::slides::typeset(&engine, &presentation, &files, &options).expect("typeset");
    let pdf = done.compiled.pdf("", None).expect("a PDF");
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.contains("+Carlito") && !pdf.contains("+FiraSans"));

    let written = crate::pptx::write(&presentation.every_slide(), std::path::Path::new(".")).expect("written");
    let again = read(&written.bytes).expect("read").presentation;
    assert_eq!(again.themes()[0].style.font.as_deref(), Some("Calibri"));
}
