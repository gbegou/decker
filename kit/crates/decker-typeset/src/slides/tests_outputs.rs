//! Tests of the outputs of a presentation: which slides each has, their numbers, and the notes.

use decker_doc::{Asked, Audience};
use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, Paragraph, Presentation, Rect, Sheets, SlideAttrs, SlideId, TextBody,
    TextBox,
};

use super::tests::sound;
use super::{typeset, write, Options, Pages};
use crate::{Engine, Files};

/// The rectangle of the footer.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 200.0);

/// A presentation of four slides: talk only, handout only, draft, everywhere, all of a
/// layout whose footer numbers them.
fn four_slides() -> Presentation {
    let mut presentation = Presentation::new();
    presentation.push_layout(Layout { name: "Numbered".into(), ..Layout::default() });
    let footer = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    let body = TextBody::plain(&["Page {{slide}} of {{slides}}"]);
    let numbered = Container::Layout("Numbered".into());
    presentation.push_element(&numbered, footer, ElementKind::Text(TextBox { body, ..TextBox::default() }));
    for tags in ["talk", "handout", "draft", ""] {
        let layout = Some("Numbered".into());
        presentation.push_slide(SlideAttrs { only: decker_doc::tags_in([tags]), layout, ..SlideAttrs::default() });
    }
    presentation
}

#[test]
fn the_handout_has_the_numbers_of_the_talk() {
    let presentation = four_slides();
    let numbers = |edition: &str| -> Vec<String> {
        let printed = presentation
            .printed(Audience::Reads, Asked { edition: Some(edition), ..Asked::default() })
            .expect("slides");
        let made = printed.with_names();
        let of = |index| super::Variables::of(made, index).fill("{{slide}}/{{slides}}");
        (0..made.slides().len()).map(of).collect()
    };
    assert_eq!(numbers("talk"), ["1/2", "2/2"]);
    // The numbers of the talk on paper too: the slide that is only there comes between two of them.
    assert_eq!(numbers("handout"), ["1.1/2", "2/2"]);
    assert_eq!(numbers("all"), ["1/2", "1.1/2", "/2", "2/2"]);
}

#[test]
fn an_output_has_only_its_slides_and_the_editor_has_them_all() {
    let presentation = four_slides();
    let ids: Vec<SlideId> = presentation.slides().iter().map(|slide| slide.id).collect();
    let pages = |edition: &str| {
        let printed = presentation
            .printed(Audience::Reads, Asked { edition: Some(edition), ..Asked::default() })
            .expect("slides");
        let typeset = sound(printed.with_names(), &Options::default());
        let slides: Vec<SlideId> = typeset.written.pages.iter().map(|page| page.slide).collect();
        (typeset.compiled.page_count(), slides, typeset.written.source)
    };
    let (count, slides, source) = pages("talk");
    assert_eq!((count, slides), (2, vec![ids[0], ids[3]]));
    assert!(source.contains("Page 1 of 2") && source.contains("Page 2 of 2"), "{source}");
    let (count, slides, _) = pages("handout");
    assert_eq!((count, slides), (2, vec![ids[1], ids[3]]));
    let (count, slides, _) = pages("all");
    assert_eq!((count, slides), (4, ids));
}

#[test]
fn the_notes_have_the_slides_of_the_talk() {
    let presentation = four_slides();
    let ids: Vec<_> = presentation.slides().iter().map(|slide| slide.id).collect();
    let options = Options { pages: Pages::Notes, ..Options::default() };
    let printed = presentation.printed(Audience::Watches, Asked::default()).expect("slides");
    let written = sound(printed.with_names(), &options).written;
    let slides: Vec<_> = written.pages.iter().map(|page| page.slide).collect();
    assert_eq!(slides, [ids[0], ids[3]]);
    for number in ["Page 1 of 2", "Page 2 of 2"] {
        assert!(written.source.contains(number), "{number}: {}", written.source);
    }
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

#[test]
fn a_note_is_at_the_foot_of_its_slide_on_paper() {
    let names = decker_text::markdown::Names::default();
    let text = decker_text::markdown::read("Tides^[Not really.] rise", &names);
    let mut presentation = Presentation::new();
    let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    let body = TextBody { paragraphs: vec![Paragraph { text, ..Paragraph::default() }], ..TextBody::default() };
    let attrs = ElementAttrs { rect: Rect::new(60.0, 60.0, 300.0, 100.0), ..ElementAttrs::default() };
    presentation.push_element(&slide, attrs, ElementKind::Text(TextBox { body, ..TextBox::default() }));
    let options = Options { pages: Pages::Sheets(Sheets { per_page: 4, lines: false }), ..Options::default() };
    let written = sound(&presentation, &options).written.source;
    assert!(written.contains("slides.note-on-sheet") && !written.contains("slides.note("), "{written}");
}

#[test]
fn a_handout_on_paper_has_several_slides_on_a_page() {
    let mut presentation = Presentation::new();
    presentation.settings.size = decker_slides::Size { width: 400.0, height: 300.0 };
    for _ in 0..5 {
        presentation.push_slide(SlideAttrs::default());
    }
    for (per_page, lines, pages, upright) in
        [(2, false, 3, true), (2, true, 3, true), (4, false, 2, false), (4, true, 2, true), (6, false, 1, true)]
    {
        let options = Options { pages: Pages::Sheets(Sheets { per_page, lines }), ..Options::default() };
        let done = typeset(&Engine::new(), &presentation, &Files::none(), &options).expect("typeset");
        assert_eq!(done.compiled.page_count(), pages, "{per_page} {lines}");
        let (width, height) = done.compiled.page_size(0).expect("a page");
        assert_eq!(width < height, upright, "{per_page} {lines}");
        assert!((width.min(height) - 595.28).abs() < 0.1, "A4");
    }
}

#[test]
fn the_notes_keep_their_paragraphs_and_have_the_font_of_the_slide() {
    let mut presentation = Presentation::new();
    presentation.push_layout(Layout {
        name: "Plain".into(),
        style: decker_slides::Style { font: Some("Fira Sans".into()), ..decker_slides::Style::default() },
        ..Layout::default()
    });
    let layout = Some("Plain".into());
    let slide = presentation.push_slide(SlideAttrs { layout, ..SlideAttrs::default() });
    let names = decker_text::markdown::Names::default();
    let notes = decker_text::markdown::read_paragraphs("Say *slowly*.\n\nThen pause.", &names);
    presentation.apply(decker_slides::Operation::ReplaceNotes { slide, start: 0, end: 0, with: notes }).expect("set");
    let options = Options { pages: Pages::Notes, ..Options::default() };
    let written = write(&presentation, &options);
    let page = written.source.split("slides.notes-page").nth(1).expect("a page of notes");
    assert!(page.contains("parbreak()") && page.contains("font: \"Fira Sans\""), "{page}");
    let done = typeset(&Engine::new(), &presentation, &Files::none(), &options).expect("typeset");
    let pdf = done.compiled.pdf("", None).expect("a PDF");
    let pdf = String::from_utf8_lossy(&pdf);
    assert!(pdf.contains("FiraSans") && !pdf.contains("Libertinus"), "only one family is used");
}
