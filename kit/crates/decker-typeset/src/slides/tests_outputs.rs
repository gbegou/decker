//! Tests of the outputs of a presentation: which slides each has, their numbers, and the notes.

use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, Output, Presentation, Rect, SlideAttrs, SlideId, TextBody, TextBox,
    Visibility,
};

use super::tests::sound;
use super::{typeset, write, Options, Pages};
use crate::{Engine, Files};

/// The rectangle of the footer.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 200.0);

/// A presentation of four slides: talk only, handout only, draft, everywhere, all of a
/// layout whose footer numbers them.
fn four_visibilities() -> Presentation {
    let mut presentation = Presentation::new();
    presentation.push_layout(Layout { name: "Numbered".into(), ..Layout::default() });
    let footer = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    let body = TextBody::plain(&["Page {{slide}} of {{slides}}"]);
    let numbered = Container::Layout("Numbered".into());
    presentation.push_element(&numbered, footer, ElementKind::Text(TextBox { body, ..TextBox::default() }));
    for visibility in [Visibility::TalkOnly, Visibility::HandoutOnly, Visibility::Draft, Visibility::Everywhere] {
        let layout = Some("Numbered".into());
        presentation.push_slide(SlideAttrs { visibility, layout, ..SlideAttrs::default() });
    }
    presentation
}

#[test]
fn the_handout_has_the_numbers_of_the_talk() {
    let presentation = four_visibilities();
    let numbers = |output| -> Vec<String> {
        let of = |index| super::Variables::of(&presentation, index, output).fill("{{slide}}/{{slides}}");
        (0..4).map(of).collect()
    };
    assert_eq!(numbers(Some(Output::Talk)), ["1/2", "/2", "/2", "2/2"]);
    // The numbers of the talk on paper too: the slide that is only there comes between two of them.
    assert_eq!(numbers(Some(Output::Handout)), ["/2", "1.1/2", "/2", "2/2"]);
    assert_eq!(numbers(None), ["1/2", "1.1/2", "/2", "2/2"]);
}

#[test]
fn an_output_has_only_its_slides_and_the_editor_has_them_all() {
    let presentation = four_visibilities();
    let ids: Vec<SlideId> = presentation.slides().iter().map(|slide| slide.id).collect();
    let pages = |output| {
        let typeset = sound(&presentation, &Options { output, ..Options::default() });
        let slides: Vec<SlideId> = typeset.written.pages.iter().map(|page| page.slide).collect();
        (typeset.compiled.page_count(), slides, typeset.written.source)
    };
    let (count, slides, source) = pages(Some(Output::Talk));
    assert_eq!((count, slides), (2, vec![ids[0], ids[3]]));
    assert!(source.contains("Page 1 of 2") && source.contains("Page 2 of 2"), "{source}");
    let (count, slides, _) = pages(Some(Output::Handout));
    assert_eq!((count, slides), (2, vec![ids[1], ids[3]]));
    let (count, slides, _) = pages(None);
    assert_eq!((count, slides), (4, ids));
}

#[test]
fn the_notes_are_printed_under_the_slide_and_a_mistake_in_them_does_not_stop_the_rest() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let names = decker_text::markdown::Names::default();
    let notes = decker_text::markdown::read("Say *slowly* that $nosuchname$ grows.", &names);
    presentation.apply(decker_slides::Operation::ReplaceNotes { slide, start: 0, end: 0, with: notes }).expect("set");
    let options = Options { pages: Pages::Notes, ..Options::default() };
    let written = write(&presentation, &options);
    assert!(written.source.contains("slides.notes-page"), "{}", written.source);
    let done = typeset(&Engine::new(), &presentation, &Files::none(), &options).expect("typeset");
    assert_eq!(done.compiled.page_count(), 1);
    // The page is a sheet of paper, not a slide.
    let (width, height) = done.compiled.page_size(0).expect("a page");
    assert!(width < height);
}
