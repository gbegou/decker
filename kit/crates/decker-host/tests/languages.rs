//! The boxes that stand in the pages in the place of what Typst refused are messages to the person: they are in the
//! language the window shows now. What the document prints stays in its own. In a program of its own: the language is
//! that of the whole program.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// The next picture of the first page, after an event of this kind.
fn page(received: &Receiver<Value>, kind: &str) -> String {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the pages come");
        let page = &push["event"]["value"]["pages"][0];
        if push["event"]["type"] != kind || page.is_null() {
            continue;
        }
        let svg = if page["svg"].is_null() { &page["page"]["svg"] } else { &page["svg"] };
        return svg.as_str().expect("a picture").to_string();
    }
}

/// Opens the file, and changes the language of the window: the box changes with it, and comes back.
fn follows_the_window(name: &str, text: &str, kind: &str) {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join(name);
    std::fs::write(&path, text).expect("written");
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        // The test may have stopped listening.
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    });
    let speak = |language: &str| call(&host, json!({"type": "Speak", "value": {"language": language}}));
    speak("en");
    let opened = call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    let english = page(&received, kind);
    speak("fr");
    let french = page(&received, kind);
    assert!(english != french, "the box of {name} stays in English");
    speak("en");
    assert!(page(&received, kind) == english, "the box of {name} stays in French");
}

#[test]
fn a_box_in_the_pages_follows_the_window() {
    let document = "+++\ntitle = \"Tides\"\nlanguage = \"en-GB\"\n+++\n\nWords.\n\n$$ a = val.D9 $$\n";
    follows_the_window("document.md", document, "Delta");
    let deck = "title = \"Tides\"\nlanguage = \"en-GB\"\n\n[[slides]]\n\n[[slides.elements]]\ntype = \"formula\"\n\
                rect = [60, 100, 600, 60]\nsource = \"a = val.D9\"\n";
    follows_the_window("presentation.toml", deck, "SlideDelta");
}
