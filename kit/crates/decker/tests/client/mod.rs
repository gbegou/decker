//! A client of `decker host`, as a script is: the real program, driven by its pipes.
#![allow(dead_code)] // each file of tests uses a part of it

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// A running `decker host` and the two ends of its pipes.
pub struct Host {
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
    /// The folder of its settings and of what it keeps, not the person's, when the test gave none.
    _settings: Option<tempfile::TempDir>,
}

impl Host {
    /// Starts the program, on a computer where decker never ran.
    pub fn start() -> Host {
        let settings = tempfile::tempdir().expect("a folder to write in");
        let mut host = Host::start_on(settings.path());
        host._settings = Some(settings);
        host
    }

    /// Starts the program on the computer whose settings and kept work are in a folder.
    pub fn start_on(settings: &Path) -> Host {
        let mut child = Command::new(env!("CARGO_BIN_EXE_decker"))
            .arg("host")
            .env("DECKER_SETTINGS_FOLDER", settings)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the program starts");
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().expect("a pipe"));
        Host { child, input, output, next: 1, pushes: Vec::new(), _settings: None }
    }

    /// Writes one line.
    pub fn write(&mut self, text: &str) {
        let input = self.input.as_mut().expect("the input is open");
        writeln!(input, "{text}").expect("the program reads");
        input.flush().expect("the line is sent");
    }

    /// Reads one line as JSON; every line is a frame.
    pub fn read(&mut self) -> Value {
        let mut text = String::new();
        let read = self.output.read_line(&mut text).expect("the program writes");
        assert!(read > 0, "the program ended before it answered");
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("not a frame ({error}): {text}"))
    }

    /// Makes a call and waits for its answer; the pushes heard meanwhile are kept.
    pub fn call(&mut self, call: &Value) -> Value {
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
    pub fn push(&mut self, kind: &str) -> Value {
        loop {
            if let Some(found) = self.pushes.iter().position(|push| push["event"]["type"] == kind) {
                return self.pushes.remove(found)["event"]["value"].clone();
            }
            let frame = self.read();
            assert!(frame.get("push").is_some(), "no answer is expected: {frame}");
            self.pushes.push(frame["push"].clone());
        }
    }

    /// Ends the program at once, as a power cut does (`kill -9`; "End task" on Windows).
    pub fn kill(mut self) {
        self.child.kill().expect("it is running");
        self.child.wait().expect("the program ends");
    }

    /// Closes the input and holds the output without reading it, as a script that forgets it does. Gives how
    /// long the program took to end, and whether it ended well.
    pub fn forget(mut self) -> (Duration, bool) {
        self.input = None;
        let started = Instant::now();
        let ended = self.child.wait().expect("the program ends");
        (started.elapsed(), ended.success())
    }

    /// Closes the input, as a script that ends does, reads what is left, and waits for the program to end.
    pub fn finish(mut self) -> bool {
        self.input = None;
        std::io::copy(&mut self.output, &mut std::io::sink()).expect("read to the end");
        self.child.wait().expect("the program ends").success()
    }
}
