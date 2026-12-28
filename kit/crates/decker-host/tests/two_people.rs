//! Two people write in one document at the same time and exchange it by Send and Receive: what each ends
//! with, asked through the calls a window makes. The rules of the merge are tested in `decker-doc`; these
//! tests are of the whole way, with the files, the versions and the answers.

use std::path::PathBuf;

use decker_host::Host;
use decker_session::Settings;
use serde_json::{json, Value};

use crate::place;

/// What Ana and Ben start from.
const START: &str =
    "# Summary {#sec:summary}\n\nThe section was tested in September. The camera found the transition. \
                     The flow is laminar over half of the chord.\n\n# Setup {#sec:setup}\n\n\
                     | Quantity | Range |\n|:---|:---|\n| Pressure | 2 kPa |\n| Temperature | 300 K |\n\n\
                     : Instruments. {#tab:inst}\n\nA paragraph that says little.\n\n# Results {#sec:results}\n\n\
                     The speed is constant.\n";

/// Ana and Ben, each with a copy of one document, and the folder where they meet.
pub(crate) struct Two {
    /// The program of both: session 1 is Ana's, session 2 Ben's.
    pub(crate) host: Host,
    /// The folders, deleted with it.
    place: tempfile::TempDir,
}

/// Whose turn it is, by the number of the session.
#[derive(Clone, Copy)]
pub(crate) enum Who {
    /// She shared the document.
    Ana = 1,
    /// He joined.
    Ben = 2,
}

pub(crate) use Who::{Ana, Ben};

impl Two {
    /// Both have `START`.
    pub(crate) fn new() -> Two {
        Two::with(START, &[])
    }

    /// Both have this text and these files.
    pub(crate) fn with(text: &str, files: &[(&str, &str)]) -> Two {
        let place = tempfile::tempdir().expect("a folder to write in");
        let host = Host::new(|_| {}).with_area(place::away());
        host.set_macro_settings(Settings::at(Some(place.path().join("settings"))));
        let two = Two { host, place };
        std::fs::create_dir(two.folder(Ana)).expect("made");
        std::fs::write(two.folder(Ana).join("document.md"), text).expect("written");
        files.iter().for_each(|(name, content)| two.put(Ana, name, content));
        let shared = two.place.path().join("shared");
        two.call("Open", json!({"path": two.folder(Ana), "author": "Ana"}));
        two.ask(Ana, "ShareWith", json!({"place": shared}));
        two.send(Ana);
        two.call("Join", json!({"place": shared, "path": two.folder(Ben), "key": {"name": "", "secret": ""}}));
        two.call("Open", json!({"path": two.folder(Ben), "author": "Ben"}));
        two
    }

    /// The folder of a copy.
    pub(crate) fn folder(&self, who: Who) -> PathBuf {
        self.place.path().join(who.name())
    }

    /// Writes a file of a copy, as another program does.
    pub(crate) fn put(&self, who: Who, name: &str, content: &str) {
        let path = self.folder(who).join(name);
        std::fs::create_dir_all(path.parent().expect("it is in the folder")).expect("made");
        std::fs::write(path, content).expect("written");
    }

    /// What a file of a copy holds; empty when it is not there.
    pub(crate) fn file(&self, who: Who, name: &str) -> String {
        std::fs::read_to_string(self.folder(who).join(name)).unwrap_or_default()
    }

    /// Makes a call that must succeed, and gives what it answers.
    pub(crate) fn call(&self, kind: &str, value: Value) -> Value {
        let call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
        let reply = serde_json::to_value(self.host.call(call)).expect("a reply is JSON");
        assert_ne!(reply["type"], "Failed", "{kind}: {reply}");
        reply["value"].clone()
    }

    /// The same about the copy of one of them.
    pub(crate) fn ask(&self, who: Who, kind: &str, mut value: Value) -> Value {
        value["session"] = json!(who as u32);
        self.call(kind, value)
    }

    /// The text of a copy, without its header and the dates of its marks.
    pub(crate) fn text(&self, who: Who) -> String {
        let source = self.ask(who, "Source", json!({}));
        let source = source.as_str().unwrap_or_default();
        let body = source.rsplit("+++\n").next().unwrap_or_default().trim_start();
        let mut parts = body.split(" date=\"");
        let first = parts.next().unwrap_or_default().to_string();
        parts.fold(first, |all, part| all + part.split_once('"').map_or("", |(_, rest)| rest))
    }

    /// Changes words of a copy, as one who writes them in the text.
    pub(crate) fn edit(&self, who: Who, old: &str, new: &str) {
        let source = self.ask(who, "Source", json!({}));
        let source = source.as_str().unwrap_or_default();
        assert!(source.contains(old), "{old:?} is not in {source}");
        self.ask(who, "SetSource", json!({"text": source.replacen(old, new, 1)}));
    }

    /// Sends what one has.
    pub(crate) fn send(&self, who: Who) {
        self.ask(who, "Send", json!({"key": {"name": "", "secret": ""}, "signer": who.signer()}));
    }

    /// Receives, and gives the answer.
    pub(crate) fn receive(&self, who: Who) -> Value {
        self.ask(who, "Receive", json!({"key": {"name": "", "secret": ""}, "signer": who.signer()}))
    }

    /// Why sending is refused.
    pub(crate) fn cannot_send(&self, who: Who) -> String {
        let value = json!({"session": who as u32, "key": {"name": "", "secret": ""}, "signer": who.signer()});
        let call = serde_json::from_value(json!({"type": "Send", "value": value})).expect("a call the host knows");
        let reply = serde_json::to_value(self.host.call(call)).expect("a reply is JSON");
        assert_eq!(reply["type"], "Failed", "{reply}");
        reply["value"].as_str().unwrap_or_default().to_string()
    }

    /// What waits for a choice: the kind and the name of each thing.
    pub(crate) fn differences(&self, who: Who) -> Vec<(String, String)> {
        let review = self.ask(who, "Review", json!({}));
        let all = review["differences"].as_array().cloned().unwrap_or_default();
        let word = |value: &Value| value.as_str().unwrap_or_default().to_string();
        all.iter().map(|one| (word(&one["difference"]["of"]), word(&one["difference"]["name"]))).collect()
    }

    /// Chooses for the first thing that waits.
    pub(crate) fn choose(&self, who: Who, keep: &str) {
        let review = self.ask(who, "Review", json!({}));
        let id = review["differences"][0]["difference"]["id"].clone();
        self.ask(who, "Choose", json!({"difference": id, "keep": keep}));
    }

    /// Presses a key that acts by itself, `Undo` for one, and waits for what it does.
    pub(crate) fn input(&self, who: Who, what: &str) {
        self.ask(who, "Input", json!({"input": {"type": what}}));
        // A key is not waited for; a question after it is answered once it is done.
        self.ask(who, "Source", json!({}));
    }

    /// Runs a command on a copy.
    pub(crate) fn run(&self, who: Who, kind: &str, value: Value) {
        self.ask(who, "Run", json!({"command": {"type": kind, "value": value}, "before": null}));
    }

    /// Accepts or rejects all that waits.
    pub(crate) fn decide(&self, who: Who, decision: &str) {
        self.run(who, "Decide", json!({"scope": {"type": "All"}, "decision": decision}));
    }

    /// Ana sends first; Ben receives. Gives the answer he had.
    pub(crate) fn meet(&self) -> Value {
        self.send(Ana);
        self.receive(Ben)
    }

    /// Ben takes all of it and sends; Ana receives and takes all: both must have the same text, which is given.
    pub(crate) fn agree(&self) -> String {
        self.decide(Ben, "Accept");
        self.send(Ben);
        self.receive(Ana);
        self.decide(Ana, "Accept");
        assert_eq!(self.text(Ana), self.text(Ben), "both have the same document");
        self.text(Ana)
    }

    /// The comments of a copy: the words of each, its answers, and whether it is resolved.
    pub(crate) fn comments(&self, who: Who) -> Vec<(String, Vec<String>, bool)> {
        let review = self.ask(who, "Review", json!({}));
        let words = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let comments = review["comments"].as_array().cloned().unwrap_or_default();
        let one = |comment: &Value| {
            let answers = comment["replies"].as_array().into_iter().flatten().map(|reply| words(&reply["text"]));
            (words(&comment["note"]["text"]), answers.collect(), comment["resolved"] == true)
        };
        comments.iter().map(|comment| one(&comment["comment"])).collect()
    }

    /// The number of the block that has these words.
    pub(crate) fn block(&self, who: Who, words: &str) -> Value {
        let blocks = self.ask(who, "Blocks", json!({}));
        let blocks = blocks["blocks"].as_array().cloned().unwrap_or_default();
        let found = blocks.iter().find(|block| block.to_string().contains(words)).expect("a block with the words");
        found["id"].clone()
    }

    /// Puts a comment on the first eleven letters of a paragraph.
    pub(crate) fn comment(&self, who: Who, paragraph: &str, words: &str) {
        let span = json!({"block": self.block(who, paragraph), "part": {"type": "Body"}, "start": 0, "end": 11});
        self.run(who, "AddComment", json!({"span": span, "words": words}));
    }
}

impl Who {
    /// The name that signs, and of the folder.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Ana => "Ana",
            Ben => "Ben",
        }
    }

    /// Who signs the versions.
    pub(crate) fn signer(self) -> Value {
        json!({"name": self.name(), "email": ""})
    }
}

#[test]
fn both_change_one_paragraph_and_both_changes_are_there() {
    let two = Two::new();
    two.edit(Ana, "in September.", "in September 2026.");
    two.edit(Ben, "The camera found", "The infrared camera found");
    let received = two.meet();
    assert_eq!((&received["conflicts"], &received["same_sentence"]), (&json!(0), &json!(0)), "{received}");
    let text = two.text(Ben);
    assert!(text.contains("The infrared camera found"), "what Ben wrote is not a change to decide: {text}");
    assert!(text.contains(".insertion author=\"Ana\""), "what Ana wrote is one, under her name: {text}");
    let agreed = two.agree();
    assert!(agreed.contains("in September 2026.\nThe infrared camera found"), "{agreed}");
}

#[test]
fn the_same_words_changed_twice_are_a_choice_and_reject_keeps_ours() {
    let two = Two::new();
    two.edit(Ana, "over half of the chord", "over 0.52 of the chord");
    two.edit(Ben, "over half of the chord", "over 48 % of the chord");
    let received = two.meet();
    assert_eq!(received["conflicts"], 1, "{received}");
    let before = two.text(Ben);
    two.decide(Ben, "Accept");
    assert!(two.text(Ben).contains("The flow is laminar over 0.52 of the chord."), "{}", two.text(Ben));
    two.input(Ben, "Undo");
    assert_eq!(two.text(Ben), before);
    two.decide(Ben, "Reject");
    assert!(two.text(Ben).contains("The flow is laminar over 48 % of the chord."), "{}", two.text(Ben));
}

#[test]
fn receiving_is_one_step_to_undo_and_what_was_there_is_a_version() {
    let two = Two::new();
    two.edit(Ana, "over half of the chord", "over 0.52 of the chord");
    two.edit(Ben, "over half of the chord", "over 48 % of the chord");
    let ours = two.text(Ben);
    two.meet();
    let listed = two.ask(Ben, "Versions", json!({}));
    let found =
        listed["versions"].as_array().into_iter().flatten().find(|one| one["note"] == "Before receiving changes");
    let version = found.expect("a version of what he had")["id"].clone();
    two.input(Ben, "Undo");
    assert_eq!(two.text(Ben), ours);
    two.input(Ben, "Redo");
    two.ask(Ben, "RestoreVersion", json!({"version": version, "signer": Ben.signer()}));
    assert_eq!(two.text(Ben), ours);
}

#[test]
fn rows_added_by_both_are_all_in_the_table() {
    let two = Two::new();
    two.edit(Ana, "| Temperature | 300 K |", "| Angle | 10 deg |\n| Temperature | 300 K |");
    two.edit(Ben, "| Temperature | 300 K |", "| Temperature | 290 K |\n| Shear | 10 kHz |");
    let received = two.meet();
    assert_eq!(received["conflicts"], 0, "{received}");
    let agreed = two.agree();
    let rows: Vec<&str> = agreed.lines().filter(|line| line.starts_with("| ")).collect();
    assert_eq!(rows.len(), 6, "with the head and its line: {agreed}");
    for row in ["Angle", "290 K", "Shear"] {
        assert_eq!(agreed.matches(row).count(), 1, "{row} in {agreed}");
    }
    assert_eq!(agreed.matches("#tab:inst").count(), 1, "one table: {agreed}");
}

#[test]
fn a_section_moved_here_and_edited_there_is_moved_once_and_said() {
    let two = Two::new();
    let source = two.text(Ana);
    let (summary, rest) = source.split_once("# Setup").expect("a section");
    let (setup, results) = rest.split_once("# Results").expect("a section");
    two.ask(Ana, "SetSource", json!({"text": format!("{summary}# Results{results}\n# Setup{setup}")}));
    two.edit(Ben, "that says little.", "that says a lot.");
    let received = two.meet();
    assert_eq!(received["moved"], json!(["Section 3 moved after Section 1"]), "{received}");
    let agreed = two.agree();
    assert_eq!(agreed.matches("# Setup").count(), 1, "{agreed}");
    assert!(agreed.find("# Results") < agreed.find("# Setup"), "{agreed}");
    assert_eq!(agreed.matches("says a lot.").count(), 1, "{agreed}");
}

#[test]
fn a_replacement_that_waits_arrives_as_it_is() {
    let two = Two::new();
    let replaced = "over [half]{.deletion author=\"Ben\" date=\"2026-12-01T10:00:00Z\"}\
                    [a third]{.insertion author=\"Ben\" date=\"2026-12-01T10:00:00Z\"} of the chord";
    two.edit(Ben, "over half of the chord", replaced);
    two.send(Ben);
    two.receive(Ana);
    assert_eq!(two.text(Ana), two.text(Ben));
    two.decide(Ana, "Reject");
    assert!(two.text(Ana).contains("laminar over half of the chord."), "{}", two.text(Ana));
}

#[test]
fn an_answer_to_a_comment_and_resolved_go_there_and_back() {
    let two = Two::new();
    two.comment(Ben, "The speed is constant.", "Which speed?");
    two.send(Ben);
    two.receive(Ana);
    assert_eq!(two.comments(Ana), [("Which speed?".into(), vec![], false)]);
    let review = two.ask(Ana, "Review", json!({}));
    let id = review["comments"][0]["comment"]["id"].clone();
    two.run(Ana, "Reply", json!({"id": id, "words": "The low one."}));
    two.run(Ana, "SetResolved", json!({"id": id, "resolved": true}));
    two.send(Ana);
    two.receive(Ben);
    let answered = [("Which speed?".to_string(), vec!["The low one.".to_string()], true)];
    assert_eq!(two.comments(Ben), answered);
    // The next exchange takes nothing back.
    two.edit(Ben, "tested in September", "tested in October");
    two.send(Ben);
    two.receive(Ana);
    assert_eq!(two.comments(Ana), answered);
}

#[test]
fn a_paragraph_removed_here_and_commented_there_is_a_choice_and_the_comment_is_seen() {
    let two = Two::new();
    two.edit(Ana, "A paragraph that says little.\n\n", "");
    two.comment(Ben, "A paragraph that says little.", "Please keep this.");
    let received = two.meet();
    assert_eq!(received["conflicts"], 1, "{received}");
    assert_eq!(two.comments(Ben).len(), 1);
    two.decide(Ben, "Reject");
    assert!(two.text(Ben).contains("that says little."), "{}", two.text(Ben));
    assert_eq!(two.comments(Ben).len(), 1);
}

#[test]
fn the_folder_a_document_is_shared_through_is_remembered_for_that_document() {
    let two = Two::new();
    let settings = Settings::at(Some(two.place.path().join("settings")));
    let shared = two.place.path().join("shared").to_string_lossy().into_owned();
    // Ana typed it to share, Ben to join.
    for who in [Ana, Ben] {
        assert_eq!(settings.shared_folders(&two.folder(who)), std::slice::from_ref(&shared));
        assert_eq!(two.ask(who, "Versions", json!({}))["agreed"], true);
    }
    assert!(settings.shared_folders(two.place.path()).is_empty() && settings.shared_places().is_empty());
}
