//! A program that waits for the pages of a long document while they are being typeset.
//!
//! It is alone in its file: the runs of Typst are counted for the whole program.

use std::sync::mpsc::channel;
use std::sync::Arc;

use decker_corpus::long::{Filling, Long};
use decker_session::{Event, Session};
use decker_typeset::{timings, Engine};

#[test]
fn the_run_that_is_going_on_is_waited_for_and_not_made_twice() {
    let place = tempfile::tempdir().expect("a folder");
    Long { filling: Filling::Plain, pages: 30 }.write_to(place.path()).expect("written");
    let engine = Arc::new(Engine::new());
    let (told, events) = channel();
    let listener = move |event| {
        let _ = told.send(event);
    };
    let (session, _) = Session::open(place.path(), "Ana", Arc::clone(&engine), listener).expect("opens");
    // The first pages are there: the whole is being typeset, on another thread.
    assert!(events.iter().any(|event| matches!(event, Event::Echo(_))));
    let settled = session.settle().expect("open");
    assert!(settled.page_count > 20, "{} pages", settled.page_count);
    session.close();
    // Every thread that typesets holds the engine: none is at work any more.
    while Arc::strong_count(&engine) > 1 {
        std::thread::yield_now();
    }
    assert_eq!(timings().runs, 2, "the first pages, then the whole");
}
