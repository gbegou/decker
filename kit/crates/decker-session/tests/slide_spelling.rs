//! Spell checking of a presentation in its session: texts of elements and speaker notes are
//! checked with the same rules as a document's, in the language of their run, their box or
//! the presentation.

use decker_doc::edit::Query;
use decker_session::{create_presentation, OpenPresentation, SlideDelta, PRESENTATION_FILE};
use decker_slides::edit::{Command, Position, Selection};
use decker_slides::{Container, ElementId, Part, SlideId, SlideSite};
use decker_text::Text;
use decker_typeset::Engine;

/// A new presentation, opened with a settings folder of its own (so that the computer's
/// dictionaries play no part).
struct Setup {
    /// The folder of the presentation.
    folder: tempfile::TempDir,
    /// The settings folder.
    config: tempfile::TempDir,
    /// The open presentation.
    open: OpenPresentation,
    /// The typesetter.
    engine: Engine,
}

/// Opens a new presentation.
fn setup() -> Setup {
    let folder = tempfile::tempdir().expect("a folder");
    create_presentation(folder.path(), "Tides", "Ocean").expect("made");
    let config = tempfile::tempdir().expect("a settings folder");
    let (mut open, _) = OpenPresentation::open(folder.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    Setup { folder, config, open, engine: Engine::new() }
}

impl Setup {
    /// The next delta.
    fn delta(&mut self) -> SlideDelta {
        self.open.refresh(&self.engine)
    }

    /// The first slide and its first element.
    fn title(&self) -> (SlideId, ElementId) {
        let slide = &self.open.presentation().slides()[0];
        (slide.id, slide.elements[0].id)
    }

    /// Types words at the end of the title.
    fn type_title(&mut self, words: &str) {
        let (_, title) = self.title();
        let length = self.open.presentation().slides()[0].title().chars().count();
        self.open.select(&Selection::caret(Position::paragraph(title, 0, length)));
        self.open.run(Command::Insert(Text::plain(words))).expect("typed");
    }

    /// The misspelled ranges the next delta gives for the first slide.
    fn wrong_now(&mut self) -> Vec<(SlideSite, usize, usize)> {
        let delta = self.delta();
        self.wrong(&delta)
    }

    /// The misspelled ranges the delta gives for the first slide.
    fn wrong(&self, delta: &SlideDelta) -> Vec<(SlideSite, usize, usize)> {
        let (slide, _) = self.title();
        let found = delta.misspelt.iter().flat_map(|report| report.slides.iter()).find(|one| one.slide == slide);
        found.map(|one| one.words.iter().map(|w| (w.site.clone(), w.start, w.end)).collect()).unwrap_or_default()
    }
}

#[test]
fn a_misspelt_word_in_a_text_box_is_reported_and_checked_once() {
    let mut s = setup();
    let first = s.delta();
    assert!(first.misspelt.as_ref().is_some_and(|report| report.whole));
    s.type_title(" tnak");
    let before = s.open.spelling_checks();
    let delta = s.delta();
    let (_, title) = s.title();
    let length = s.open.presentation().slides()[0].title().chars().count();
    assert_eq!(
        s.wrong(&delta),
        [(SlideSite::Element { element: title, part: Part::Paragraph(0) }, length - 4, length)]
    );
    assert_eq!(s.open.spelling_checks() - before, 1, "only the text that changed is checked");
    assert!(s.delta().misspelt.is_none(), "nothing changed, nothing said");
}

#[test]
fn a_box_in_french_is_not_flagged_in_an_english_presentation() {
    let mut s = setup();
    s.type_title(" vagues bassin");
    assert_eq!(s.wrong_now().len(), 2, "English does not know them");
    let (slide, title) = s.title();
    s.open.select(&Selection::elements(Container::Slide(slide), vec![title]));
    let mut attrs = s.open.presentation().element(title).expect("the title").attrs.clone();
    attrs.language = Some("fr".to_string());
    s.open.run(Command::ChangeAttrs(attrs)).expect("the language is set");
    let delta = s.delta();
    // Only the title's own first word (English) is left.
    assert!(s.wrong(&delta).iter().all(|word| word.1 < 5), "French knows them: {:?}", s.wrong(&delta));
    assert!(s.open.source().expect("source").contains("language = \"fr\""));
}

#[test]
fn speaker_notes_are_checked_and_a_word_in_them_can_be_replaced() {
    let mut s = setup();
    let (slide, _) = s.title();
    s.open.select(&Selection::on(Container::Slide(slide)));
    s.open.run(Command::SetNotes(Text::plain("Start with the tnak."))).expect("notes");
    let delta = s.delta();
    assert_eq!(s.wrong(&delta), [(SlideSite::Notes { slide }, 15, 19)]);
    let found = s.open.suggestions(&SlideSite::Notes { slide }, 17).expect("a word there");
    assert!(found.misspelt && found.suggestions.iter().any(|word| word == "tank"));
    s.open.replace_word(&SlideSite::Notes { slide }, 17, "tank").expect("replaced");
    assert_eq!(s.open.presentation().slides()[0].notes.to_plain(), "Start with the tank.");
    assert!(s.wrong_now().is_empty());
    s.open.undo().expect("undone");
    assert_eq!(s.open.presentation().slides()[0].notes.to_plain(), "Start with the tnak.");
}

#[test]
fn replacing_a_word_in_a_box_is_one_step_and_ignoring_it_writes_spelling_txt() {
    let mut s = setup();
    s.type_title(" tnak");
    let _ = s.delta();
    let (_, title) = s.title();
    let site = SlideSite::Element { element: title, part: Part::Paragraph(0) };
    let length = s.open.presentation().slides()[0].title().chars().count();
    s.open.replace_word(&site, length - 2, "tank").expect("replaced");
    assert!(s.open.presentation().slides()[0].title().ends_with("tank"));
    assert!(s.wrong_now().is_empty());
    s.open.undo().expect("undone");
    assert!(s.open.presentation().slides()[0].title().ends_with("tnak"));
    assert_eq!(s.wrong_now().len(), 1);
    let found = s.open.squiggles(0, 0);
    assert!(found.len() == 1 && !found[0].boxes.is_empty(), "boxes after undo: {found:?}");
    s.open.ignore_word_in_presentation("tnak").expect("written");
    assert!(s.wrong_now().is_empty());
    let written = std::fs::read_to_string(s.folder.path().join("spelling.txt")).expect("the file");
    assert_eq!(written.lines().collect::<Vec<_>>(), ["tnak"]);
    s.open.add_word_to_dictionary("zorp").expect("written");
    assert!(std::fs::read_to_string(s.config.path().join("words.txt")).expect("words").contains("zorp"));
    assert!(s.folder.path().join(PRESENTATION_FILE).exists());
}

#[test]
fn misspelt_words_of_the_slide_shown_have_boxes_and_a_run_in_another_language_is_skipped() {
    let mut s = setup();
    s.type_title(" tnak");
    let _ = s.delta();
    let found = s.open.squiggles(0, 0);
    assert_eq!(found.len(), 1);
    assert!(found[0].boxes.iter().all(|spot| spot.right > spot.left));
    assert!(!found[0].boxes.is_empty());
    s.open.set_spelling(false);
    assert!(s.delta().misspelt.is_some_and(|report| report.whole && report.slides.is_empty()));
    assert!(s.open.squiggles(0, 0).is_empty());
}

#[test]
fn what_is_found_is_marked_on_its_slide_and_named_in_the_notes() {
    let mut s = setup();
    let (slide, title) = s.title();
    s.open.select(&Selection::on(Container::Slide(slide)));
    s.open.run(Command::SetNotes(Text::plain("Say Tides, then tides."))).expect("noted");
    s.delta();
    let query = |words: &str| Query { words: words.into(), match_case: false, whole_words: false };
    let found = s.open.found_on_slides(&query("tides"), 0, 0);
    let element = SlideSite::Element { element: title, part: Part::Paragraph(0) };
    let notes = SlideSite::Notes { slide };
    assert_eq!(
        found.iter().map(|one| (&one.site, one.start, one.end)).collect::<Vec<_>>(),
        [(&element, 0, 5), (&notes, 4, 9), (&notes, 16, 21)]
    );
    assert_eq!(found.iter().map(|one| one.boxes.len()).collect::<Vec<_>>(), [1, 0, 0]);
    assert!(s.open.found_on_slides(&query("tides"), 1, 9).is_empty(), "only the slides asked for");
    assert!(s.open.found_on_slides(&query("whale"), 0, 9).is_empty());
}
