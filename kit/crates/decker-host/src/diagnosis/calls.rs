//! What a window asks for a diagnosis, and the answers.
//!
//! These calls are apart from the others. They are answered by the program the window belongs
//! to even when its sessions are in another program (decker Talk presenting for decker Stage),
//! they wait for no other call, and they are neither counted nor logged. The window's own lines
//! of the log come through here too ([`DiagnosisCall::Log`]).

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::crash::Unfinished;
use super::{bundle, crash, facts, journal, mode, private, report};
use crate::host::Host;
use crate::messages::Reply;

/// How much a line of the log matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS, JsonSchema)]
pub enum LineLevel {
    /// Something failed.
    Error,
    /// Something is not as it should be.
    Warn,
    /// A main event.
    Info,
    /// A detail, written in debug mode only.
    Debug,
    /// A smaller detail (each key, each movement), written in debug mode only.
    Trace,
}

/// A line a window adds to the log.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS, JsonSchema)]
pub struct WindowLine {
    /// When it happened, in milliseconds since 1970: the lines come some time after.
    #[ts(type = "number")]
    pub at: u64,
    /// How much it matters.
    pub level: LineLevel,
    /// The part of the window that says it: `keys`, `calls`, `page`.
    pub module: String,
    /// What happened.
    pub message: String,
}

/// What a window asks for a diagnosis.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum DiagnosisCall {
    /// Add these lines to the log. Answered by [`Reply::Done`].
    Log {
        /// The window: `main`, `audience`, `panel-notations-3`.
        window: String,
        /// The lines, the oldest first.
        lines: Vec<WindowLine>,
    },
    /// How things stand: answered by [`DiagnosisReply::State`], as the calls that change them.
    State,
    /// Switch the debug mode on or off, until it is switched again.
    SetDebug {
        /// Whether it is on.
        on: bool,
    },
    /// Start recording a problem, or end the recording.
    Record {
        /// Whether to start.
        on: bool,
    },
    /// The text of the diagnostics. Answered by [`DiagnosisReply::Text`].
    Text {
        /// What the window says of itself, one line each.
        page: String,
    },
    /// Write the file of the diagnostics. Answered by [`Reply::Path`], the file written.
    Save {
        /// Where: a `.zip`, or a `.txt` for the text alone.
        path: String,
        /// What the window says of itself, one line each.
        page: String,
        /// Whether the pictures of the recording go in: they show the document.
        pictures: bool,
    },
    /// Open the web inspector of a window. Answered by [`Reply::Done`].
    Inspect {
        /// The window, by its name in the app: `main`, `audience`, `panel-notations-3`.
        window: String,
    },
    /// The person has seen that the last run did not end properly.
    Seen,
}

/// The answers to a [`DiagnosisCall`] that are not a plain reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum DiagnosisReply {
    /// How things stand.
    State(DiagnosisState),
    /// The text of the diagnostics.
    Text(String),
}

/// How the debug mode, the recording and the last run stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct DiagnosisState {
    /// Whether the debug mode is on.
    pub debug: bool,
    /// Whether the text of the document may be logged (`DECKER_DEBUG=text`).
    pub text: bool,
    /// The log file that says the most now; `None` without a settings folder.
    pub log_file: Option<String>,
    /// Whether a problem is being recorded.
    pub recording: bool,
    /// How many pictures of the windows the last recording took.
    pub pictures: usize,
    /// The last run of this program, when it did not end properly and the person was not told.
    pub unfinished: Option<Unfinished>,
}

/// How things stand now.
fn state() -> DiagnosisState {
    DiagnosisState {
        debug: mode::is_on(),
        text: mode::with_text(),
        log_file: journal::file().map(|file| file.to_string_lossy().into_owned()),
        recording: bundle::is_recording(),
        pictures: bundle::pictures().len(),
        unfinished: crash::before(),
    }
}

/// A [`DiagnosisReply::State`] as a reply.
fn state_reply() -> Reply {
    Reply::Diagnosis(Box::new(DiagnosisReply::State(state())))
}

/// Answers a window. `host` holds the documents this program has open; none when it presents
/// those of another program.
pub fn answer(call: DiagnosisCall, host: Option<&Host>) -> Reply {
    match call {
        DiagnosisCall::Log { window, lines } => {
            for line in lines {
                // A window describes the document without its text; an error of the page may quote it.
                let message = private::sentence(&line.message);
                let at = UNIX_EPOCH.checked_add(Duration::from_millis(line.at)).unwrap_or_else(SystemTime::now);
                journal::write_at(at, line.level.into(), &window, &format!("window::{}", line.module), &message);
            }
            Reply::Done
        }
        DiagnosisCall::State => state_reply(),
        DiagnosisCall::SetDebug { on } => match mode::set(on) {
            Ok(()) => state_reply(),
            Err(why) => Reply::Failed(why),
        },
        DiagnosisCall::Record { on } => {
            if on {
                bundle::start();
            } else {
                bundle::stop();
            }
            state_reply()
        }
        DiagnosisCall::Text { page } => Reply::Diagnosis(Box::new(DiagnosisReply::Text(report::text(host, &page)))),
        DiagnosisCall::Save { path, page, pictures } => {
            let text = report::text(host, &page);
            bundle::save(Path::new(&path), &text, pictures).map_or_else(Reply::Failed, |()| Reply::Path(path))
        }
        DiagnosisCall::Inspect { window } => match facts::platform() {
            Some(platform) => (platform.inspect)(&window).map_or_else(Reply::Failed, |()| Reply::Done),
            None => Reply::Failed("The inspector is the browser's own here.".to_string()),
        },
        DiagnosisCall::Seen => {
            crash::seen();
            state_reply()
        }
    }
}

impl From<LineLevel> for log::Level {
    fn from(level: LineLevel) -> log::Level {
        match level {
            LineLevel::Error => log::Level::Error,
            LineLevel::Warn => log::Level::Warn,
            LineLevel::Info => log::Level::Info,
            LineLevel::Debug => log::Level::Debug,
            LineLevel::Trace => log::Level::Trace,
        }
    }
}
