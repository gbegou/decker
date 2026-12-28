//! Formulas of PowerPoint in text boxes and shapes: read, written, and read again.

use decker_doc::Align;
use decker_slides::{ElementKind, Paragraph, TextBox};
use decker_text::InlineKind;

use super::tests_powerpoint::xfrm;
use super::tests_shapes::both_ways;

/// The namespaces of a formula.
const NS: &str = "xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" \
     xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"";

/// The color of a run, as DrawingML has it.
fn colored(color: &str) -> String {
    format!("<a:rPr><a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill></a:rPr>")
}

/// A run of a formula, with its properties.
fn run(properties: &str, words: &str) -> String {
    format!("<m:r>{properties}<m:t>{words}</m:t></m:r>")
}

/// A paragraph that is one displayed formula, at a place (`m:jc`) if one is given.
fn displayed(place: &str, omml: &str) -> String {
    let place = if place.is_empty() {
        String::new()
    } else {
        format!("<m:oMathParaPr><m:jc m:val=\"{place}\"/></m:oMathParaPr>")
    };
    format!("<a:p><a14:m {NS}><m:oMathPara {NS}>{place}<m:oMath>{omml}</m:oMath></m:oMathPara></a14:m></a:p>")
}

/// A paragraph of words.
fn words(words: &str) -> String {
    format!("<a:p><a:r><a:t>{words}</a:t></a:r></a:p>")
}

/// A text box with these paragraphs, and what else its look says.
fn text_box(look: &str, paragraphs: &str) -> String {
    let frame = xfrm(0, 0, 2_540_000, 1_270_000);
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"TextBox 4\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\
         <p:spPr>{frame}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>{look}</p:spPr>\
         <p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"
    )
}

/// The text box an element is.
fn boxed(kind: &ElementKind) -> &TextBox {
    let ElementKind::Text(text) = kind else { panic!("a text box: {kind:?}") };
    text
}

/// The sources of the formulas of a paragraph.
fn sources(paragraph: &Paragraph) -> Vec<&str> {
    let source = |inline: &'_ decker_text::Inline| matches!(inline.kind, InlineKind::Math(_));
    let math = paragraph.text.inlines().iter().filter(|inline| source(inline));
    math.filter_map(|inline| if let InlineKind::Math(math) = &inline.kind { Some(math.source.as_str()) } else { None })
        .collect()
}

#[test]
fn a_formula_alone_in_its_paragraph_is_displayed_where_it_says() {
    let formula = run("", "f(x),g=1");
    for (place, expected) in
        [("", Align::Center), ("centerGroup", Align::Center), ("left", Align::Left), ("right", Align::Right)]
    {
        let shape = text_box("", &format!("{}{}", words("With"), displayed(place, &formula)));
        for kind in both_ways(&shape) {
            let paragraph = &boxed(&kind).body.paragraphs[1];
            assert_eq!(sources(paragraph), ["display(f(x)\\, g = 1)"], "{place}");
            assert_eq!(paragraph.align.unwrap_or_default(), expected, "{place}");
        }
    }
}

#[test]
fn a_formula_keeps_its_colors() {
    let red = colored("C00000");
    let formula = format!("{}{}{}", run(&red, "a"), run(&red, "+b"), run("", "=c"));
    for kind in both_ways(&text_box("", &format!("{}{}", words("With"), displayed("", &formula)))) {
        let paragraph = &boxed(&kind).body.paragraphs[1];
        assert_eq!(sources(paragraph), ["display(text(fill: #rgb(\"#c00000\"), a + b) = c)"]);
    }
    // Alone in its box, it is a formula of its own, in one color.
    for kind in both_ways(&text_box("", &displayed("", &run(&red, "a")))) {
        let ElementKind::Formula(formula) = &kind else { panic!("a formula: {kind:?}") };
        assert_eq!(formula.source, "a");
        assert!(formula.color.is_some());
    }
}

#[test]
fn the_frame_of_a_formula_is_kept() {
    let look = "<a:solidFill><a:srgbClr val=\"FFEEAA\"/></a:solidFill>\
                <a:ln w=\"25400\"><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:ln>";
    for kind in both_ways(&text_box(look, &displayed("", &run("", "a=b")))) {
        let text = boxed(&kind);
        assert!(text.fill.is_some() && text.stroke.is_some());
        assert_eq!(sources(&text.body.paragraphs[0]), ["display(a = b)"]);
    }
}

#[test]
fn a_text_box_that_does_not_wrap_stays_so() {
    let shape = text_box("", &words("A label")).replace("<a:bodyPr/>", "<a:bodyPr wrap=\"none\"/>");
    assert!(both_ways(&shape).iter().all(|kind| boxed(kind).body.no_wrap));
    assert!(both_ways(&text_box("", &words("A label"))).iter().all(|kind| !boxed(kind).body.no_wrap));
}

#[test]
fn a_box_has_the_looks_of_its_own_list_style() {
    let style = "<a:lstStyle><a:lvl1pPr><a:buChar char=\"→\"/><a:defRPr sz=\"2400\" b=\"1\"><a:solidFill>\
                 <a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>";
    let plain = "<a:p><a:pPr><a:buNone/></a:pPr><a:r><a:rPr b=\"0\"/><a:t>Plain</a:t></a:r></a:p>";
    let shape = text_box("", &format!("{}{plain}", words("Tide"))).replace("<a:lstStyle/>", style);
    for kind in both_ways(&shape) {
        let [first, second] = boxed(&kind).body.paragraphs.as_slice() else { panic!("two paragraphs") };
        assert_eq!((first.size, first.bullet, first.mark.as_deref()), (Some(24.0), Some(0), Some("→")));
        assert_eq!((second.size, second.bullet), (Some(24.0), None));
        let look = |paragraph: &Paragraph| match &paragraph.text.inlines()[0].kind {
            InlineKind::Run(run) => (run.style.bold, run.style.color.is_some()),
            other => panic!("a run: {other:?}"),
        };
        assert_eq!((look(first), look(second)), ((true, true), (false, true)));
    }
}

#[test]
fn tabs_before_a_text_put_it_farther() {
    for kind in both_ways(&text_box("", &format!("{}{}", words("Part"), words("\t\tChapter")))) {
        let paragraph = &boxed(&kind).body.paragraphs[1];
        assert_eq!((paragraph.text.to_plain().as_str(), paragraph.bullet), ("Chapter", Some(2)));
        assert_eq!(paragraph.mark.as_deref(), Some(""));
    }
}

#[test]
fn the_room_around_a_paragraph_is_read_in_points_and_in_shares() {
    let of = |properties: &str, size: &str| {
        format!("<a:p><a:pPr>{properties}</a:pPr><a:r><a:rPr sz=\"{size}\"/><a:t>Tide</a:t></a:r></a:p>")
    };
    let points = "<a:lnSpc><a:spcPct val=\"80000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"600\"/></a:spcBef>";
    let shares = "<a:spcBef><a:spcPct val=\"50%\"/></a:spcBef><a:spcAft><a:spcPct val=\"100000\"/></a:spcAft>";
    let paragraphs = format!("{}{}{}", of(points, "1000"), of(shares, "1000"), of("", "1000"));
    for kind in both_ways(&text_box("", &paragraphs)) {
        let read: Vec<_> = boxed(&kind)
            .body
            .paragraphs
            .iter()
            .map(|one| (one.space_before, one.space_after, one.line_spacing))
            .collect();
        assert_eq!(read, [(Some(6.0), None, Some(0.8)), (Some(6.0), Some(12.0), None), (None, None, None)]);
    }
}
