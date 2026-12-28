//! A presentation on its thread: requests in, events out.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use decker_session::{create_presentation, Event, SlideDelta, SlideRequest, SlideSession, PRESENTATION_FILE};
use decker_slides::edit::{Command, NewElement, Position, Selection};
use decker_text::Text;
use decker_typeset::Engine;

use crate::news::News;

/// A session on a new presentation, and the events it sends. The folder is removed
/// when the first value is dropped.
fn session() -> (tempfile::TempDir, SlideSession, Receiver<Event>) {
    let place = tempfile::tempdir().expect("a folder to write in");
    create_presentation(place.path(), "Tides", "Ocean").expect("made");
    let (events, received) = channel();
    let news = News::default();
    let listener = move |event| {
        if !news.is_told_by(&event) {
            return;
        }
        // The test may have stopped listening: nothing to do then.
        let _ = events.send(event);
    };
    let (session, recovery) =
        SlideSession::open(place.path(), "Ana", Arc::new(Engine::new()), listener).expect("it opens");
    assert_eq!(recovery, None);
    (place, session, received)
}

/// Waits for the next delta, and gives the events that came before it.
fn until_delta(received: &Receiver<Event>) -> (Vec<Event>, SlideDelta) {
    let mut before = Vec::new();
    loop {
        match received.recv_timeout(Duration::from_secs(60)).expect("the session answers") {
            Event::SlideDelta(delta) => return (before, *delta),
            other => before.push(other),
        }
    }
}

/// Keeps the session's thread busy until the sender given back is used or dropped, so
/// that the requests sent meanwhile wait in its queue and are all there when it looks.
/// Sending them one after another is not enough: on a busy machine the thread can take
/// the first and typeset before the test has sent the second.
fn hold(session: &SlideSession) -> Sender<()> {
    let (release, released) = channel::<()>();
    session.send(SlideRequest::Ask(Box::new(move |_| {
        // Ends when the test sends or drops the sender.
        let _ = released.recv();
    })));
    release
}

#[test]
fn a_new_element_has_its_place_before_its_page_is_drawn() {
    let (_place, session, received) = session();
    until_delta(&received);
    let what = NewElement::Typst { source: "#circle()".into() };
    session.send(SlideRequest::Run(Command::InsertElement { what, rect: None }));
    let (before, _) = until_delta(&received);
    let Some(Event::SlideShown(shown)) = before.last() else { panic!("{before:?}") };
    let Selection::Elements { elements, .. } = &shown.selection else { panic!("{:?}", shown.selection) };
    assert!(shown.frames.iter().any(|frame| elements.contains(&frame.element)), "{shown:?}");
}

#[test]
fn a_session_shows_the_slides_then_what_each_change_did() {
    let (place, session, received) = session();
    let (_, first) = until_delta(&received);
    assert_eq!((first.revision, first.pages.len(), first.modified), (0, 1, false));
    let slide = first.slides[0];

    // Selecting is answered at once with what to draw of it.
    let title = session.ask(|open| open.presentation().slides()[0].elements[0].id).expect("answered");
    session.send(SlideRequest::Select(Selection::caret(Position::paragraph(title, 0, 5))));
    match received.recv_timeout(Duration::from_secs(60)).expect("the session answers") {
        Event::SlideShown(shown) => assert_eq!(shown.slide, Some(slide)),
        other => panic!("{other:?}"),
    }

    // Three letters waiting together are typeset once.
    let release = hold(&session);
    for letter in ["!", "!", "!"] {
        session.send(SlideRequest::Run(Command::Insert(Text::plain(letter))));
    }
    drop(release);
    let (_, delta) = until_delta(&received);
    assert_eq!((delta.revision, delta.pages.len(), delta.undo.as_deref()), (3, 1, Some("Typing")));

    session.send(SlideRequest::Undo);
    let (_, delta) = until_delta(&received);
    assert_eq!(delta.redo.as_deref(), Some("Typing"));
    session.send(SlideRequest::Redo);
    until_delta(&received);

    // A command that does not apply is refused, with why.
    session.send(SlideRequest::Run(Command::Ungroup));
    session.send(SlideRequest::Save);
    let (before, delta) = until_delta(&received);
    assert!(matches!(before[0], Event::Refused(_)), "{before:?}");
    assert!(before.contains(&Event::Saved));
    assert!(!delta.modified);
    let saved = std::fs::read_to_string(place.path().join(PRESENTATION_FILE)).expect("the file");
    assert!(saved.contains("Tides!!!"), "{saved}");

    // A window that opens later asks for every page.
    session.send(SlideRequest::ShowAll);
    assert_eq!(until_delta(&received).1.pages.len(), 1);
}
