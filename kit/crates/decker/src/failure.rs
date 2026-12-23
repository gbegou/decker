//! When the thread that draws the windows fails: the app cannot go on, and must not vanish.
//!
//! The report of the failure is written by `decker_host::diagnosis` as for any panic. Here the
//! app is then started again, once: the new one finds the mark of the old, says that decker met a
//! problem, and offers the report; the session offers the work that was not saved. An app that
//! fails again right after is left closed, with the reason in a small window of the system.

use std::process::{Command, Stdio};
use std::thread::ThreadId;

use decker_host::diagnosis::{quiet, AFTER_CRASH};

use decker_mode::Start;

/// The options that say an app is run by another through pipes (decker Talk by decker Stage):
/// started again it would have nobody to talk to.
const JOINED: &str = "--follow";

/// Watches for a panic of the thread that calls it, which is the one that draws. `asked` is what
/// the app was started with, to start it again.
pub fn watch_main_thread(asked: Start) {
    let main: ThreadId = std::thread::current().id();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // First the report is written.
        before(info);
        if std::thread::current().id() == main {
            start_again(&asked);
        }
    }));
}

/// Starts the app again after a failure, if that makes sense, or tells the person.
fn start_again(asked: &Start) {
    if asked.has(JOINED) {
        return;
    }
    let again = !asked.has(AFTER_CRASH);
    if again && crate::shell::opened() {
        if let Ok(program) = std::env::current_exe() {
            log::info!("started again after the failure");
            // The new program stands by itself: nothing of this one is passed on or waited for.
            let mut command = Command::new(program);
            command
                .args(asked.again())
                .arg(AFTER_CRASH)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if command.spawn().is_ok() {
                return;
            }
        }
    }
    tell("decker met a problem and had to close. The report is in the log folder (crash-….txt).");
}

/// Shows a sentence in a small window made by the system itself: decker's own windows cannot
/// be counted on. On a system with no such means, the sentence is only in the terminal.
pub fn tell(sentence: &str) {
    eprintln!("{sentence}");
    // A test has nobody to close the window.
    if std::env::var("DECKER_DRIVEN").is_ok_and(|driven| driven == "1") {
        return;
    }
    let mut command = if cfg!(windows) {
        let mut command = quiet("powershell");
        // The sentence is a variable of the script, not a part of it.
        let script = "Add-Type -AssemblyName PresentationFramework; [void][System.Windows.MessageBox]::Show($env:DECKER_SAID, 'decker')";
        command.args(["-NoProfile", "-NonInteractive", "-Command", script]).env("DECKER_SAID", sentence);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("osascript");
        // The sentence is an argument of the script, not a part of it.
        command.args(["-e", "on run words", "-e", "display alert (item 1 of words)", "-e", "end run", sentence]);
        command
    } else {
        let mut command = Command::new("zenity");
        command.args(["--error", "--no-markup", "--text", sentence]);
        command
    };
    let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
