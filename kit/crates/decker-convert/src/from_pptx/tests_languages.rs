//! Tests of the languages of PowerPoint files: `lang` and `noProof` on runs, the language of
//! the presentation, and the round trip of what the export writes.

use decker_slides::{Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, TextBody, TextBox};
use decker_text::{CharStyle, Inline, Text};

use super::read;
use crate::pptx::tests::{part, parts};
use crate::pptx::write;

/// A presentation of one text box of runs, in the language `language`.
fn presentation(language: &str, runs: &[(&str, Option<&str>)]) -> Presentation {
    let mut presentation = Presentation::new();
    presentation.meta.language = language.to_string();
    let slide = presentation.push_slide(SlideAttrs::default());
    let inlines: Vec<Inline> = runs
        .iter()
        .map(|(words, tag)| Inline::run(words, CharStyle { language: tag.map(str::to_string), ..CharStyle::default() }))
        .collect();
    let mut body = TextBody::plain(&[""]);
    body.paragraphs[0].text = Text::from_inlines(inlines);
    let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 300.0, 40.0), ..ElementAttrs::default() };
    presentation.push_element(
        &Container::Slide(slide),
        attrs,
        ElementKind::Text(TextBox { body, ..TextBox::default() }),
    );
    presentation
}

/// The languages of the runs of the first text of a presentation, as read.
fn languages(presentation: &Presentation) -> Vec<Option<String>> {
    let slide = &presentation.slides()[0];
    let ElementKind::Text(text) = &slide.elements[0].kind else { return Vec::new() };
    text.body.paragraphs[0]
        .text
        .inlines()
        .iter()
        .filter_map(|inline| match &inline.kind {
            decker_text::InlineKind::Run(run) => Some(run.style.language.clone()),
            _ => None,
        })
        .collect()
}

/// Each run says its language, with its region, as PowerPoint does; "no proofing" is a switch.
#[test]
fn runs_say_their_language() {
    let made = presentation("en-GB", &[("The ", None), ("la mer ", Some("fr")), ("Ada", Some("zxx"))]);
    let place = tempfile::tempdir().expect("a folder");
    let written = write(&made.every_slide(), place.path()).expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    assert!(slide.contains("<a:rPr lang=\"en-GB\""), "{slide}");
    assert!(slide.contains("<a:rPr lang=\"fr-FR\""), "{slide}");
    assert!(slide.contains("<a:rPr noProof=\"1\""), "{slide}");
}

/// What is written is read back: the presentation's language and the runs' own.
#[test]
fn the_languages_come_back() {
    let made = presentation("en-GB", &[("The ", None), ("la mer ", Some("fr-CA")), ("Ada", Some("zxx"))]);
    let place = tempfile::tempdir().expect("a folder");
    let written = write(&made.every_slide(), place.path()).expect("written");
    let back = read(&written.bytes).expect("read").presentation;
    assert_eq!(back.meta.language, "en-GB");
    assert_eq!(languages(&back), [None, Some("fr-CA".to_string()), Some("zxx".to_string())]);
}

/// A file that does not name its language has the language most of its text is in.
#[test]
fn the_most_common_language_is_the_presentations() {
    let made = presentation("", &[("A long sentence in English. ", Some("en-GB")), ("un mot", Some("fr"))]);
    let place = tempfile::tempdir().expect("a folder");
    let written = write(&made.every_slide(), place.path()).expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    assert!(slide.contains("lang=\"en-GB\"") && slide.contains("lang=\"fr-FR\""), "{slide}");
    let back = read(&written.bytes).expect("read").presentation;
    assert_eq!(back.meta.language, "en-GB");
    assert_eq!(languages(&back), [None, Some("fr".to_string())]);
}

/// The same marks are the first ones in German and those inside « » in French: each passage has its own.
#[test]
fn the_marks_come_back_in_a_paragraph_of_two_languages() {
    let runs = [("Dit 'Haus', \"bold\", ", None), ("a \"deux\" c'est", Some("fr")), (" et ", None)];
    let made = presentation("fr", &[&runs[..], &[("ein \"Uhr\"", Some("de")), (" \"fin\".", None)]].concat());
    let place = tempfile::tempdir().expect("a folder");
    let written = write(&made.every_slide(), place.path()).expect("written");
    let back = read(&written.bytes).expect("read").presentation;
    let ElementKind::Text(text) = &back.slides()[0].elements[0].kind else { panic!("a text") };
    let expected = "Dit 'Haus', \"bold\", a \"deux\" c'est et ein \"Uhr\" \"fin\".";
    assert_eq!(text.body.paragraphs[0].text.to_plain(), expected);
}

/// The marks are those of the PDF, in the language of each passage and of each element; those typed come back.
#[test]
fn quotation_marks_are_those_of_the_language_and_come_back_as_typed() {
    let runs = [("\"Auto\" it's, \"", None), ("unter", None), ("\" and ", None), ("\"deep\"", Some("en-GB"))];
    let mut made = presentation("de", &runs);
    // A whole element in another language, and one typed with the marks of a third, which stay.
    let slide = Container::Slide(made.slides()[0].id);
    for (words, language) in [("\"eau\"", Some("fr")), ("‹a›, «b»", None)] {
        let text = TextBox { body: TextBody::plain(&[words]), ..TextBox::default() };
        let attrs = ElementAttrs { language: language.map(String::from), ..ElementAttrs::default() };
        made.push_element(&slide, attrs, ElementKind::Text(text));
    }
    let place = tempfile::tempdir().expect("a folder");
    let written = write(&made.every_slide(), place.path()).expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    let words: String = slide.split("<a:t>").skip(1).filter_map(|rest| rest.split("</a:t>").next()).collect();
    for printed in ["„Auto“ it’s, „unter“ and ", "“deep”", "«\u{202f}eau\u{202f}»", "‹a›, «b»"] {
        assert!(words.contains(printed), "{printed} in {words}");
    }
    let back = read(&written.bytes).expect("read").presentation;
    let texts = |presentation: &Presentation| -> Vec<String> {
        let plain = |kind: &ElementKind| match kind {
            ElementKind::Text(text) => text.body.paragraphs[0].text.to_plain(),
            _ => String::new(),
        };
        presentation.slides()[0].elements.iter().map(|element| plain(&element.kind)).collect()
    };
    assert_eq!(texts(&back), texts(&made));
}
