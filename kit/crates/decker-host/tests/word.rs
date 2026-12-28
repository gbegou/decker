//! A document goes to a co-author as a Word file and comes back changed: the host
//! merges the file into the open document.

use crate::place;
use std::io::{Read, Write};
use std::sync::mpsc::channel;
use std::time::Duration;

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Rewrites a Word file with some words of its text replaced: what a co-author's Word
/// does, in small.
fn edit(path: &std::path::Path, from: &str, to: &str) {
    let file = std::fs::read(path).expect("the Word file");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(file)).expect("an archive");
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).expect("a part");
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).expect("read");
        if part.name() == "word/document.xml" {
            bytes = String::from_utf8_lossy(&bytes).replace(from, to).into_bytes();
        }
        out.start_file(part.name().to_string(), zip::write::SimpleFileOptions::default()).expect("a part");
        out.write_all(&bytes).expect("written");
    }
    std::fs::write(path, out.finish().expect("an archive").into_inner()).expect("the Word file is written");
}

#[test]
fn a_word_file_that_comes_back_is_merged_as_tracked_changes() {
    let place = tempfile::tempdir().expect("a folder to write in");
    // The code has a language, which a Word file does not keep.
    let text = "The first paragraph.\n\n```python\nprint(1)\n```\n\nThe last paragraph.\n";
    std::fs::write(place.path().join("document.md"), text).expect("the document is written");
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        let _ = pushes.send(push);
    })
    .with_area(place::away());
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));

    // Ana sends the document as a Word file; Ben changes the last paragraph in Word.
    let sent = place.path().join("paper.docx");
    let export = json!({"type": "Export", "value": {"session": 1, "format": "Word", "path": sent}});
    assert_eq!(call(&host, export), json!({"type": "Exported", "value": []}));
    edit(&sent, "The last paragraph.", "The last paragraph, by Ben.");

    // Meanwhile Ana changed the first one.
    let ours = text.replace("The first paragraph.", "The first paragraph, by Ana.");
    call(&host, json!({"type": "SetSource", "value": {"session": 1, "text": ours}}));

    let signer = json!({"name": "Ana", "email": ""});
    let merged = call(&host, json!({"type": "MergeWord", "value": {"session": 1, "path": sent, "signer": signer}}));
    assert_eq!(
        merged,
        json!({"type": "Merged", "value": {
            "from": "Word", "to_review": 1, "conflicts": 0, "same_sentence": 0, "moved": [], "differences": 0, "told_apart": [],
            "problems": []
        }})
    );
    let versions = call(&host, json!({"type": "Versions", "value": {"session": 1}}));
    assert_eq!(versions["value"]["versions"][0]["note"], "Before merging a Word file");

    // Ben's change is a tracked change; nothing else is: the code kept its language.
    let review = call(&host, json!({"type": "Review", "value": {"session": 1}}));
    let changes = review["value"]["changes"].as_array().expect("the changes");
    assert!(!changes.is_empty());
    assert!(changes.iter().all(|change| change["revision"]["author"] == "Word"), "{changes:?}");
    let accept = json!({"type": "Decide", "value": {"scope": {"type": "All"}, "decision": "Accept"}});
    call(&host, json!({"type": "Run", "value": {"session": 1, "command": accept, "before": null}}));
    let source = call(&host, json!({"type": "Source", "value": {"session": 1}}));
    let both = "The first paragraph, by Ana.\n\n```python\nprint(1)\n```\n\nThe last paragraph, by Ben.\n";
    assert_eq!(source["value"], both);
    // Keeps the channel of pushes open until the end.
    let _ = received.recv_timeout(Duration::from_millis(1));
}
