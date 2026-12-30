//! Tests of the languages of PowerPoint files: `lang` and `noProof` on runs, the language of
//! the presentation, and the round trip of what the export writes.

use decker_doc::Asked;
use decker_slides::{
    Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, SlidesPdf, TextBody, TextBox,
};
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
    let written =
        write(&made.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path()).expect("written");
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
    let written =
        write(&made.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path()).expect("written");
    let back = read(&written.bytes).expect("read").presentation;
    assert_eq!(back.meta.language, "en-GB");
    assert_eq!(languages(&back), [None, Some("fr-CA".to_string()), Some("zxx".to_string())]);
}

/// A file that does not name its language has the language most of its text is in.
#[test]
fn the_most_common_language_is_the_presentations() {
    let made = presentation("", &[("A long sentence in English. ", Some("en-GB")), ("un mot", Some("fr"))]);
    let place = tempfile::tempdir().expect("a folder");
    let written =
        write(&made.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), place.path()).expect("written");
    let slide = part(&parts(&written.bytes), "ppt/slides/slide1.xml");
    assert!(slide.contains("lang=\"en-GB\"") && slide.contains("lang=\"fr-FR\""), "{slide}");
    let back = read(&written.bytes).expect("read").presentation;
    assert_eq!(back.meta.language, "en-GB");
    assert_eq!(languages(&back), [None, Some("fr".to_string())]);
}
