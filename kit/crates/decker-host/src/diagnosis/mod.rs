//! Finding the cause of a problem from afar: the log, the debug mode, the diagnostics, the
//! reports of failures.
//!
//! The person who meets a problem is far from the one who can mend it, and a word processor
//! that "does nothing" says nothing. So one action of theirs (Help, Copy diagnostics; Help,
//! Record a problem) must give enough to find the cause. There is one mechanism for the three
//! apps, their windows and the command line:
//!
//! | File | What it does |
//! |---|---|
//! | `journal.rs` | the log files; every line of every part ends there |
//! | `private.rs` | takes the person's name and the text of the document out of them |
//! | `mode.rs` | the debug mode: whether everything is written |
//! | `watch.rs` | the calls and events of the host: counted, timed, logged, their panics caught |
//! | `tally.rs` | the counts of the calls |
//! | `crash.rs` | the report of a panic; how the next start knows of a failure |
//! | `facts.rs`, `shape.rs`, `doctor.rs` | the computer, the open documents, the installation |
//! | `report.rs`, `bundle.rs` | the text of the diagnostics, and the zip that holds it all |
//! | `calls.rs` | what a window may ask of all this |
//!
//! `docs/dev/diagnosing.md` is the guide: what to send, how to read a log, how to add a line.

mod bundle;
mod calls;
mod clock;
mod crash;
mod doctor;
mod facts;
mod journal;
mod mode;
mod private;
mod report;
mod shape;
mod tally;
mod watch;

pub use calls::{answer, DiagnosisCall, DiagnosisReply, DiagnosisState, LineLevel, WindowLine};
pub use crash::{end, Unfinished, AFTER_CRASH};
pub use doctor::{doctor, Check, Health};
pub use facts::{quiet, set_platform, Frame, Inspect, Platform};
pub use journal::folder as log_folder;
pub use mode::is_on as debug_is_on;
pub use private::sentence;
pub use report::diagnose;
pub use watch::for_window;

pub(crate) use watch::{noted, watched};

/// Writes the file of the diagnostics from its text: what `decker diagnose -o` does.
///
/// # Errors
///
/// A sentence, when the file cannot be written.
pub fn save_file(path: &std::path::Path, text: &str) -> Result<(), String> {
    bundle::save(path, text, false)
}

/// How a program starts its diagnosis.
#[derive(Debug, Clone, Copy, Default)]
pub struct Start {
    /// Whether `--debug` was given.
    pub debug: bool,
    /// Whether it is an app, which marks that it runs so that its next start knows if it
    /// failed. A command ends by itself and says its errors where it was started.
    pub app: bool,
    /// Whether the app was started again after a failure ([`AFTER_CRASH`]).
    pub after_crash: bool,
}

/// Starts the log, the debug mode if asked, and the watch for panics. Called first by every
/// program: before it, nothing is written.
pub fn start(program: &str, how: Start) {
    journal::begin(program);
    mode::begin(how.debug);
    crash::watch_panics();
    let debug = if debug_is_on() { ", debug mode" } else { "" };
    log::info!("started: {program} {} on {}{debug}", facts::version(), std::env::consts::OS);
    if how.app {
        crash::mark(program, how.after_crash);
    }
}
