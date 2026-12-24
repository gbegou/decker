//! What is slow does not keep the first pages and the first keys of a document waiting.
//!
//! The dictionary here is a "named pipe": a file that keeps whoever reads it waiting until
//! somebody writes in it. The test so decides how long the dictionary takes, and no clock is
//! needed to tell whether the pages wait for it. (Unix systems only: Windows has no such files.)
#![cfg(unix)]

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use decker_session::{Delta, Event, Input, Request, Selection, Session, DOCUMENT_FILE};
use decker_typeset::Engine;

/// Waits for the next pages the session sends.
fn next_delta(events: &Receiver<Event>) -> Delta {
    loop {
        if let Event::Delta(delta) = events.recv_timeout(Duration::from_secs(60)).expect("the session answers") {
            return delta;
        }
    }
}

#[test]
fn the_first_pages_and_keys_do_not_wait_for_the_dictionary() {
    let config = tempfile::tempdir().expect("a folder");
    let dictionaries = config.path().join("dictionaries");
    std::fs::create_dir(&dictionaries).expect("a folder");
    std::fs::write(dictionaries.join("en_US.aff"), "SET UTF-8\n").expect("written");
    let words = dictionaries.join("en_US.dic");
    let made = std::process::Command::new("mkfifo").arg(&words).status().expect("mkfifo runs");
    assert!(made.success());

    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), "Some wrods.\n").expect("written");
    let (told, events) = channel();
    let listener = move |event| {
        let _ = told.send(event);
    };
    let (session, _) = Session::open(place.path(), "Ana", Arc::new(Engine::new()), listener).expect("opens");
    let folder = config.path().to_path_buf();
    session.change(move |open| (open.use_settings_folder(Some(folder)), None));
    session.send(Request::ShowAll);

    // Nobody has written in the pipe: the dictionary is not there, the pages are.
    assert_eq!(next_delta(&events).page_count, 1);
    let block = session.ask(|open| open.document().blocks()[0].id).expect("an answer");
    let caret = decker_doc::Position { block, part: decker_doc::Part::Body, offset: 0 };
    session.send(Request::Input(Input::Select(Selection::Text { anchor: caret.clone(), focus: caret })));
    session.send(Request::Input(Input::Type("Ici ".to_string())));
    while next_delta(&events).revision != 1 {}

    // The dictionary comes: the misspelled words are told, though nothing was typed.
    std::fs::write(&words, "2\nsome\nici\n").expect("written");
    let told = loop {
        if let Some(told) = next_delta(&events).misspelt.filter(|told| !told.blocks.is_empty()) {
            break told;
        }
    };
    let word = &told.blocks[0].words[0];
    assert_eq!((told.blocks.len(), word.start, word.end), (1, 9, 14), "{told:?}");
}
