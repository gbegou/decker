//! A drawing of a document through the host, in JSON: what decker Write does to insert
//! one, edit it in its own session, and show it again on the pages.

use crate::place;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// A host whose pushes are read from a channel, as JSON.
fn host() -> (Host, Receiver<Value>) {
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        // The test may have stopped listening.
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());
    (host, received)
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Waits for the next push of a kind of event from a session.
fn next(received: &Receiver<Value>, session: u64, kind: &str) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == kind && push["session"] == session {
            return push["event"]["value"].clone();
        }
    }
}

#[test]
fn a_window_inserts_a_drawing_edits_it_in_its_own_session_and_the_pages_follow() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, received) = host();
    let path = place.path().join("paper");
    assert_eq!(call(&host, json!({"type": "Create", "value": {"path": path, "title": "Pumps"}}))["type"], "Done");
    let opened = call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    let document = opened["value"]["session"].as_u64().expect("a number");
    next(&received, document, "Delta");

    // A new drawing, put in a figure as a picture is.
    let added = call(&host, json!({"type": "AddDrawing", "value": {"session": document}}));
    assert_eq!(added, json!({"type": "Path", "value": "figures/drawing-1.drawing"}));
    let picture = json!({"source": "figures/drawing-1.drawing", "caption": [], "label": null, "alt": "", "crop": null});
    let figure = json!({"type": "Figure", "value": {"pictures": [picture], "caption": [], "width": null}});
    let input = json!({"type": "PutBlock", "value": figure});
    call(&host, json!({"type": "Input", "value": {"session": document, "input": input}}));
    let before = next(&received, document, "Delta");
    assert!(before["diagnostics"].as_array().is_some_and(Vec::is_empty), "{}", before["diagnostics"]);

    // Its own session, a presentation of one slide.
    let source = "figures/drawing-1.drawing";
    let opened =
        call(&host, json!({"type": "OpenDrawing", "value": {"session": document, "source": source, "author": "Ana"}}));
    assert_eq!(opened["value"]["kind"], "Presentation");
    let drawing = opened["value"]["session"].as_u64().expect("a number");
    let delta = next(&received, drawing, "SlideDelta");
    assert_eq!(delta["slides"].as_array().map(Vec::len), Some(1));
    let what = json!({"type": "Shape", "value": "Rectangle"});
    let command = json!({"type": "InsertElement", "value": {"what": what, "rect": null}});
    call(&host, json!({"type": "SlidesRun", "value": {"session": drawing, "command": command}}));
    call(&host, json!({"type": "Save", "value": {"session": drawing}}));
    assert_eq!(call(&host, json!({"type": "Close", "value": {"session": drawing}})), json!({"type": "Done"}));
    let saved = std::fs::read_to_string(path.join("figures/drawing-1.drawing/presentation.toml")).expect("saved");
    assert!(saved.contains("type = \"shape\""), "{saved}");

    // The pages are typeset again and the first one is sent: it shows the rectangle.
    assert_eq!(call(&host, json!({"type": "Refresh", "value": {"session": document}})), json!({"type": "Done"}));
    let after = next(&received, document, "Delta");
    assert_eq!(after["pages"][0]["index"], 0);
    assert_ne!(after["pages"][0]["svg"], before["pages"][0]["svg"]);
}

#[test]
fn only_a_drawing_of_the_document_can_be_opened_as_one() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, _received) = host();
    let path = place.path().join("paper");
    call(&host, json!({"type": "Create", "value": {"path": path, "title": "Pumps"}}));
    let opened = call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    let document = opened["value"]["session"].as_u64().expect("a number");
    for source in ["figures/none.drawing", "../elsewhere.drawing", "document.md"] {
        let reply = call(
            &host,
            json!({"type": "OpenDrawing", "value": {"session": document, "source": source, "author": "Ana"}}),
        );
        assert_eq!(reply["type"], "Failed", "{source}: {reply}");
    }
}
