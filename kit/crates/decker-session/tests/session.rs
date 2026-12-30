//! A session on its thread: requests in, events out.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use decker_doc::edit::Command;
use decker_doc::{Part, Position};
use decker_session::{Delta, Event, Input, Key, Request, Selection, Session, Shown, DOCUMENT_FILE};
use decker_text::Text;
use decker_typeset::Engine;

use crate::news::News;

/// A session on a document with this text, and the events it sends. The folder is
/// removed when the first value is dropped.
fn session(text: &str) -> (tempfile::TempDir, Session, Receiver<Event>) {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    let (events, received) = channel();
    let news = News::default();
    let listener = move |event| {
        if !news.is_told_by(&event) {
            return;
        }
        // The test may have stopped listening: nothing to do then.
        let _ = events.send(event);
    };
    let (session, recovery) = Session::open(place.path(), "Ana", Arc::new(Engine::new()), listener).expect("it opens");
    assert_eq!(recovery, None);
    (place, session, received)
}

/// Waits for the next delta, and gives the events that came before it, but for what
/// is shown of the selection (it follows every delta).
fn until_delta(received: &Receiver<Event>) -> (Vec<Event>, Delta) {
    let mut before = Vec::new();
    loop {
        match received.recv_timeout(Duration::from_secs(60)).expect("the session answers") {
            Event::Delta(delta) => return (before, delta),
            Event::Shown(_) => {}
            other => before.push(other),
        }
    }
}

/// Waits for what is shown of the selection.
fn until_shown(received: &Receiver<Event>) -> Shown {
    loop {
        if let Event::Shown(shown) = received.recv_timeout(Duration::from_secs(60)).expect("the session answers") {
            return *shown;
        }
    }
}

/// The request that types words at an offset of a block.
fn typing(block: decker_doc::BlockId, at: usize, words: &str) -> Request {
    let at = Position::body(block, at);
    Request::Run { command: Command::Insert { at: at.clone(), text: Text::plain(words) }, before: Some(at) }
}

/// Keeps the session's thread busy until the sender given back is used or dropped, so
/// that the requests sent meanwhile wait in its queue and are all there when it looks.
/// Sending them one after another is not enough: on a busy machine the thread can take
/// the first and typeset before the test has sent the second.
fn hold(session: &Session) -> Sender<()> {
    let (release, released) = channel::<()>();
    session.send(Request::Ask(Box::new(move |_| {
        // Ends when the test sends or drops the sender.
        let _ = released.recv();
    })));
    release
}

#[test]
fn a_session_shows_the_document_then_what_each_edit_changed() {
    let (place, session, received) = session("Deep water.\n");
    let (_, first) = until_delta(&received);
    assert_eq!((first.revision, first.pages.len(), first.modified), (0, 1, false));

    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    session.send(typing(block, 4, " cold"));
    let (before, delta) = until_delta(&received);
    assert!(matches!(&before[..], [Event::Done(done)] if done.caret == Some(Position::body(block, 9))));
    assert_eq!((delta.revision, delta.pages.len(), delta.counts.words, delta.modified), (1, 1, 3, true));

    session.send(Request::Save);
    let (before, delta) = until_delta(&received);
    assert_eq!((before, delta.modified, delta.pages.len()), (vec![Event::Saved], false, 0));
    let saved = std::fs::read_to_string(place.path().join(DOCUMENT_FILE)).expect("the file is there");
    assert_eq!(saved, "Deep cold water.\n");
}

#[test]
fn keys_pressed_while_the_session_is_busy_are_typeset_together() {
    let (_place, session, received) = session("\n");
    let kind = Box::new(decker_doc::BlockKind::Paragraph(decker_doc::Paragraph::default()));
    session.send(Request::Run {
        command: Command::InsertBlock { after: None, kind, continues: false, deeper: None },
        before: None,
    });
    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    // Sent while the session is busy: they wait for it together.
    let release = hold(&session);
    for (at, letter) in "waves".chars().enumerate() {
        session.send(typing(block, at, &letter.to_string()));
    }
    drop(release);
    // An answer to a question comes after the requests sent before it.
    let words = session.ask(move |open| open.document().text(block, &Part::Body).map(Text::to_plain));
    assert_eq!(words.flatten().as_deref(), Some("waves"));

    let mut deltas = Vec::new();
    while deltas.last().is_none_or(|delta: &Delta| delta.revision < 6) {
        deltas.push(until_delta(&received).1);
    }
    assert!(deltas.len() < 7, "fewer runs than changes: {}", deltas.len());
    assert_eq!(deltas.last().map(|delta| delta.undo.clone()), Some(Some("Typing".to_string())));
}

/// Types words, moves the caret to the end of the line and types more, faster than the pages follow; gives the text.
fn typed_then_moved(there: impl FnOnce(&Session) -> Input) -> String {
    let (_place, session, received) = session("Tides\n");
    until_delta(&received);
    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    let end = Position::body(block, 5);
    session.send(Request::Input(Input::Select(Selection::Text { anchor: end.clone(), focus: end })));
    let there = there(&session);
    let release = hold(&session);
    session.send(Request::Input(Input::Type(" and waves".into())));
    session.send(Request::Input(there));
    session.send(Request::Input(Input::Type(" and wind".into())));
    drop(release);
    let text = session.ask(move |open| open.document().text(block, &Part::Body).map(Text::to_plain));
    text.flatten().expect("the paragraph is there")
}

#[test]
fn a_click_after_the_words_just_typed_puts_the_caret_after_them() {
    // The first line, far on its right.
    let click = |session: &Session| {
        let line = session.ask(|open| {
            let geometry = open.view().geometry().expect("the page is typeset");
            geometry.caret(&Position::body(open.document().blocks()[0].id, 0)).expect("the first letter is drawn")
        });
        let line = line.expect("the session answers");
        Input::Click { page: 0, x: 400.0, y: f64::midpoint(line.top, line.bottom), extend: false, count: 1 }
    };
    assert_eq!(typed_then_moved(click), "Tides and waves and wind");
}

#[test]
fn end_after_the_words_just_typed_goes_after_them() {
    let end = Input::Key { key: Key::LineEnd, extend: false, word: false };
    assert_eq!(typed_then_moved(|_| end), "Tides and waves and wind");
}

#[test]
fn a_command_that_does_not_apply_is_refused_and_changes_nothing() {
    let (_place, session, received) = session("Deep water.\n");
    until_delta(&received);
    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    session.send(typing(block, 400, "x"));
    session.send(Request::Undo(None));
    session.send(Request::ShowAll);
    let (before, delta) = until_delta(&received);
    assert!(matches!(&before[..], [Event::Refused(_)]), "{before:?}");
    assert_eq!((delta.revision, delta.pages.len()), (0, 1), "every page again, as asked");
}

#[test]
fn closing_with_unsaved_work_leaves_a_recovery_copy() {
    let (place, session, received) = session("Saved.\n");
    until_delta(&received);
    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    session.send(typing(block, 6, " Not saved."));
    session.close();

    let (events, _received) = channel();
    let listener = move |event| {
        let _ = events.send(event);
    };
    let (_again, recovery) = Session::open(place.path(), "Ana", Arc::new(Engine::new()), listener).expect("it opens");
    assert_eq!(recovery.as_deref(), Some("Saved.\nNot saved.\n"));
}

#[test]
fn keys_sent_to_a_session_move_the_caret_and_edit_and_the_caret_is_shown() {
    let (_place, session, received) = session("Deep water.\n");
    until_delta(&received);
    assert_eq!(until_shown(&received).caret, None, "nothing is selected at first");

    let block = session.ask(|open| open.document().blocks()[0].id).expect("the session answers");
    // What was selected before is shown again when the dictionaries come, at any moment.
    let caret_at = |offset| loop {
        let shown = until_shown(&received);
        if shown.selection == Selection::caret(Position::body(block, offset)) {
            break shown.caret.expect("the caret is on the page");
        }
    };
    session.send(Request::Input(Input::Select(Selection::caret(Position::body(block, 4)))));
    let before = caret_at(4);

    // An arrow moves the caret: no pages are sent, only where the caret is.
    session.send(Request::Input(Input::Key { key: Key::Right, extend: false, word: false }));
    let after = caret_at(5);
    assert!(after.x > before.x);

    // Typing changes the document: pages, then the caret on them.
    session.send(Request::Input(Input::Type("!".into())));
    while until_delta(&received).1.revision < 1 {}
    assert!(caret_at(6).x > after.x);
}
