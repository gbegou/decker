//! `decker diagnose`, `decker doctor` and `--debug`: what they write helps to find a problem and
//! holds no text of the document.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Output};

/// A word that is only in the document: found anywhere else, the text of a person has leaked.
const SECRET: &str = "Zanzibarquium";

/// Runs `decker` with its settings folder in a folder of the test.
fn decker(home: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_decker"))
        .args(arguments)
        .current_dir(home)
        .env("DECKER_SETTINGS_FOLDER", home.join("config"))
        .env("DECKER_LANGUAGE", "en")
        .env_remove("DECKER_DEBUG")
        .output()
        .expect("the program runs")
}

/// A document folder that holds the secret word, in its text, in a label, and in something Typst
/// refuses, whose message may quote it.
fn document(home: &Path) {
    let folder = home.join("essay");
    std::fs::create_dir_all(&folder).expect("a folder");
    let text = format!("# {SECRET}\n\nAbout {SECRET}, see @{SECRET}.\n\n$$\n#{SECRET}\n$$\n");
    std::fs::write(folder.join("document.md"), text).expect("text");
}

/// The files of a folder that are texts, read whole.
fn read(file: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(file).unwrap_or_default()).into_owned()
}

#[test]
fn a_document_is_described_without_its_text() {
    let home = tempfile::tempdir().expect("a folder");
    document(home.path());
    let output = decker(home.path(), &["--debug", "diagnose", "essay"]);
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(printed.contains("no text of a document"), "it says what it holds: {printed}");
    assert!(printed.contains("== Open document"), "{printed}");
    assert!(!printed.contains(SECRET), "{printed}");
    let log = read(&home.path().join("config/logs/decker-debug.log"));
    assert!(log.contains("call Open"), "the debug mode says each call: {log}");
    assert!(!log.contains(SECRET), "{log}");
}

#[test]
fn the_file_to_send_holds_the_diagnostics_and_the_logs() {
    let home = tempfile::tempdir().expect("a folder");
    document(home.path());
    let output = decker(home.path(), &["diagnose", "essay", "-o", "to send/problem.zip"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let file = std::fs::File::open(home.path().join("to send/problem.zip")).expect("the file was written");
    let mut zip = zip::ZipArchive::new(file).expect("a zip");
    let names: Vec<String> = zip.file_names().map(ToString::to_string).collect();
    assert!(names.iter().any(|name| name.ends_with("diagnostics.txt")), "{names:?}");
    assert!(names.iter().any(|name| name.ends_with("decker.log")), "{names:?}");
    for name in names {
        let mut text = Vec::new();
        zip.by_name(&name).expect("a file of the zip").read_to_end(&mut text).expect("read");
        assert!(!String::from_utf8_lossy(&text).contains(SECRET), "{name}");
    }
    assert!(!home.path().join("config/logs/decker-debug.log").exists(), "the debug mode was not asked for");
}

#[test]
fn the_doctor_looks_at_each_thing_decker_needs() {
    let home = tempfile::tempdir().expect("a folder");
    let output = decker(home.path(), &["doctor"]);
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    for what in ["programs", "web view", "settings folder", "dictionaries", "fonts", "file types", "macros"] {
        assert!(printed.contains(what), "{what} in {printed}");
    }
}
