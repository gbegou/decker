//! Several at work on one document at once: two windows, or a person and an assistant.
//!
//! The session takes the requests one after the other; what is checked is that nothing typed is
//! lost or put in the middle of what the other wrote, whatever the order they come in, and that
//! no one waits for ever.

use crate::place;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// How many times each types.
const TIMES: usize = 40;

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// A host that threads share, and its pushes as JSON.
fn host() -> (Arc<Host>, Receiver<Value>) {
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());
    (Arc::new(host), received)
}

/// The number of the last revision typeset, once no page is waited for.
fn settled(host: &Host, session: u64) -> u64 {
    call(host, "Settle", json!({"session": session}))["value"]["revision"].as_u64().expect("a revision")
}

#[test]
fn two_windows_that_write_at_once_lose_nothing_and_one_can_undo() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("document.md"), "First.\n\nSecond.\n").expect("written");
    let (host, received) = host();
    let opened = call(&host, "Open", json!({"path": place.path(), "author": "Ana"}));
    let session = opened["value"]["session"].as_u64().expect("a session");
    let blocks = call(&host, "Blocks", json!({"session": session}));
    let ids: Vec<u64> =
        blocks["value"]["blocks"].as_array().expect("blocks").iter().filter_map(|one| one["id"].as_u64()).collect();
    assert_eq!(ids.len(), 2, "{blocks}");

    let started = Instant::now();
    // Each window writes in its own paragraph; a third asks questions all the while.
    let writers: Vec<_> = ids
        .iter()
        .zip(["a", "b"])
        .map(|(id, letter)| {
            let (host, id) = (Arc::clone(&host), *id);
            std::thread::spawn(move || {
                for _ in 0..TIMES {
                    let at = json!({"block": id, "part": {"type": "Body"}, "offset": 0});
                    let text = decker_text::Text::plain(letter);
                    let command = json!({"type": "Insert", "value": {"at": at, "text": text}});
                    let reply = call(&host, "Run", json!({"session": session, "command": command, "before": null}));
                    assert_eq!(reply["type"], "Done", "{reply}");
                }
            })
        })
        .collect();
    let reader = {
        let host = Arc::clone(&host);
        std::thread::spawn(move || {
            for _ in 0..TIMES {
                assert_eq!(call(&host, "Outline", json!({"session": session}))["type"], "Outline");
                assert_ne!(call(&host, "Source", json!({"session": session}))["type"], "Failed");
            }
        })
    };
    for thread in writers.into_iter().chain([reader]) {
        thread.join().expect("no window fails");
    }
    assert_eq!(settled(&host, session), 2 * TIMES as u64);
    let source = call(&host, "Source", json!({"session": session}))["value"].as_str().expect("text").to_string();
    assert_eq!(source, format!("{}First.\n\n{}Second.\n", "a".repeat(TIMES), "b".repeat(TIMES)));
    assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());

    // Everything can be taken back, and the pages that came last are those of the text as it is.
    let mut steps = 0;
    while call(&host, "Source", json!({"session": session}))["value"] != "First.\n\nSecond.\n" {
        call(&host, "Input", json!({"session": session, "input": {"type": "Undo"}}));
        steps += 1;
        assert!(steps <= 2 * TIMES, "the undo does not come back to the start");
    }
    let last = settled(&host, session);
    let mut newest = 0;
    while let Ok(push) = received.try_recv() {
        if push["event"]["type"] == "Delta" {
            let revision = push["event"]["value"]["revision"].as_u64().expect("a revision");
            assert!(revision >= newest, "pages of an older text came after newer ones");
            newest = revision;
        }
    }
    assert_eq!(newest, last);
}

#[test]
fn a_step_of_an_assistant_that_fails_takes_back_its_own_and_not_what_the_person_typed_before() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("document.md"), "Mine.\n").expect("written");
    let (host, _received) = host();
    let session = call(&host, "Open", json!({"path": place.path(), "author": "Ana"}))["value"]["session"].clone();
    let insert = |markdown: &str| {
        call(&host, "InsertMarkdown", json!({"session": session, "after": null, "markdown": markdown}))
    };
    assert_ne!(insert("Typed before.")["type"], "Failed");
    call(&host, "BeginStep", json!({"session": session, "name": "An assistant"}));
    assert_ne!(insert("Of the assistant.")["type"], "Failed");
    call(&host, "EndStep", json!({"session": session, "keep": false}));
    let source = call(&host, "Source", json!({"session": session}))["value"].as_str().expect("text").to_string();
    assert!(source.contains("Typed before.") && source.contains("Mine."), "{source}");
    assert!(!source.contains("assistant"), "{source}");
}

#[test]
fn closing_a_document_another_window_still_writes_in_ends_its_calls_with_a_sentence() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("document.md"), "Mine.\n").expect("written");
    let (host, _received) = host();
    let session = call(&host, "Open", json!({"path": place.path(), "author": "Ana"}))["value"]["session"].clone();
    let writer = {
        let (host, session) = (Arc::clone(&host), session.clone());
        std::thread::spawn(move || {
            // Until the close is seen: each call is answered, done or refused. A time and not a number of calls:
            // a fast machine makes ten thousand before the other thread is back from its sleep.
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(60) {
                let reply = call(&host, "Outline", json!({"session": session}));
                if reply["type"] == "Failed" {
                    return reply["value"].as_str().unwrap_or_default().to_string();
                }
            }
            String::new()
        })
    };
    std::thread::sleep(Duration::from_millis(20));
    call(&host, "Close", json!({"session": session}));
    let said = writer.join().expect("the other window does not fail");
    assert!(!said.is_empty(), "a call to a closed document is refused");
}
