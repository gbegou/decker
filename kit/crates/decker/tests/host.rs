//! `decker host` as a script runs it: the real program, a call to a line on its standard
//! input, an answer or a push to a line on its standard output.

use serde_json::json;

mod client;
use client::Host;

#[test]
fn a_script_opens_a_document_edits_it_and_leaves_by_closing_the_input() {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join("document.md"), "# Waves\n\nDeep water.\n").expect("the document is written");
    let mut host = Host::start();

    let hello = host.call(&json!({"type": "Hello", "value": {"protocol": 1, "client": "test"}}));
    assert_eq!(hello["type"], "Hello", "{hello}");

    let opened = host.call(&json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    assert_eq!(opened["value"]["session"], 1);
    // The pages arrive as a push, interleaved with the answers.
    assert_eq!(host.push("Delta")["page_count"], 1);

    let settled = host.call(&json!({"type": "Settle", "value": {"session": 1}}));
    assert_eq!(settled["value"]["page_count"], 1);
    let blocks = host.call(&json!({"type": "Blocks", "value": {"session": 1}}));
    assert_eq!(blocks["value"]["blocks"][0]["kind"]["type"], "Heading");

    let inserted =
        host.call(&json!({"type": "InsertMarkdown", "value": {"session": 1, "after": 2, "markdown": "More.\n"}}));
    assert_eq!(inserted["type"], "Inserted", "{inserted}");
    assert_eq!(host.call(&json!({"type": "Save", "value": {"session": 1}})), json!({"type": "Done"}));
    host.push("Saved");
    let saved = std::fs::read_to_string(place.path().join("document.md")).expect("the file is there");
    assert_eq!(saved, "# Waves\n\nDeep water.\n\nMore.\n");

    assert!(host.finish(), "the program ends well when its input ends");
}

#[test]
fn a_line_that_is_not_a_call_is_answered_and_the_program_goes_on() {
    let mut host = Host::start();
    host.write("this is not JSON");
    let frame = host.read();
    assert_eq!((frame["id"].as_u64(), frame["reply"]["type"].as_str()), (Some(0), Some("Failed")));
    // Blank lines are ignored, and the next call is answered.
    host.write("");
    let hello = host.call(&json!({"type": "Hello", "value": {"protocol": 1, "client": "test"}}));
    assert_eq!(hello["type"], "Hello");
    assert!(host.finish());
}

#[test]
fn a_session_left_open_does_not_keep_the_program_from_ending() {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join("document.md"), "Words.\n").expect("the document is written");
    let mut host = Host::start();
    host.call(&json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    let edit = json!({"type": "SetSource", "value": {"session": 1, "text": "Other words.\n"}});
    host.call(&edit);
    host.call(&json!({"type": "Settle", "value": {"session": 1}}));
    // Not saved: the document on disk is as it was, and the program still ends well.
    assert!(host.finish());
    let on_disk = std::fs::read_to_string(place.path().join("document.md")).expect("the file is there");
    assert_eq!(on_disk, "Words.\n");
}
