//! A long document on its thread: its first pages come first, a key is shown at once on the
//! pages there are, and what the window holds in the end is what typesetting from nothing gives.

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use decker_corpus::long::{Filling, Long};
use decker_doc::edit::Command;
use decker_doc::{BlockId, BlockKind, Position};
use decker_session::{
    BlankPage, Delta, EchoDelta, Event, Input, Key, OpenDocument, PageView, Request, Selection, Session,
};
use decker_text::{Inline, Text};
use decker_typeset::{EchoPage, Engine};

/// What a window holds of a document: this is what `ui/src/document/pages.ts` does.
#[derive(Default)]
struct Window {
    /// The picture of each page, when it came.
    pages: Vec<Option<String>>,
    /// How the pages are drawn that show something newer.
    patches: Vec<EchoPage>,
    /// The revision shown.
    revision: u64,
    /// How many times the document came typeset whole.
    wholes: usize,
}

impl Window {
    fn receive(&mut self, event: Event) {
        match event {
            Event::Delta(Delta { revision, page_count, pages, blank, .. }) => {
                self.merge(revision, page_count, pages, blank);
                self.patches.clear();
                self.wholes += 1;
            }
            Event::Echo(EchoDelta { revision, page_count, pages, blank, patches, .. }) => {
                self.merge(revision, page_count, pages, blank);
                assert!(patches.iter().all(|patch| self.pages[patch.index].is_some()), "their page is there");
                self.patches = patches;
            }
            Event::Pages(pages) => pages.into_iter().for_each(|page| self.pages[page.index] = Some(page.svg)),
            Event::Refused(why) => panic!("refused: {why}"),
            _ => {}
        }
    }

    fn merge(&mut self, revision: u64, count: usize, pages: Vec<PageView>, blank: Vec<BlankPage>) {
        assert!(revision >= self.revision, "nothing older over something newer");
        self.revision = revision;
        self.pages.resize(count, None);
        blank.into_iter().for_each(|page| self.pages[page.index] = None);
        pages.into_iter().for_each(|page| self.pages[page.index] = Some(page.svg));
    }
}

/// An open document of some pages, with its folder and its window.
struct Desk {
    place: tempfile::TempDir,
    session: Session,
    events: Receiver<Event>,
    window: Window,
}

impl Desk {
    fn open(filling: Filling, pages: usize) -> Desk {
        let place = tempfile::tempdir().expect("a folder");
        Long { filling, pages }.write_to(place.path()).expect("written");
        let (told, events) = channel();
        let listener = move |event| {
            let _ = told.send(event);
        };
        let (session, _) = Session::open(place.path(), "Ana", Arc::new(Engine::new()), listener).expect("opens");
        Desk { place, session, events, window: Window::default() }
    }

    /// Waits for the next pages, whole or not.
    fn next(&mut self) -> Event {
        loop {
            let event = self.events.recv_timeout(Duration::from_secs(120)).expect("the session answers");
            self.window.receive(event.clone());
            if matches!(event, Event::Delta(_) | Event::Echo(_)) {
                return event;
            }
        }
    }

    /// Waits until everything is right.
    fn settle(&mut self) {
        self.session.settle().expect("open");
        self.events.try_iter().for_each(|event| self.window.receive(event));
        assert!(self.window.patches.is_empty(), "nothing is left on the pages");
    }

    /// The paragraphs.
    fn paragraphs(&self) -> Vec<BlockId> {
        let all = self.session.ask(|open| {
            let blocks = open.document().blocks().iter();
            blocks.filter(|block| matches!(block.kind, BlockKind::Paragraph(_))).map(|block| block.id).collect()
        });
        all.expect("open")
    }

    fn input(&self, input: Input) {
        self.session.send(Request::Input(input));
    }

    fn go(&self, block: BlockId, offset: usize) {
        self.input(Input::Select(Selection::caret(Position::body(block, offset))));
    }

    /// The pages of the document as saved, typeset by a program that knows nothing of it.
    fn fresh(&self) -> Vec<Option<String>> {
        self.session.send(Request::Save);
        self.session.settle().expect("open");
        let (mut open, _) = OpenDocument::open(self.place.path(), "Ana").expect("opens");
        open.refresh(&Engine::new()).pages.into_iter().map(|page| Some(drawing(&page.svg))).collect()
    }

    /// The pages the window has.
    fn held(&self) -> Vec<Option<String>> {
        self.window.pages.iter().map(|page| page.as_deref().map(drawing)).collect()
    }
}

/// A page without the names decker gives to its references: they hold the numbers of the
/// blocks, which are given anew when a document is opened. They are not drawn.
fn drawing(svg: &str) -> String {
    let mut pieces = svg.split(" data-typst-label=\"");
    let first = pieces.next().unwrap_or_default().to_string();
    pieces.fold(first, |drawn, piece| drawn + piece.split_once('"').map_or("", |(_, rest)| rest))
}

/// How many pages: enough for a document to be a long one, with first pages of its own.
const PAGES: usize = 9;

#[test]
fn the_first_pages_come_before_the_others_are_typeset() {
    let mut desk = Desk::open(Filling::Plain, PAGES);
    let Event::Echo(first) = desk.next() else { panic!("the first pages alone") };
    assert!(!first.pages.is_empty() && first.page_count < PAGES - 3, "{} pages", first.page_count);
    // They can be typed in at once.
    let start = desk.paragraphs()[0];
    desk.go(start, 0);
    desk.input(Input::Type("Q".to_string()));
    let shown = desk.next();
    assert!(matches!(&shown, Event::Echo(echo) if echo.revision == 1 && echo.patches.len() == 1));
    let Event::Delta(whole) =
        std::iter::repeat_with(|| desk.next()).find(|event| matches!(event, Event::Delta(_))).expect("one")
    else {
        unreachable!()
    };
    assert_eq!(whole.revision, 1);
    // The first pages were right: only what was typed is sent again of them.
    assert!(whole.page_count >= PAGES - 3);
    assert!(desk.fresh() == desk.held());
}

#[test]
fn a_place_gone_to_while_a_document_opens_is_shown_before_the_whole() {
    let mut desk = Desk::open(Filling::Plain, PAGES);
    assert!(matches!(desk.next(), Event::Echo(_)), "the first pages alone");
    let last = *desk.paragraphs().last().expect("one");
    desk.go(last, 0);
    let Event::Echo(there) = desk.next() else { panic!("the pages there, before the whole") };
    assert!(!there.pages.is_empty() && there.page_count < 5, "{} pages", there.page_count);
    let caret = desk.session.ask(|open| open.shown().caret).expect("open");
    assert!(caret.is_some_and(|caret| caret.page < there.page_count));
    desk.settle();
    assert!(desk.window.pages.len() >= PAGES - 3 && desk.fresh() == desk.held());
    assert_eq!(desk.window.wholes, 1, "going elsewhere has nothing typeset again");
}

#[test]
fn a_key_is_shown_before_the_whole_is_typeset_and_the_whole_follows() {
    let mut desk = Desk::open(Filling::Thesis, PAGES);
    desk.settle();
    let paragraphs = desk.paragraphs();
    let middle = paragraphs[paragraphs.len() / 2];
    desk.go(middle, 3);
    let wholes = desk.window.wholes;
    for (letter, revision) in "depths".chars().zip(1..) {
        desk.input(Input::Type(letter.to_string()));
        // On a slow machine the whole for the letters before may come in between; for this
        // letter, the echo comes first.
        let shown = std::iter::repeat_with(|| desk.next())
            .find(|event| !matches!(event, Event::Delta(delta) if delta.revision < revision));
        let Some(Event::Echo(echo)) = shown else { panic!("an echo") };
        assert!((1..=2).contains(&echo.patches.len()) && echo.pages.len() <= 1, "one page is drawn, not the document");
    }
    desk.input(Input::Put(Text::from_inlines(vec![Inline::math("a = b")])));
    assert!(matches!(desk.next(), Event::Echo(_)));
    // Nothing is asked: the whole comes by itself.
    while !matches!(desk.next(), Event::Delta(_)) {}
    assert!(desk.window.wholes <= wholes + 7);
    assert_eq!(desk.window.revision, 7);
    assert!(desk.window.patches.is_empty() && desk.fresh() == desk.held());
}

#[test]
fn whatever_is_done_and_whenever_the_window_ends_with_the_pages_of_the_document() {
    let mut desk = Desk::open(Filling::Thesis, PAGES);
    let paragraphs = desk.paragraphs();
    let key = |key| Input::Key { key, extend: false, word: false };
    // Without waiting, then waiting for whatever comes, so that edits fall before, during and
    // after the typesetting of the whole.
    for round in 0..12 {
        desk.go(paragraphs[(round * 7) % paragraphs.len()], 5);
        match round % 6 {
            0 => desk.input(Input::Type("words ".to_string())),
            1 => desk.input(key(Key::Enter)),
            2 => (0..8).for_each(|_| desk.input(key(Key::Backspace))),
            3 => desk.session.send(Request::Undo(None)),
            4 => desk.input(Input::Put(Text::from_inlines(vec![Inline::math("x^2")]))),
            _ => desk.session.send(Request::Refresh),
        }
        if round % 2 == 1 {
            desk.next();
        }
    }
    desk.settle();
    let fresh = desk.fresh();
    let differing = fresh.iter().zip(&desk.held()).position(|(one, other)| one != other);
    assert_eq!((fresh.len(), differing), (desk.held().len(), None));
}

#[test]
fn a_change_of_the_layout_is_shown_by_the_whole_alone() {
    let mut desk = Desk::open(Filling::Plain, PAGES);
    desk.settle();
    let mut layout = desk.session.ask(|open| open.document().layout.clone()).expect("open");
    layout.page.columns = 2;
    desk.session.send(Request::Run { command: Command::SetLayout(Box::new(layout)), before: None });
    let Event::Delta(delta) = desk.next() else { panic!("the whole") };
    assert_eq!((delta.revision, delta.pages.len()), (1, delta.page_count));
}

#[test]
fn only_the_pictures_of_the_pages_looked_at_are_sent() {
    let mut desk = Desk::open(Filling::Plain, PAGES);
    desk.session.send(Request::Look { first: 0, last: 1, scale: None });
    desk.settle();
    desk.session.send(Request::ShowAll);
    desk.settle();
    let with_picture = |desk: &Desk| {
        let pages = desk.window.pages.iter().enumerate();
        pages.filter(|(_, page)| page.is_some()).map(|(index, _)| index).collect::<Vec<_>>()
    };
    assert_eq!(with_picture(&desk), [0, 1]);
    desk.session.send(Request::Look { first: 3, last: 4, scale: None });
    desk.settle();
    assert_eq!(with_picture(&desk), [0, 1, 3, 4]);
    // The page typed in is drawn, wherever the window looks.
    let paragraphs = desk.paragraphs();
    desk.go(*paragraphs.last().expect("one"), 1);
    desk.input(Input::Type("s".to_string()));
    let Event::Echo(echo) = desk.next() else { panic!("an echo") };
    assert_eq!(echo.pages.len(), echo.patches.len());
}

/// The most a key may take to be shown in a long document, in the middle of the times tried:
/// some ten times what it takes, for a machine busy with other work. Without optimization the
/// typesetter is some ten times slower.
const BUDGET: Duration = Duration::from_millis(if cfg!(debug_assertions) { 2000 } else { 200 });

#[test]
fn a_key_in_a_long_document_is_shown_within_its_budget() {
    let mut desk = Desk::open(Filling::Thesis, if cfg!(debug_assertions) { 15 } else { 60 });
    desk.settle();
    let paragraphs = desk.paragraphs();
    desk.go(paragraphs[paragraphs.len() / 2], 4);
    let mut times: Vec<Duration> = "depths of"
        .chars()
        .map(|letter| {
            let start = std::time::Instant::now();
            desk.input(Input::Type(letter.to_string()));
            desk.next();
            start.elapsed()
        })
        .collect();
    times.sort();
    println!("a key shown in {:?}, at worst {:?}", times[times.len() / 2], times.last());
    assert!(times[times.len() / 2] < BUDGET, "{times:?}");
}
