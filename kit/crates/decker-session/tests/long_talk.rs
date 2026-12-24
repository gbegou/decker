//! A long talk on its thread: the slide being edited is shown first, alone, then the whole
//! presentation settles, on the pages it would have if it had just been opened.

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_session::{Event, OpenPresentation, SlideDelta, SlideInput, SlideRequest, SlideSession};
use decker_slides::edit::{Command, Position, Selection};
use decker_slides::{Container, Presentation, SlideId};
use decker_typeset::Engine;

/// How many slides the talk has.
const SLIDES: usize = 40;

/// The most a letter may take to be shown, in the middle of the times tried: several times
/// what it takes, for a machine busy with other work.
const BUDGET: Duration = Duration::from_millis(if cfg!(debug_assertions) { 1500 } else { 150 });

/// A session on a long talk, and the pages its window has.
struct Desk {
    /// The folder, removed when the test ends.
    folder: tempfile::TempDir,
    /// The session.
    session: SlideSession,
    /// What it says.
    events: Receiver<Event>,
    /// The page of each slide, as the window has it.
    pages: BTreeMap<SlideId, String>,
    /// The order of the slides, as the window has it.
    slides: Vec<SlideId>,
}

impl Desk {
    /// Opens a talk.
    fn open() -> Desk {
        let folder = tempfile::tempdir().expect("a folder");
        decker_corpus::talk::write_to(SLIDES, folder.path()).expect("written");
        let (says, events) = channel();
        let listener = move |event| {
            // The test may have stopped listening.
            let _ = says.send(event);
        };
        let (session, _) =
            SlideSession::open(folder.path(), "Ana", Arc::new(Engine::new()), listener).expect("it opens");
        Desk { folder, session, events, pages: BTreeMap::new(), slides: Vec::new() }
    }

    /// Does with a delta what a window does.
    fn receive(&mut self, delta: &SlideDelta) {
        self.slides.clone_from(&delta.slides);
        self.pages.retain(|slide, _| delta.slides.contains(slide));
        for one in &delta.pages {
            if delta.slides.contains(&one.slide) {
                self.pages.insert(one.slide, one.page.svg.clone());
            }
        }
    }

    /// Waits for the next delta that brings a page.
    fn next(&mut self) -> SlideDelta {
        loop {
            if let Event::SlideDelta(delta) = self.events.recv_timeout(Duration::from_secs(120)).expect("an answer") {
                self.receive(&delta);
                if !delta.pages.is_empty() {
                    return *delta;
                }
            }
        }
    }

    /// Waits until everything is settled.
    fn settle(&mut self) {
        self.session.settle().expect("open");
        while let Ok(event) = self.events.try_recv() {
            if let Event::SlideDelta(delta) = event {
                self.receive(&delta);
            }
        }
    }

    /// Puts the caret in the text of a slide, by its rank.
    fn go(&self, rank: usize) -> SlideId {
        let of = move |open: &mut OpenPresentation| {
            let slide = &open.presentation().slides()[rank];
            (slide.id, slide.elements[1].id)
        };
        let (slide, text) = self.session.ask(of).expect("open");
        self.session.send(SlideRequest::Select(Selection::caret(Position::paragraph(text, 0, 4))));
        slide
    }

    /// Types a letter.
    fn letter(&self, letter: char) {
        self.session.send(SlideRequest::Input(SlideInput::Type(letter.to_string())));
    }

    /// The window has the pages of the talk as it is now, drawn by an engine that never saw it.
    fn check(&mut self) {
        self.settle();
        let presentation: Presentation = self.session.ask(|open| open.presentation().clone()).expect("open");
        let files = decker_typeset::Files::folder(self.folder.path());
        let fresh = decker_typeset::slides::typeset(&Engine::new(), &presentation, &files, &Default::default());
        let fresh = fresh.expect("typeset");
        assert_eq!(self.slides.len(), fresh.compiled.page_count());
        for (index, slide) in self.slides.iter().enumerate() {
            let there = self.pages.get(slide).unwrap_or_else(|| panic!("slide {index} has no page"));
            let right = fresh.compiled.svg(index).expect("drawn");
            assert!(drawing(there) == drawing(&right), "slide {index} is not as it should be");
        }
    }
}

/// A picture without the labels that number the texts of the whole presentation, which nothing
/// shows.
fn drawing(svg: &str) -> String {
    let mut parts = svg.split(" data-typst-label=\"");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |all, part| all + part.split_once('"').map_or("", |(_, rest)| rest))
}

#[test]
fn the_slide_shown_comes_first_and_the_talk_settles_as_if_just_opened() {
    let mut desk = Desk::open();
    let first = desk.next();
    assert_eq!((first.pages.len(), first.slides.len()), (1, SLIDES), "the first slide, before the others");
    assert_eq!(first.pages[0].slide, first.slides[0]);
    desk.check();

    // A letter: its slide alone, with the caret, at the rank it has.
    let slide = desk.go(20);
    desk.letter('x');
    let delta = desk.next();
    assert_eq!(delta.pages.iter().map(|page| page.slide).collect::<Vec<_>>(), [slide]);
    assert_eq!(delta.pages[0].page.index, 20);
    assert!(delta.shown.text.expect("in the text").caret.is_some());
    desk.check();

    // A slide more: it comes first, then the count changes on all.
    desk.session.send(SlideRequest::Run(Command::AddSlide { layout: Some("Title and content".into()) }));
    let delta = desk.next();
    assert_eq!((delta.pages.len(), delta.slides.len()), (1, SLIDES + 1));
    assert_eq!(delta.pages[0].slide, delta.slides[21]);
    desk.check();
}

#[test]
fn whatever_is_done_before_the_whole_comes_it_ends_right() {
    let mut desk = Desk::open();
    desk.next();
    // Slides are typed in, deleted, brought back, one after another, while the whole is on its
    // way: each round stops at another moment of it.
    for (rank, pause) in [(3, 0), (12, 120), (30, 260), (7, 300), (25, 420)] {
        let slide = desk.go(rank);
        desk.letter('a');
        std::thread::sleep(Duration::from_millis(pause));
        desk.session.send(SlideRequest::Select(Selection::Slides(vec![slide])));
        desk.session.send(SlideRequest::Run(Command::Delete));
        std::thread::sleep(Duration::from_millis(pause));
        desk.session.send(SlideRequest::Undo);
        desk.go(rank + 1);
        desk.letter('b');
        std::thread::sleep(Duration::from_millis(pause));
    }
    desk.session.send(SlideRequest::ShowAll);
    std::thread::sleep(Duration::from_millis(100));
    desk.letter('c');
    desk.check();
}

#[test]
fn a_slide_that_cites_waits_for_the_whole_and_blocks_nothing() {
    let mut desk = Desk::open();
    std::fs::write(desk.folder.path().join("works.bib"), "@book{sea, title = {Sea}, author = {Ana Moreau}}").unwrap();
    let file = desk.folder.path().join("presentation.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replacen("width = 960.0", "bibliography = [\"works.bib\"]\nwidth = 960.0", 1);
    std::fs::write(&file, text.replacen("$c = sqrt(g h)$", "[@sea]", 2)).unwrap();
    desk.session.send(SlideRequest::Reload);
    desk.settle();
    let cites = desk.session.ask(|open| {
        let slide = open.presentation().slides()[1].id;
        decker_typeset::slides::stands_alone(open.presentation(), slide, &Default::default())
    });
    assert_eq!(cites, Some(false));
    let slide = desk.go(1);
    desk.letter('x');
    // The session answers while the whole is typeset.
    assert!(desk.session.ask(|open| open.is_modified()).expect("open"));
    assert!(desk.next().pages.iter().any(|page| page.slide == slide));
    desk.settle();
}

#[test]
fn a_talk_starts_with_the_layers_of_one_slide() {
    let mut desk = Desk::open();
    desk.settle();
    let engine = Engine::new();
    // The same layers and pages, whether the others were typeset or not.
    let (one, page, elsewhere) = desk
        .session
        .ask(move |open| {
            let slide = open.presentation().slides()[9].id;
            let one = open.layers(&engine, slide).expect("typeset").expect("it has builds");
            let page = open.presented(&engine, slide, 1).expect("typeset").expect("in the talk");
            let none = open.presented(&engine, SlideId(999_999), 0).expect("typeset");
            (one, page, none)
        })
        .expect("open");
    assert!(one.layers.iter().any(|layer| layer.element.is_some()), "{}", one.layers.len());
    assert!(page.page.svg.contains("<svg") && elsewhere.is_none());
}

#[test]
fn a_letter_in_a_long_talk_is_shown_within_its_budget() {
    let mut desk = Desk::open();
    desk.settle();
    desk.go(SLIDES / 2);
    let mut times: Vec<Duration> = Vec::new();
    for letter in "depths of".chars() {
        let start = Instant::now();
        desk.letter(letter);
        desk.next();
        times.push(start.elapsed());
    }
    times.sort();
    println!("a letter shown in {:?}, at worst {:?}", times[times.len() / 2], times.last());
    assert!(times[times.len() / 2] < BUDGET, "{times:?}");
}

#[test]
fn choosing_another_slide_typesets_nothing() {
    let mut desk = Desk::open();
    desk.settle();
    let slide = desk.session.ask(|open| open.presentation().slides()[33].id).expect("open");
    desk.session.send(SlideRequest::Select(Selection::on(Container::Slide(slide))));
    let shown = loop {
        match desk.events.recv_timeout(Duration::from_secs(60)).expect("an answer") {
            Event::SlideShown(shown) => break shown,
            // A dictionary that came: misspelled words, no page.
            Event::SlideDelta(delta) => assert!(delta.pages.is_empty()),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(shown.slide, Some(slide));
    assert!(desk.session.ask(|_| ()).is_some());
    let pages = |event: &Event| matches!(event, Event::SlideDelta(delta) if !delta.pages.is_empty());
    assert!(!desk.events.try_iter().any(|event| pages(&event)));
}
