//! Texts that shrink to fit: those whose placeholder does, and the size PowerPoint had reached.

use decker_slides::ElementKind;
use decker_typeset::Engine;

use super::tests_powerpoint::{with_shapes, with_shapes_on, xfrm};

/// Whether the text of a title shrinks: `own` is what its box says, `master` what the master's does.
fn title_shrinks(own: &str, master: &str) -> bool {
    let title = format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title 1\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr>\
         <p:spPr/><p:txBody><a:bodyPr>{own}</a:bodyPr><a:lstStyle/><a:p><a:r><a:t>Tide</a:t></a:r></a:p></p:txBody></p:sp>"
    );
    let imported = with_shapes_on(&title, ["<a:bodyPr/>", &format!("<a:bodyPr>{master}</a:bodyPr>")]);
    let ElementKind::Text(text) = &imported.presentation.slides()[1].elements[0].kind else { panic!("a text") };
    text.body.shrink
}

#[test]
fn a_text_shrinks_as_its_placeholder_unless_it_says() {
    assert!(title_shrinks("", "<a:normAutofit/>"));
    assert!(title_shrinks("<a:normAutofit/>", ""));
    assert!(!title_shrinks("<a:noAutofit/>", "<a:normAutofit/>"));
    assert!(!title_shrinks("<a:spAutoFit/>", "<a:normAutofit/>"));
    assert!(!title_shrinks("", ""));
}

/// What is said after the import of a text of 26 lines, in a box where decker sets it at 77.5 %.
fn said(fit: &str, words: &str) -> Vec<String> {
    let line =
        format!("<a:p><a:r><a:rPr sz=\"2000\"><a:latin typeface=\"Fira Sans\"/></a:rPr><a:t>{words}</a:t></a:r></a:p>");
    let text = format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"Text 4\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}</p:spPr>\
         <p:txBody><a:bodyPr>{fit}</a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>",
        xfrm(1_270_000, 1_270_000, 5_080_000, 5_080_000),
        line.repeat(26)
    );
    let mut imported = with_shapes(&text);
    imported.diagnostics.clear();
    imported.compare_sizes(&Engine::new());
    imported.diagnostics.into_iter().map(|said| said.message).collect()
}

#[test]
fn a_text_of_another_size_than_in_powerpoint_is_said() {
    let stored =
        |scale: &str| said(&format!("<a:normAutofit fontScale=\"{scale}\" lnSpcReduction=\"20000\"/>"), "tide");
    assert!(stored("77500").is_empty(), "{:?}", stored("77500"));
    assert!(stored("70%").is_empty(), "one step away: {:?}", stored("70%"));
    let away = stored("55000");
    assert!(
        matches!(away.as_slice(), [one] if one.starts_with("Slide 2: ") && one.contains("78 %, 55 % in")),
        "{away:?}"
    );
    // A text that fitted in PowerPoint.
    assert_eq!(said("<a:normAutofit/>", "tide").len(), 1);
    // A size that is none, and a text that does not shrink.
    assert!(stored("many").is_empty() && stored("0").is_empty() && said("", "tide").is_empty());
}
