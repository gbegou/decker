//! A program that waits for the pages of a long presentation while they are being typeset.
//!
//! It is alone in its file: the runs of Typst are counted for the whole program.

use std::sync::mpsc::channel;
use std::sync::Arc;

use decker_session::{Event, SlideSession};
use decker_typeset::{timings, Engine};

#[test]
fn the_run_that_is_going_on_is_waited_for_and_not_made_twice() {
    let place = tempfile::tempdir().expect("a folder");
    // In a language nobody has a dictionary of: one that comes has the slide shown typeset again.
    let talk = decker_corpus::talk::presentation(60);
    decker_corpus::talk::write_to(60, place.path()).expect("written");
    std::fs::write(place.path().join("presentation.toml"), format!("language = \"eo\"\n{talk}")).expect("written");
    let engine = Arc::new(Engine::new());
    let (told, events) = channel();
    let listener = move |event| {
        let _ = told.send(event);
    };
    let (session, _) = SlideSession::open(place.path(), "Ana", Arc::clone(&engine), listener).expect("opens");
    // The slide shown is there: a moment later the whole is typeset, on another thread, which holds the engine.
    assert!(events.iter().any(|event| matches!(event, Event::SlideDelta(_))));
    let holders = Arc::strong_count(&engine);
    while Arc::strong_count(&engine) == holders {
        std::thread::yield_now();
    }
    let settled = session.settle().expect("open");
    assert_eq!(settled.page_count, 60);
    drop(session);
    // Every thread that typesets holds the engine: none is at work any more.
    while Arc::strong_count(&engine) > 1 {
        std::thread::yield_now();
    }
    // The whole is laid out twice, until its numbers are right; made here too, it would be four or five.
    assert_eq!(timings().runs, 3, "the slide shown, then the whole");
}
