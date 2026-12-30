//! Shapes of PowerPoint filled with a picture, their words in a part of them, and lines with heads: read, written, and
//! read again.

use decker_doc::Asked;
use decker_slides::{Arrowheads, Element, ElementKind, Mask, PathNode, Rect, Shape, ShapeKind, SlidesPdf};

use super::guides::tests::ROOT;
use super::read;
use super::tests_powerpoint::{with_shapes, xfrm};

/// The picture of the file, as the fill of a shape.
const PICTURE: &str = "<a:blipFill><a:blip r:embed=\"rId3\"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>";
/// A red line, with no heads.
const LINE: &str = "<a:ln w=\"25400\"><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:ln>";

/// A shape of 200 by 100 points at the corner of the slide: its frame's attributes, its geometry, its fill and line, and
/// its text body.
fn shape(turned: &str, geometry: &str, look: &str, body: &str) -> String {
    let frame = xfrm(0, 0, 2_540_000, 1_270_000).replacen("<a:xfrm", &format!("<a:xfrm {turned}"), 1);
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"Shape 4\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{frame}{geometry}\
         {look}</p:spPr>{body}</p:sp>"
    )
}

/// A ready-made geometry.
fn preset(name: &str) -> String {
    format!("<a:prstGeom prst=\"{name}\"><a:avLst/></a:prstGeom>")
}

/// A text body of one word, with the attributes of its properties.
fn word(properties: &str) -> String {
    format!("<p:txBody><a:bodyPr {properties}/><a:lstStyle/><a:p><a:r><a:t>Tide</a:t></a:r></a:p></p:txBody>")
}

/// What the only element of the slide is, read, and what it is once written and read again.
pub(super) fn both_ways(shapes: &str) -> [ElementKind; 2] {
    let imported = with_shapes(shapes);
    let of_shapes = imported.diagnostics.iter().filter(|told| told.code != "pptx.transition");
    assert_eq!(of_shapes.count(), 0, "{:?}", imported.diagnostics);
    let folder = tempfile::tempdir().expect("a folder");
    for file in &imported.files {
        let path = folder.path().join(&file.name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, &file.content).expect("written");
    }
    let written = crate::pptx::write(
        &imported.presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        folder.path(),
    )
    .expect("written");
    let again = read(&written.bytes).expect("read again");
    let only = |elements: &[Element]| elements.first().expect("an element").kind.clone();
    [only(&imported.presentation.slides()[1].elements), only(&again.presentation.slides()[1].elements)]
}

/// The shape an element is.
fn shape_of(kind: &ElementKind) -> &Shape {
    let ElementKind::Shape(shape) = kind else { panic!("a shape: {kind:?}") };
    shape
}

/// The places of a path.
fn places(nodes: &[PathNode]) -> Vec<(f64, f64)> {
    nodes.iter().map(|node| (node.point.x, node.point.y)).collect()
}

#[test]
fn a_shape_filled_with_a_picture_cuts_it_to_its_outline() {
    let triangle = shape("", &preset("triangle"), &format!("{PICTURE}<a:ln><a:noFill/></a:ln>"), "");
    for kind in both_ways(&triangle) {
        let ElementKind::Picture(picture) = &kind else { panic!("a picture: {kind:?}") };
        let Mask::Path(nodes) = &picture.mask else { panic!("a path: {:?}", picture.mask) };
        assert_eq!(places(nodes), [(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]);
    }
}

#[test]
fn the_eyes_of_a_face_are_no_holes_in_its_picture() {
    let face = shape("", &preset("smileyFace"), &format!("{PICTURE}<a:ln><a:noFill/></a:ln>"), "");
    let [ElementKind::Picture(picture), _] = both_ways(&face) else { panic!("a picture") };
    let Mask::Path(nodes) = &picture.mask else { panic!("a path: {:?}", picture.mask) };
    assert_eq!(nodes.len(), 4, "the ellipse alone");
}

#[test]
fn the_line_and_the_words_of_a_shape_are_over_its_picture() {
    let heart = shape("", &preset("triangle"), &format!("{PICTURE}{LINE}"), &word(""));
    for kind in both_ways(&heart) {
        let ElementKind::Group(group) = &kind else { panic!("a group: {kind:?}") };
        let [picture, over] = group.elements.as_slice() else { panic!("two elements: {group:?}") };
        assert!(matches!(picture.kind, ElementKind::Picture(_)));
        let over = shape_of(&over.kind);
        assert_eq!((over.kind, over.fill, over.stroke.map(|line| line.width)), (ShapeKind::Path, None, Some(2.0)));
        assert_eq!(over.body.to_plain(), "Tide");
        assert_eq!(over.area, Some(Rect::new(0.25, 0.5, 0.5, 0.5)));
    }
}

#[test]
fn the_words_of_a_shape_are_in_the_part_of_it_office_puts_them_in() {
    let area = |turned: &str, geometry: &str, properties: &str| {
        let [read, again] = both_ways(&shape(turned, geometry, LINE, &word(properties)));
        let areas = [shape_of(&read).area, shape_of(&again).area];
        assert_eq!(areas[0], areas[1], "{geometry} {properties}");
        areas[0].map(|area| [area.x, area.y, area.width, area.height])
    };
    assert_eq!(area("", &preset("rect"), ""), None);
    assert_eq!(area("", &preset("rightArrow"), ""), Some([0.0, 0.25, 0.875, 0.5]));
    assert_eq!(area("flipH=\"1\"", &preset("rightArrow"), ""), Some([0.125, 0.25, 0.875, 0.5]));
    assert_eq!(area("", &preset("ellipse"), ""), Some([0.14645, 0.14645, ROOT, ROOT]));
    // No room at the left: the 7.2 points of the usual one are more place for the words.
    assert_eq!(area("", &preset("rightArrow"), "lIns=\"0\""), Some([-0.036, 0.25, 0.911, 0.5]));
    assert_eq!(area("", &preset("rect"), "tIns=\"0\" lIns=\"345440\""), Some([0.1, -0.036, 0.9, 1.036]));
    assert_eq!(area("", &preset("rightArrow"), "wrap=\"none\""), Some([0.0, 0.25, 1.0, 0.5]));
}

#[test]
fn an_arc_a_connector_and_a_free_path_keep_their_heads() {
    let line = |ends: &str| LINE.replace("</a:ln>", &format!("{ends}</a:ln>"));
    let (head, tail) = ("<a:headEnd type=\"triangle\"/>", "<a:tailEnd type=\"stealth\"/>");
    let free = "<a:custGeom><a:avLst/><a:gdLst><a:gd name=\"half\" fmla=\"*/ w 1 2\"/></a:gdLst><a:pathLst><a:path \
                fill=\"none\"><a:moveTo><a:pt x=\"0\" y=\"b\"/></a:moveTo><a:lnTo><a:pt x=\"half\" y=\"0\"/></a:lnTo>\
                <a:lnTo><a:pt x=\"r\" y=\"vc\"/></a:lnTo></a:path></a:pathLst></a:custGeom>";
    for (geometry, ends, heads) in [
        (preset("arc"), tail.to_string(), Arrowheads::End),
        (preset("bentConnector3"), head.to_string(), Arrowheads::Start),
        (free.to_string(), format!("{head}{tail}"), Arrowheads::Both),
        (free.to_string(), String::new(), Arrowheads::None),
    ] {
        for kind in both_ways(&shape("", &geometry, &line(&ends), "")) {
            let drawn = shape_of(&kind);
            assert_eq!((drawn.kind, drawn.closed, drawn.heads), (ShapeKind::Path, false, heads), "{geometry}");
        }
    }
    let [read, _] = both_ways(&shape("flipH=\"1\"", free, LINE, ""));
    assert_eq!(places(&shape_of(&read).path), [(1.0, 1.0), (0.5, 0.0), (0.0, 0.5)], "its guides, turned over");
    let [read, again] = both_ways(&shape("", &preset("line"), &line(&format!("{head}{tail}")), ""));
    assert_eq!((shape_of(&read).kind, shape_of(&read).heads), (ShapeKind::Arrow, Arrowheads::Both));
    assert_eq!(read, again);
}

#[test]
fn the_picture_of_a_placeholder_with_words_is_behind_them() {
    let title = shape("", "", PICTURE, &word("")).replace("<p:nvPr/>", "<p:nvPr><p:ph type=\"title\"/></p:nvPr>");
    let imported = with_shapes(&title);
    let kinds: Vec<&str> =
        imported.presentation.slides()[1].elements.iter().map(|element| element.kind.word()).collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    assert_eq!(imported.presentation.slides()[1].title(), "Tide");
}

#[test]
fn a_picture_repeated_to_fill_a_shape_is_one_picture_of_its_copies() {
    let tile = "<a:tile tx=\"127000\" ty=\"0\" sx=\"50000\" sy=\"50000\" flip=\"x\" algn=\"b\"/>";
    let fill = PICTURE.replace("<a:stretch><a:fillRect/></a:stretch>", tile);
    let [ElementKind::Picture(picture), _] = both_ways(&shape("", &preset("ellipse"), &fill, "")) else {
        panic!("a picture")
    };
    assert_eq!((picture.mask, picture.picture.crop), (Mask::Ellipse, None));
    assert!(picture.picture.source.ends_with("-repeated.svg"), "{}", picture.picture.source);
    let imported = with_shapes(&shape("", &preset("ellipse"), &fill, ""));
    let made = imported.files.iter().find(|file| file.name == picture.picture.source).expect("the file");
    let text = String::from_utf8(made.content.clone()).expect("text");
    assert!(text.contains("viewBox=\"0 0 200 100\"") && text.contains("matrix(-1 0 0 1 "), "{text}");
    let drawn = decker_typeset::typeset_picture(&decker_typeset::Engine::new(), "svg", made.content.clone());
    assert_eq!(drawn.map(|_| ()), Ok(()));
}

#[test]
fn a_picture_with_a_line_around_it_keeps_the_line() {
    let frame = "<a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"1270000\" cy=\"1270000\"/></a:xfrm>";
    let picture = |line: &str| {
        let fill = PICTURE.replace("a:blipFill", "p:blipFill");
        format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"5\" name=\"Picture 4\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>{fill}\
             <p:spPr>{frame}{}{line}</p:spPr></p:pic>",
            preset("rect")
        )
    };
    let [ElementKind::Group(group), _] = both_ways(&picture(LINE)) else { panic!("a group") };
    let [below, over] = group.elements.as_slice() else { panic!("two elements: {group:?}") };
    assert!(matches!(below.kind, ElementKind::Picture(_)));
    assert!(shape_of(&over.kind).fill.is_none() && shape_of(&over.kind).stroke.is_some());
    assert!(both_ways(&picture("")).iter().all(|kind| matches!(kind, ElementKind::Picture(_))));
}

#[test]
fn a_group_without_a_size_has_that_of_what_is_in_it() {
    let inside = shape("", &preset("rect"), LINE, "");
    let group = format!(
        "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"9\" name=\"Group 8\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>\
         <a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/>\
         <a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{inside}</p:grpSp>"
    );
    for kind in both_ways(&group) {
        let ElementKind::Group(group) = &kind else { panic!("a group: {kind:?}") };
        assert_eq!(group.elements[0].attrs.rect, Rect::new(0.0, 0.0, 1.0, 1.0));
    }
}

#[test]
fn a_teardrop_is_drawn_with_its_point() {
    let [read, _] = both_ways(&shape("", &preset("teardrop"), LINE, ""));
    let points = places(&shape_of(&read).path);
    assert!(points.contains(&(1.0, 0.0)) && points.contains(&(0.0, 0.5)) && points.contains(&(0.5, 1.0)), "{points:?}");
}

#[test]
fn a_broken_line_stays_broken() {
    use decker_slides::Dash;
    for (named, dash) in [
        ("solid", Dash::Solid),
        ("sysDash", Dash::Dashed),
        ("lgDash", Dash::Dashed),
        ("sysDot", Dash::Dotted),
        ("lgDashDotDot", Dash::DashDotted),
        ("dashDot", Dash::DashDotted),
    ] {
        let line = LINE.replace("</a:ln>", &format!("<a:prstDash val=\"{named}\"/></a:ln>"));
        for kind in both_ways(&shape("", &preset("rect"), &line, "")) {
            assert_eq!(shape_of(&kind).stroke.map(|stroke| stroke.dash), Some(dash), "{named}");
        }
    }
}
