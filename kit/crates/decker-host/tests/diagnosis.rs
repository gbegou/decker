//! What a program leaves behind when it fails: the report of a panic, the mark that says it did
//! not end properly, and the lines of a window in the log.
//!
//! The journal of a program is one for its whole life, and its folder comes from the environment:
//! so each test runs this very program again, on one of the ignored tests below, with a folder of
//! its own.

use std::path::Path;
use std::process::Command;

use decker_host::diagnosis::{answer, start, DiagnosisCall, DiagnosisReply, LineLevel, Start, WindowLine};
use decker_host::Reply;

/// Runs one of the ignored tests of this file as a program of its own.
fn run(part: &str, home: &Path) {
    let program = std::env::current_exe().expect("this program");
    // The name of a test begins with that of its file: all of them are in one program.
    let name = format!("diagnosis::{part}");
    let output = Command::new(program)
        .args([name.as_str(), "--exact", "--ignored"])
        .env("DECKER_SETTINGS_FOLDER", home)
        .env_remove("DECKER_DEBUG")
        .output()
        .expect("it runs");
    let said = String::from_utf8_lossy(&output.stdout);
    // A name that no test has is no failure for the program: it runs nothing and ends well.
    assert!(output.status.success() && said.contains("1 passed"), "{name}: {said}");
}

/// How things stand, as a window would be told.
fn unfinished() -> Option<String> {
    let Reply::Diagnosis(reply) = answer(DiagnosisCall::State, None) else { panic!("not a state") };
    let DiagnosisReply::State(state) = *reply else { panic!("not a state") };
    state.unfinished.map(|run| run.report.unwrap_or_default())
}

#[test]
fn a_panic_leaves_a_report_that_the_next_start_offers() {
    let home = tempfile::tempdir().expect("a folder");
    run("program_that_fails", home.path());
    let logs = home.path().join("logs");
    let names: Vec<String> = std::fs::read_dir(&logs)
        .expect("the folder of the logs")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let report = names.iter().find(|name| name.starts_with("crash-")).expect("a report");
    let report = std::fs::read_to_string(logs.join(report)).expect("the report");
    assert!(report.contains("panic in thread worker at"), "{report}");
    assert!(report.contains("tests/diagnosis.rs") || report.contains(r"tests\diagnosis.rs"), "{report}");
    assert!(!report.contains("secret"), "what a panic quotes is hidden: {report}");
    let log = std::fs::read_to_string(logs.join("decker.log")).expect("the log");
    assert!(log.contains("ERROR"), "{log}");
    run("program_after_the_failure", home.path());
}

#[test]
fn the_lines_of_a_window_are_in_the_log_at_their_time() {
    let home = tempfile::tempdir().expect("a folder");
    run("program_with_a_window", home.path());
    let log = std::fs::read_to_string(home.path().join("logs/decker.log")).expect("the log");
    let line = log.lines().find(|line| line.contains("window::page")).expect("the line");
    assert!(line.starts_with("2026-01-01T00:00:00.007Z ERROR"), "{line}");
    assert!(line.contains(" main window::page: ") && !line.contains("secret"), "{line}");
    assert!(!log.contains("a detail"), "a detail waits for the debug mode: {log}");
}

#[test]
#[ignore = "run by the tests above"]
fn program_that_fails() {
    start("decker-write", Start { app: true, ..Start::default() });
    let failed = std::thread::Builder::new().name("worker".into()).spawn(|| panic!("no block `secret`"));
    assert!(failed.expect("a thread").join().is_err());
    // Without the proper end: as if the system had ended it.
}

#[test]
#[ignore = "run by the tests above"]
fn program_after_the_failure() {
    start("decker-write", Start { app: true, ..Start::default() });
    let report = unfinished().expect("the failure is known");
    assert!(Path::new(&report).is_file(), "{report}");
    answer(DiagnosisCall::Seen, None);
    assert_eq!(unfinished(), None);
    decker_host::diagnosis::end();
}

#[test]
#[ignore = "run by the tests above"]
fn program_with_a_window() {
    start("decker-write", Start::default());
    let line = |level, message: &str| WindowLine {
        at: 1_767_225_600_007,
        level,
        module: "page".into(),
        message: message.into(),
    };
    let lines = vec![line(LineLevel::Error, "cannot read \"secret\""), line(LineLevel::Debug, "a detail")];
    assert_eq!(answer(DiagnosisCall::Log { window: "main".into(), lines }, None), Reply::Done);
}
