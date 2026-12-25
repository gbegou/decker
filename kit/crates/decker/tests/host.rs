//! `decker host` as a script runs it: the real program, a call to a line on its standard
//! input, an answer or a push to a line on its standard output.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// A running `decker host` and the two ends of its pipes.
struct Host {
    /// The process.
    child: Child,
    /// Where calls are written.
    input: Option<ChildStdin>,
    /// Where answers and pushes are read.
    output: BufReader<ChildStdout>,
    /// The number of the next call.
    next: u64,
    /// Every push heard while waiting for an answer.
    pushes: Vec<Value>,
    /// The folder of its settings and of what it keeps, not the person's.
    _settings: tempfile::TempDir,
}

impl Host {
    /// Starts the program.
    fn start() -> Host {
        let settings = tempfile::tempdir().expect("a folder to write in");
        let mut child = Command::new(env!("CARGO_BIN_EXE_decker"))
            .arg("host")
            .env("DECKER_SETTINGS_FOLDER", settings.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the program starts");
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().expect("a pipe"));
        Host { child, input, output, next: 1, pushes: Vec::new(), _settings: settings }
    }

    /// Writes one line.
    fn write(&mut self, text: &str) {
        let input = self.input.as_mut().expect("the input is open");
        writeln!(input, "{text}").expect("the program reads");
        input.flush().expect("the line is sent");
    }

    /// Reads one line as JSON; every line is a frame.
    fn read(&mut self) -> Value {
        let mut text = String::new();
        let read = self.output.read_line(&mut text).expect("the program writes");
        assert!(read > 0, "the program ended before it answered");
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("not a frame ({error}): {text}"))
    }

    /// Makes a call and waits for its answer; the pushes heard meanwhile are kept.
    fn call(&mut self, call: &Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.write(&json!({"id": id, "call": call}).to_string());
        loop {
            let frame = self.read();
            if frame["id"] == id {
                return frame["reply"].clone();
            }
            assert!(frame.get("push").is_some(), "a frame is an answer or a push: {frame}");
            self.pushes.push(frame["push"].clone());
        }
    }

    /// Waits for a push of a kind of event.
    fn push(&mut self, kind: &str) -> Value {
        loop {
            if let Some(found) = self.pushes.iter().position(|push| push["event"]["type"] == kind) {
                return self.pushes.remove(found)["event"]["value"].clone();
            }
            let frame = self.read();
            assert!(frame.get("push").is_some(), "no answer is expected: {frame}");
            self.pushes.push(frame["push"].clone());
        }
    }

    /// Closes the input, as a script that ends does, and waits for the program to end.
    fn finish(mut self) -> bool {
        self.input = None;
        self.child.wait().expect("the program ends").success()
    }
}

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
