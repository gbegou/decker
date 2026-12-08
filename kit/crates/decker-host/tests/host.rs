//! The host from the outside: calls as the JSON a window sends, replies and pushes as
//! the JSON it receives.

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
    });
    (host, received)
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Waits for the next push of a kind of event.
fn next(received: &Receiver<Value>, kind: &str) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == kind {
            return push["event"]["value"].clone();
        }
    }
}

/// A folder with a document in it.
fn folder(text: &str) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join("document.md"), text).expect("the document is written");
    place
}

#[test]
fn a_window_opens_a_document_types_in_it_and_saves_all_in_json() {
    let place = folder("# Waves\n\nDeep water.\n");
    let (host, received) = host();
    let opened = call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    assert_eq!(opened, json!({"type": "Opened", "value": {"session": 1, "recovery": false}}));
    let delta = next(&received, "Delta");
    assert_eq!((delta["page_count"].as_u64(), delta["pages"][0]["index"].as_u64()), (Some(1), Some(0)));
    // What is shown of the selection follows every delta: nothing is selected yet.
    assert_eq!(next(&received, "Shown")["selection"], json!({"type": "Nothing"}));

    let outline = call(&host, json!({"type": "Outline", "value": {"session": 1}}));
    assert_eq!(outline["value"][0]["title"], "Waves");
    let paragraph = outline["value"][0]["block"].as_u64().expect("an id") + 1;

    // The caret is put after "Deep", then a word is typed.
    let caret = json!({"block": paragraph, "part": {"type": "Body"}, "offset": 4});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    assert_eq!(
        call(&host, json!({"type": "Input", "value": {"session": 1, "input": select}})),
        json!({"type": "Done"})
    );
    assert!(next(&received, "Shown")["caret"]["x"].as_f64().is_some());
    let typed = json!({"type": "Type", "value": " cold"});
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": typed}}));
    let delta = next(&received, "Delta");
    assert_eq!((delta["revision"].as_u64(), delta["counts"]["words"].as_u64()), (Some(1), Some(4)));
    assert_eq!(next(&received, "Shown")["selection"]["value"]["focus"]["offset"], 9);

    call(&host, json!({"type": "Save", "value": {"session": 1}}));
    next(&received, "Saved");
    let saved = std::fs::read_to_string(place.path().join("document.md")).expect("the file is there");
    assert_eq!(saved, "# Waves\n\nDeep cold water.\n");
}

#[test]
fn a_panel_reads_a_block_changes_a_field_and_sends_it_back() {
    let place = folder("$$\nE = m\n$$\n");
    let (host, received) = host();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": ""}}));
    next(&received, "Delta");
    let whole = call(&host, json!({"type": "Whole", "value": {"session": 1}}));
    assert_eq!(whole["value"]["layout"]["page"]["columns"], 1);

    // The equation is the first block; ids are given from 1.
    let mut block = call(&host, json!({"type": "Block", "value": {"session": 1, "block": 1}}))["value"].clone();
    assert_eq!(block["kind"]["value"]["source"], "E = m");
    block["kind"]["value"]["source"] = json!("E = m c^2");
    let command = json!({"type": "ChangeBlock", "value": {"block": 1, "kind": block["kind"]}});
    let run = json!({"type": "Run", "value": {"session": 1, "command": command, "before": null}});
    assert_eq!(call(&host, run), json!({"type": "Done"}));
    assert_eq!(next(&received, "Delta")["undo"], "Change the block");

    let pdf = place.path().join("out.pdf");
    let export = call(&host, json!({"type": "ExportPdf", "value": {"session": 1, "path": pdf}}));
    assert_eq!(export, json!({"type": "Done"}));
    assert!(std::fs::read(&pdf).expect("the PDF is there").starts_with(b"%PDF"));
}

#[test]
fn a_call_that_cannot_be_done_says_why() {
    let (host, _received) = host();
    let missing = call(&host, json!({"type": "Open", "value": {"path": "/nowhere/at/all", "author": ""}}));
    assert_eq!(missing["type"], "Failed");
    let unknown = call(&host, json!({"type": "Save", "value": {"session": 7}}));
    assert_eq!(unknown, json!({"type": "Failed", "value": "No document is open under the number 7."}));
}
