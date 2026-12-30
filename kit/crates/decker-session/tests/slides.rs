//! An open presentation, from the outside: what decker Stage does with one, without the
//! thread.

use std::path::Path;

use decker_doc::Place;
use decker_session::{create_presentation, OpenPresentation, Outside, PdfChoices, SlidesPages, PRESENTATION_FILE};
use decker_slides::edit::{Clipboard, Command, NewElement, Position, Selection, SlideChange};
use decker_slides::{Container, ElementId, Rect, SlideId, Step};
use decker_text::Text;
use decker_typeset::Engine;

/// A folder with a new presentation in it ("Tides", theme "Ocean"), removed when the
/// value is dropped.
fn folder() -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    create_presentation(place.path(), "Tides", "Ocean").expect("the presentation is made");
    place
}

/// Opens the presentation of a folder.
fn open(place: &Path) -> OpenPresentation {
    let (open, recovery) = OpenPresentation::open(place, "Ana").expect("the presentation opens");
    assert_eq!(recovery, None);
    open
}

/// The id of the slide at a rank.
fn slide(open: &OpenPresentation, rank: usize) -> SlideId {
    open.presentation().slides()[rank].id
}

/// The id of the first element of the slide at a rank (its title, on a new slide).
fn title_of(open: &OpenPresentation, rank: usize) -> ElementId {
    open.presentation().slides()[rank].elements[0].id
}

/// Puts the caret at the end of the title of the slide at a rank.
fn caret_in_title(open: &mut OpenPresentation, rank: usize) {
    let title = title_of(open, rank);
    let length = open.presentation().slides()[rank].title().chars().count();
    open.select(&Selection::caret(Position::paragraph(title, 0, length)));
}

/// Types words where the caret is.
fn type_in(open: &mut OpenPresentation, words: &str) {
    open.run(Command::Insert(Text::plain(words))).expect("typed");
}

/// The file of the presentation, as it is on the disk.
fn on_disk(place: &Path) -> String {
    std::fs::read_to_string(place.join(PRESENTATION_FILE)).expect("the file is there")
}

#[test]
fn a_new_presentation_opens_on_its_first_slide_and_is_typeset() {
    let place = folder();
    let mut open = open(place.path());
    assert_eq!(open.selection(), &Selection::on(Container::Slide(slide(&open, 0))));
    let delta = open.refresh(&Engine::new());
    assert_eq!((delta.slides.len(), delta.pages.len(), delta.modified), (1, 1, false));
    assert_eq!(delta.pages[0].slide, slide(&open, 0));
    assert!(delta.pages[0].page.svg.starts_with("<svg"));
    assert_eq!(delta.shown.slide, Some(slide(&open, 0)));
    // The frames of the elements of the shown slide, for the canvas.
    assert_eq!(delta.shown.frames.len(), open.presentation().slides()[0].elements.len());
    assert!(delta.diagnostics.is_empty(), "{:?}", delta.diagnostics);
}

#[test]
fn commands_change_the_presentation_and_only_the_slides_that_changed_are_sent_again() {
    let place = folder();
    let mut open = open(place.path());
    let engine = Engine::new();
    open.refresh(&engine);

    open.run(Command::AddSlide { layout: Some("Title and content".into()) }).expect("a slide");
    open.run(Command::AddSlide { layout: Some("Title and content".into()) }).expect("a slide");
    assert!(matches!(open.selection(), Selection::Text { .. }), "the caret is in the title of the new slide");
    assert_eq!(open.selection().slides(open.presentation()), [slide(&open, 2)]);
    let delta = open.refresh(&engine);
    assert_eq!(delta.slides.len(), 3);
    let sent: Vec<SlideId> = delta.pages.iter().map(|page| page.slide).collect();
    assert_eq!(sent, [slide(&open, 1), slide(&open, 2)], "the first slide is as it was");

    caret_in_title(&mut open, 1);
    type_in(&mut open, "Waves");
    let delta = open.refresh(&engine);
    let sent: Vec<SlideId> = delta.pages.iter().map(|page| page.slide).collect();
    assert_eq!(sent, [slide(&open, 1)]);
    assert_eq!(open.presentation().slides()[1].title(), "Waves");
    assert_eq!((delta.undo.as_deref(), delta.modified), (Some("Typing"), true));
    // The caret is after the word, and the canvas shows its slide.
    let title = title_of(&open, 1);
    assert_eq!(delta.shown.selection, Selection::caret(Position::paragraph(title, 0, 5)));
    assert_eq!(delta.shown.slide, Some(slide(&open, 1)));

    // Two slides change places in the sorter: their numbers, printed at the foot, change,
    // so both are drawn again, and the first slide is not.
    let last = slide(&open, 2);
    open.select(&Selection::Slides(vec![last]));
    open.run(Command::MoveSlides { to: 1 }).expect("moved");
    let delta = open.refresh(&engine);
    let sent: Vec<SlideId> = delta.pages.iter().map(|page| page.slide).collect();
    assert_eq!(sent, [slide(&open, 1), slide(&open, 2)]);
    assert_eq!(delta.slides[1], last);

    // A text box added on the first slide changes no other.
    open.select(&Selection::on(Container::Slide(slide(&open, 0))));
    open.run(Command::InsertElement { what: NewElement::Text, rect: None }).expect("a text box");
    type_in(&mut open, "Moon");
    let delta = open.refresh(&engine);
    let sent: Vec<SlideId> = delta.pages.iter().map(|page| page.slide).collect();
    assert_eq!(sent, [slide(&open, 0)]);
}

#[test]
fn letters_typed_in_a_row_are_one_step_of_undo_and_a_selection_ends_it() {
    let place = folder();
    let mut open = open(place.path());
    caret_in_title(&mut open, 0);
    for letter in [" ", "a", "n", "d"] {
        type_in(&mut open, letter);
    }
    assert_eq!(open.presentation().slides()[0].title(), "Tides and");
    caret_in_title(&mut open, 0);
    type_in(&mut open, " waves");

    assert!(open.undo().expect("it applies"));
    assert_eq!(open.presentation().slides()[0].title(), "Tides and");
    assert!(open.undo().expect("it applies"));
    assert_eq!(open.presentation().slides()[0].title(), "Tides");
    // The caret is back where the typing started.
    assert_eq!(open.selection(), &Selection::caret(Position::paragraph(title_of(&open, 0), 0, 5)));
    assert!(!open.undo().expect("it applies"), "nothing more to undo");

    assert!(open.redo().expect("it applies"));
    assert_eq!(open.presentation().slides()[0].title(), "Tides and");
    assert_eq!(open.revision(), 8);
}

#[test]
fn a_saved_presentation_reads_back_the_same_and_is_no_longer_modified() {
    let place = folder();
    let mut open = open(place.path());
    open.run(Command::AddSlide { layout: Some("Title and content".into()) }).expect("a slide");
    let rect = Some(Rect::new(100.0, 300.0, 300.0, 80.0));
    open.run(Command::InsertElement { what: NewElement::Formula { source: "E = m c^2".into() }, rect })
        .expect("a formula");
    assert!(open.is_modified());
    open.save().expect("saved");
    assert!(!open.is_modified());
    assert!(on_disk(place.path()).contains("E = m c^2"));

    let again = self::open(place.path());
    assert_eq!(again.presentation().renumbered(), open.presentation().renumbered());
}

#[test]
fn unsaved_work_is_kept_in_a_recovery_copy_and_can_be_taken_back() {
    let place = folder();
    let mut open = open(place.path());
    caret_in_title(&mut open, 0);
    type_in(&mut open, " rise");
    open.keep_recovery().expect("the copy is written");
    drop(open);

    let (mut again, recovery) = OpenPresentation::open(place.path(), "Ana").expect("it opens");
    let recovery = recovery.expect("a recovery copy");
    assert_eq!(again.presentation().slides()[0].title(), "Tides");
    again.use_recovery(&recovery).expect("the copy is read");
    assert_eq!(again.presentation().slides()[0].title(), "Tides rise");
    assert!(again.is_modified());
    again.save().expect("saved");
    assert_eq!(OpenPresentation::open(place.path(), "Ana").expect("it opens").1, None);
}

#[test]
fn an_element_typst_refuses_is_set_aside_named_by_its_slide_and_the_rest_is_typeset() {
    let place = folder();
    let mut open = open(place.path());
    let engine = Engine::new();
    let rect = Some(Rect::new(100.0, 300.0, 300.0, 80.0));
    // `speed` is not a name Typst's formulas know.
    open.run(Command::InsertElement { what: NewElement::Formula { source: "speed = d/t".into() }, rect })
        .expect("a formula");
    let wrong = open.selection().element_ids()[0];
    let delta = open.refresh(&engine);
    assert_eq!(delta.pages.len(), 1, "the slide is typeset all the same");
    let said = &delta.diagnostics[0];
    assert_eq!(said.code, "slides.element-refused");
    assert_eq!(said.place, Place::Slide { slide: slide(&open, 0).0, element: Some(wrong.0) });

    // Set aside it stays, while it is not changed; typing elsewhere does not ask Typst
    // about it again, and the diagnostic is still there.
    caret_in_title(&mut open, 0);
    type_in(&mut open, "!");
    let delta = open.refresh(&engine);
    assert_eq!(open.failed().len(), 1);
    assert_eq!(delta.diagnostics.len(), 1);

    // Mended, it is typeset.
    let mended = decker_slides::ElementKind::Formula(decker_slides::Formula {
        source: "v = d/t".into(),
        ..decker_slides::Formula::default()
    });
    open.select(&Selection::elements(Container::Slide(slide(&open, 0)), vec![wrong]));
    open.run(Command::ChangeElement(Box::new(mended))).expect("changed");
    let delta = open.refresh(&engine);
    assert!(open.failed().is_empty() && delta.diagnostics.is_empty(), "{:?}", delta.diagnostics);
}

#[test]
fn a_presentation_is_presented_click_by_click_and_exported_as_pdf() {
    let place = folder();
    let mut open = open(place.path());
    let engine = Engine::new();
    open.refresh(&engine);
    // The title appears at the first click.
    let title = title_of(&open, 0);
    open.select(&Selection::elements(Container::Slide(slide(&open, 0)), vec![title]));
    open.run(Command::AddStep(Step::appear(1))).expect("a build");
    open.refresh(&engine);

    let first = open.presented(&engine, slide(&open, 0), 0).expect("typeset").expect("a page");
    let clicked = open.presented(&engine, slide(&open, 0), 1).expect("typeset").expect("a page");
    let past = open.presented(&engine, slide(&open, 0), 7).expect("typeset").expect("a page");
    assert_ne!(first.page.svg, clicked.page.svg);
    assert_eq!(clicked.page.svg, past.page.svg, "past the last click, the last page");
    assert_eq!(open.presented(&engine, SlideId(999), 0), Ok(None));

    // In layers: what does not change (the background), then the title from click 1.
    let layers = open.layers(&engine, slide(&open, 0)).expect("typeset").expect("a slide with builds").layers;
    let built = layers.iter().find(|layer| layer.element == Some(title)).expect("the title is a layer");
    assert_eq!((layers[0].element, layers[0].pictures.len()), (None, 1));
    assert_eq!((built.pictures.len(), built.margin > 0.0), (1, true));
    assert_eq!(open.layers(&engine, SlideId(999)), Ok(None));

    let slides = open.pdf(&engine, SlidesPages::Slides, &PdfChoices::default()).expect("a PDF").pdf;
    let clicks = open.pdf(&engine, SlidesPages::Clicks, &PdfChoices::default()).expect("a PDF").pdf;
    assert!(slides.starts_with(b"%PDF") && clicks.starts_with(b"%PDF"));
    assert_eq!((pages_of(&slides), pages_of(&clicks)), (1, 2), "two pages against one");
}

/// How many pages a PDF has: its objects of type `/Page`.
fn pages_of(pdf: &[u8]) -> usize {
    let page = b"/Type /Page";
    let at = |index: usize| pdf.get(index..index + page.len() + 1);
    (0..pdf.len()).filter_map(at).filter(|window| window.starts_with(page) && window[page.len()] != b's').count()
}

#[test]
fn each_pdf_holds_the_slides_of_its_output() {
    let place = folder();
    let mut open = open(place.path());
    let engine = Engine::new();
    // Four slides: everywhere, talk only, handout only, draft.
    for _ in 0..3 {
        open.select(&Selection::Slides(vec![slide(&open, 0)]));
        open.run(Command::AddSlide { layout: None }).expect("a slide");
    }
    let tags = |tags: &str| Command::ChangeSlides(SlideChange::Only(vec![tags.to_string()]));
    for (rank, only) in ["talk", "handout", "draft"].into_iter().enumerate() {
        open.select(&Selection::Slides(vec![slide(&open, rank + 1)]));
        open.run(tags(only)).expect("changed");
    }
    open.refresh(&engine);
    let pages = |open: &mut OpenPresentation, of, edition: &str| {
        let choices = PdfChoices { edition: Some(edition.to_string()), ..PdfChoices::default() };
        pages_of(&open.pdf(&engine, of, &choices).expect("a PDF").pdf)
    };
    assert_eq!(pages(&mut open, SlidesPages::Clicks, ""), 2);
    assert_eq!(pages(&mut open, SlidesPages::Slides, ""), 2);
    assert_eq!(pages(&mut open, SlidesPages::Slides, "all"), 4);
    // The talk skips the handout's slide and the draft.
    assert_eq!(open.presented(&engine, slide(&open, 2), 0), Ok(None));
    assert!(open.presented(&engine, slide(&open, 1), 0).expect("typeset").is_some());
    // An output with no slide has no PDF.
    open.select(&Selection::Slides((0..4).map(|rank| slide(&open, rank)).collect()));
    open.run(tags("draft")).expect("all drafts");
    open.refresh(&engine);
    assert!(open.pdf(&engine, SlidesPages::Slides, &PdfChoices::default()).is_err());
    assert!(open.pdf(&engine, SlidesPages::Clicks, &PdfChoices::default()).is_err());
    assert_eq!(pages(&mut open, SlidesPages::Slides, "all"), 4);
}

#[test]
fn a_copy_of_slides_has_those_of_the_edition_viewed() {
    let place = folder();
    let mut open = open(place.path());
    open.run(Command::AddSlide { layout: None }).expect("a slide");
    open.run(Command::ChangeSlides(SlideChange::Only(vec!["handout".to_string()]))).expect("changed");
    let copied = |open: &OpenPresentation, viewed| {
        let (Clipboard::Slides(slides), left) = open.copy(viewed).expect("a copy") else { panic!("slides") };
        (slides.len(), left.parts, left.is_dimmed)
    };
    let both = Selection::Slides(vec![slide(&open, 0), slide(&open, 1)]);
    open.select(&both);
    assert_eq!(copied(&open, None), (2, 0, false));
    assert_eq!(copied(&open, Some("handout")), (2, 0, false));
    assert_eq!(copied(&open, Some("talk")), (1, 1, false));
    open.select(&Selection::Slides(vec![slide(&open, 1)]));
    assert_eq!(copied(&open, Some("talk")), (1, 0, true), "nothing else is selected");
}

#[test]
fn the_source_is_the_file_and_an_edited_source_is_one_step_of_undo() {
    let place = folder();
    let mut open = open(place.path());
    let source = open.source().expect("written");
    assert_eq!(source, on_disk(place.path()));
    let first = slide(&open, 0);

    let added = format!("{source}\n[[slides]]\nsection = \"Waves\"\n");
    assert!(open.set_source(&added).expect("read"));
    assert_eq!(open.presentation().slides().len(), 2);
    assert_eq!(slide(&open, 0), first, "the slide that did not change keeps its id");
    assert!(!open.set_source(&added).expect("read"), "the same text changes nothing");
    let edited = added.replace("Waves", "Long waves");
    open.select(&Selection::Slides(vec![slide(&open, 1)]));
    let shown = open.shown().slide;
    assert!(open.set_source(&edited).expect("read"));
    assert_eq!(open.shown().slide, shown, "the slide whose source is edited stays the one shown");
    open.undo().expect("it applies");
    assert!(open.set_source("slides = [").is_err());

    assert!(open.undo().expect("it applies"));
    assert_eq!(open.source().expect("written"), source);
}

#[test]
fn what_is_selected_is_copied_as_a_clipboard_and_as_plain_text() {
    let place = folder();
    let mut open = open(place.path());
    assert!(open.copy(None).is_err(), "nothing is chosen on the slide");
    open.select(&Selection::Slides(vec![slide(&open, 0)]));
    let copied = open.copy(None).expect("a copy").0;
    assert_eq!(copied.to_plain(), "Tides");
    open.run(Command::Paste(copied)).expect("pasted");
    assert_eq!(open.presentation().slides().len(), 2);
}

#[test]
fn a_file_changed_outside_is_read_again_when_nothing_is_unsaved() {
    let place = folder();
    let mut open = open(place.path());
    assert_eq!(open.look_outside(), Outside::Nothing);
    let changed = on_disk(place.path()).replace("Tides", "Currents");
    let file = place.path().join(PRESENTATION_FILE);
    std::fs::write(&file, changed).expect("written");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&file).expect("opens").set_modified(later).expect("its time is set");
    assert_eq!(open.look_outside(), Outside::Reloaded);
    assert_eq!(open.presentation().slides()[0].title(), "Currents");
    assert!(!open.is_modified());
}

#[test]
fn a_layout_is_edited_on_its_own_page_with_the_frames_of_its_elements() {
    let place = folder();
    let mut open = open(place.path());
    open.refresh(&Engine::new());
    let layout = Container::Layout("Title and content".into());
    let shown = open.select(&Selection::elements(layout.clone(), Vec::new()));
    assert_eq!((shown.slide, shown.frames.len()), (None, 0));
    assert_eq!(open.shown_design(), Some(layout.clone()));

    // A logo put on the layout: it has a frame, and the layout's page is sent.
    let rect = Rect::new(800.0, 20.0, 100.0, 50.0);
    open.run(Command::InsertElement { what: NewElement::Shape(decker_slides::ShapeKind::Rectangle), rect: Some(rect) })
        .expect("put on the layout");
    let delta = open.refresh(&Engine::new());
    assert_eq!(delta.shown.frames.len(), 1);
    assert_eq!(delta.shown.frames[0].rect, rect);
    let page = delta.design.expect("the page of the layout");
    assert!(page.svg.starts_with("<svg"));
    assert_eq!(open.presentation().layout("Title and content").expect("the layout").elements.len(), 1);

    // A nudge moves it there; the slides' own pages stay as they are.
    open.run(Command::Nudge(decker_slides::Point { x: -10.0, y: 0.0 })).expect("nudged");
    let delta = open.refresh(&Engine::new());
    assert_eq!(delta.shown.frames[0].rect.x, 790.0);

    // Back on a slide, no page of a design is sent.
    open.select(&Selection::on(Container::Slide(slide(&open, 0))));
    assert!(open.refresh(&Engine::new()).design.is_none());
}

#[test]
fn a_new_presentation_never_replaces_one() {
    let place = folder();
    let again = create_presentation(place.path(), "Other", "Plain");
    assert!(again.is_err());
    assert!(on_disk(place.path()).contains("Tides"));
}

#[test]
fn a_size_that_cannot_be_used_is_said_until_the_file_is_saved() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("presentation.toml");
    std::fs::write(&file, "width = 0\nheight = 540\n[[slides]]\n").expect("the file");
    let (mut open, _) = OpenPresentation::open(folder.path(), "Ada").expect("open");
    assert_eq!(open.presentation().settings.size.width, 960.0);
    assert_eq!(open.presentation().put_right.len(), 1);
    // The same words from the source.
    open.set_source("width = 0\nheight = 0\n[[slides]]\n[[slides]]\n").expect("the source");
    assert_eq!(open.presentation().put_right.len(), 2);
    open.save().expect("saved");
    assert_eq!(open.presentation().put_right.len(), 0);
    assert!(std::fs::read_to_string(&file).expect("the file").contains("width = 960.0"));
}
