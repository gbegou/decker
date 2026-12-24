//! What the tests of `decker mcp` share: the real command with the two ends of its pipes, as a
//! program that runs an assistant holds them.
// Each test file uses its part of it.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// The revision of the protocol that needs no handshake.
pub const CURRENT: &str = "2026-07-28";

/// A running `decker mcp` and the two ends of its pipes.
pub struct Server {
    /// The process.
    pub child: Child,
    /// Where messages are written.
    pub input: Option<ChildStdin>,
    /// Where answers are read.
    pub output: BufReader<ChildStdout>,
    /// The number of the next request.
    pub next: u64,
    /// What the program says it can do.
    pub capabilities: Value,
}

impl Server {
    /// Starts the program in a folder, with some arguments.
    pub fn start(folder: &Path, arguments: &[&str]) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_decker"))
            .arg("mcp")
            .args(arguments)
            .current_dir(folder)
            // Away from the apps the person may have running, and from their files.
            .env("DECKER_SETTINGS_FOLDER", folder.join("decker"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the program starts");
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().expect("a pipe"));
        Server { child, input, output, next: 1, capabilities: json!({}) }
    }

    /// Writes a line.
    pub fn write(&mut self, text: &str) {
        let input = self.input.as_mut().expect("the input is open");
        writeln!(input, "{text}").expect("the program reads");
    }

    /// Reads a line; every line is a message.
    pub fn read(&mut self) -> Value {
        let mut text = String::new();
        let read = self.output.read_line(&mut text).expect("the program writes");
        assert!(read > 0, "the program ended before it answered");
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("not a message ({error}): {text}"))
    }

    /// Sends a request of the form without a handshake; gives its id.
    pub fn send(&mut self, method: &str, mut params: Value) -> u64 {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": CURRENT,
            "io.modelcontextprotocol/clientInfo": {"name": "Helper", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": self.capabilities,
        });
        let id = self.next;
        self.next += 1;
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
        id
    }

    /// Sends a request and gives the whole answer.
    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        let answer = self.read();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Calls a tool and gives its result.
    pub fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.ask("tools/call", json!({"name": name, "arguments": arguments}))["result"].clone()
    }

    /// Calls a tool that must succeed, and gives its text.
    pub fn text(&mut self, name: &str, arguments: Value) -> String {
        let result = self.call(name, arguments);
        assert_eq!(result["isError"], false, "{result}");
        text_of(&result)
    }

    /// Calls a tool that must succeed, and gives its data.
    pub fn data(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.call(name, arguments);
        assert_eq!(result["isError"], false, "{result}");
        result["structuredContent"].clone()
    }

    /// Calls a tool that must refuse, and gives why.
    pub fn refusal(&mut self, name: &str, arguments: Value) -> String {
        let result = self.call(name, arguments);
        assert_eq!(result["isError"], true, "{result}");
        text_of(&result)
    }

    /// Closes the input and waits for the program to end by itself.
    pub fn end(mut self) {
        self.input.take();
        assert!(self.child.wait().expect("the program ends").success());
    }
}

/// The text of a result, without its picture.
pub fn text_of(result: &Value) -> String {
    let content = result["content"].as_array().expect("a content");
    content.iter().filter_map(|one| one["text"].as_str()).collect()
}

/// The id in brackets before some words of a text.
pub fn id_before(text: &str, words: &str) -> u64 {
    let line = text.lines().find(|line| line.contains(words)).unwrap_or_else(|| panic!("no {words} in {text}"));
    let id = line.split_once('[').expect("an id").1;
    id.split([']', ',']).next().and_then(|id| id.parse().ok()).expect("a number")
}

/// Copies the sample talk into a folder.
pub fn sample_talk(into: &Path) {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk");
    std::fs::create_dir(into).expect("made");
    for entry in std::fs::read_dir(sample).expect("the sample") {
        let entry = entry.expect("a file");
        std::fs::copy(entry.path(), into.join(entry.file_name())).expect("copied");
    }
}
