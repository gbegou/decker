//! The log files, and the one way lines get into them.
//!
//! Every crate of decker says what it does with the macros of the `log` crate
//! (`log::info!`, `log::debug!`), and the windows send their lines through the backend
//! (`calls.rs`). All of it ends here, in the folder `logs` of the settings folder of decker
//! (`~/.config/decker/logs`, `%APPDATA%\decker\logs`):
//!
//! - `decker.log`: what goes wrong and the main events, always;
//! - `decker-debug.log`: everything, in debug mode;
//! - `recording.log`: everything, from the start to the end of "Record a problem".
//!
//! One line is one event:
//!
//! ```text
//! 2026-12-22T14:05:09.123Z WARN  write#1a2b s3 host::diagnosis: call Save failed: …
//! the time in UTC          level program#run who module         message
//! ```
//!
//! `who` is a session (`s3`), a window (`main`) or the name of a thread. A file that grows
//! past its limit is put aside once (`decker.old.log`), so the logs never take more than
//! about twice the sum of the limits. Several programs write to the same files: each line is
//! written in one go at the end, and the file is opened again about every second, so that one
//! put aside by another program is let go.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use log::{Level, Log, Metadata, Record};

use super::clock::timestamp;
use super::private::clean;

/// How many of the last problems are kept in memory, for the diagnostics.
const KEPT: usize = 40;

/// The size past which `decker.log` is put aside, in bytes.
const USUAL_LIMIT: u64 = 2_000_000;

/// The size past which `decker-debug.log` is put aside: hours of work, in debug mode.
const DETAILED_LIMIT: u64 = 20_000_000;

/// The longest message written, in characters: a whole file met in an error must not fill the log.
const LONGEST: usize = 16_000;

/// How long a file stays open before it is opened again.
const REOPEN: Duration = Duration::from_secs(1);

/// The name of the usual log.
const USUAL: &str = "decker.log";

/// The name of the detailed log.
const DETAILED: &str = "decker-debug.log";

/// The name of the log of a recording.
pub(crate) const RECORDING: &str = "recording.log";

/// The program that writes, and its files. Set once, when the program starts.
struct Journal {
    /// The program, without `decker-`, and the number of this run: `write#1a2b`.
    run: String,
    /// Where it writes. Behind a lock: every thread of the program logs.
    files: Mutex<Files>,
}

/// The files being written.
struct Files {
    /// What goes wrong and the main events.
    usual: LogFile,
    /// Everything, in debug mode.
    detailed: LogFile,
    /// Everything, while a problem is recorded.
    recording: Option<LogFile>,
}

/// The journal of this program; none until [`begin`].
static JOURNAL: OnceLock<Journal> = OnceLock::new();

/// The last problems, in memory.
static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

thread_local! {
    /// Who this thread works for: a session or a window.
    static WHO: RefCell<String> = const { RefCell::new(String::new()) };
    /// Whether this thread is writing a line now: a panic in the middle must not write one more
    /// and wait for ever for the files it holds itself.
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

/// The folder of the logs; `None` when the system gives no settings folder.
pub fn folder() -> Option<PathBuf> {
    decker_spell::settings_folder().map(|folder| folder.join("logs"))
}

/// The log that says the most now: the detailed one in debug mode, else the usual one.
pub(crate) fn file() -> Option<PathBuf> {
    folder().map(|folder| folder.join(if super::mode::is_on() { DETAILED } else { USUAL }))
}

/// The logs that are there, the usual one first, each with the one put aside before it.
pub(crate) fn files() -> Vec<PathBuf> {
    let Some(folder) = folder() else { return Vec::new() };
    let names = [USUAL, "decker.old.log", DETAILED, "decker-debug.old.log"];
    names.iter().map(|name| folder.join(name)).filter(|file| file.is_file()).collect()
}

/// Starts the journal of a program: from here on, the lines of the `log` macros are written.
/// A program that never calls it (a test, a library) writes nothing.
pub(crate) fn begin(program: &str) {
    let Some(folder) = folder() else { return };
    let short = program.trim_start_matches("decker-");
    let files = Files {
        usual: LogFile::new(folder.join(USUAL), USUAL_LIMIT),
        detailed: LogFile::new(folder.join(DETAILED), DETAILED_LIMIT),
        recording: None,
    };
    let journal = Journal { run: format!("{short}#{:04x}", std::process::id() & 0xffff), files: Mutex::new(files) };
    if JOURNAL.set(journal).is_ok() {
        // Fails when another logger is there: only a program that uses this crate in a way of
        // its own has one, and it then hears the lines.
        let _ = log::set_logger(&Hearing);
    }
}

/// The name of this run in the log: `write#1a2b`; empty before [`begin`].
pub(crate) fn run_name() -> &'static str {
    JOURNAL.get().map_or("", |journal| journal.run.as_str())
}

/// Says who this thread works for from now on: a session's thread says `s3`.
pub(crate) fn work_for(who: &str) {
    WHO.with_borrow_mut(|current| {
        if current != who {
            who.clone_into(current);
        }
    });
}

/// Who this thread works for: what [`work_for`] said, else the name of the thread.
fn who() -> String {
    let said = WHO.with_borrow(Clone::clone);
    if said.is_empty() {
        std::thread::current().name().unwrap_or("-").to_string()
    } else {
        said
    }
}

/// What receives the lines of the `log` macros.
struct Hearing;

impl Log for Hearing {
    fn enabled(&self, about: &Metadata) -> bool {
        // The libraries (Tauri, the web socket) log a lot of their own; only decker's lines are
        // wanted, and what other libraries say goes wrong.
        about.target().starts_with("decker") || about.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let module = record.target().trim_start_matches("decker_").trim_end_matches("::mod");
            write(record.level(), &who(), module, &record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Writes a line. A problem (an error, a warning) is also kept in memory for the
/// diagnostics. A disk that refuses is not reported: there is nowhere left to say it.
pub(crate) fn write(level: Level, who: &str, module: &str, message: &str) {
    write_at(SystemTime::now(), level, who, module, message);
}

/// Writes a line about something that happened at `at`: the lines of a window come together, a
/// moment after what they tell, so they stand a little lower than their time says.
pub(crate) fn write_at(at: SystemTime, level: Level, who: &str, module: &str, message: &str) {
    let Some(journal) = JOURNAL.get() else { return };
    if level > log::max_level() || WRITING.replace(true) {
        return;
    }
    let mut message: String = message.trim().chars().take(LONGEST).collect();
    if message.contains('\n') {
        // A line that goes on is indented: a line that starts with a time is a new event.
        message = message.replace('\n', "\n    ");
    }
    let said = clean(&format!("{who} {module}: {message}"));
    let line = format!("{} {level:<5} {} {said}\n", timestamp(at), journal.run);
    if level <= Level::Warn {
        keep(line.trim_end());
    }
    let mut files = locked(&journal.files);
    if level <= Level::Info {
        files.usual.append(&line);
    }
    if super::mode::is_on() {
        files.detailed.append(&line);
    }
    if let Some(recording) = &mut files.recording {
        recording.append(&line);
    }
    WRITING.set(false);
}

/// Locks, whatever a thread that panicked while holding the lock left.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps a line among the last problems, forgetting the oldest past [`KEPT`].
fn keep(line: &str) {
    let mut recent = locked(&RECENT);
    if recent.len() == KEPT {
        recent.pop_front();
    }
    recent.push_back(line.to_string());
}

/// The last problems, the oldest first.
pub(crate) fn problems() -> Vec<String> {
    locked(&RECENT).iter().cloned().collect()
}

/// Starts or ends the log of a recording. Starting empties the one before.
pub(crate) fn record(on: bool) {
    let (Some(journal), Some(folder)) = (JOURNAL.get(), folder()) else { return };
    let file = folder.join(RECORDING);
    if on {
        let _ = std::fs::remove_file(&file);
    }
    locked(&journal.files).recording = on.then(|| LogFile::new(file, DETAILED_LIMIT));
}

/// The last lines of a file, at most `lines` of them, in the order of their times: those of a
/// window come together a few times a second, a little late, and stand too low in the file. A line
/// without a time stays under the one before it. Empty when the file cannot be read.
pub(crate) fn tail(file: &Path, lines: usize) -> Vec<String> {
    let text = std::fs::read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    let mut time = "";
    let mut timed: Vec<(&str, &str)> = Vec::with_capacity(lines.min(all.len()));
    for line in &all[all.len().saturating_sub(lines)..] {
        // Times of one form sort as texts: "2026-12-22T20:41:29.594Z".
        time = line.split_once("Z ").map_or(time, |(stamp, _)| if stamp.len() == STAMP { stamp } else { time });
        timed.push((time, line));
    }
    timed.sort_by_key(|(time, _)| *time);
    timed.into_iter().map(|(_, line)| line.to_string()).collect()
}

/// The length of the time that starts a line, without its Z.
const STAMP: usize = "2026-12-22T20:41:29.594".len();

/// A file lines are added to, put aside when it is too large.
struct LogFile {
    /// Where it is.
    path: PathBuf,
    /// The size past which it is put aside.
    limit: u64,
    /// The file, open, and since when.
    open: Option<(File, Instant)>,
}

impl LogFile {
    /// A file that will be opened at the first line.
    fn new(path: PathBuf, limit: u64) -> LogFile {
        LogFile { path, limit, open: None }
    }

    /// Adds a line. A disk that refuses loses it.
    fn append(&mut self, line: &str) {
        if self.open.as_ref().is_none_or(|(_, since)| since.elapsed() >= REOPEN) {
            self.open = self.reopened().ok().map(|file| (file, Instant::now()));
        }
        if let Some((file, _)) = &mut self.open {
            // One call to the system for one line: lines of two programs do not mix.
            let _ = file.write_all(line.as_bytes());
        }
    }

    /// The file opened again, after it was put aside when it is too large.
    fn reopened(&self) -> std::io::Result<File> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        if std::fs::metadata(&self.path).is_ok_and(|about| about.len() > self.limit) {
            let _ = std::fs::rename(&self.path, self.path.with_extension("old.log"));
        }
        OpenOptions::new().create(true).append(true).open(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_too_large_is_put_aside_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("logs").join(USUAL);
        let mut log = LogFile::new(path.clone(), 10);
        log.append("a first line\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a first line\n");
        // The size is looked at when the file is opened again.
        log.open = None;
        log.append("after\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "after\n");
        assert_eq!(std::fs::read_to_string(path.with_extension("old.log")).unwrap(), "a first line\n");
    }

    #[test]
    fn the_last_lines_of_a_file_are_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.log");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert_eq!(tail(&path, 2), ["two", "three"]);
        assert_eq!(tail(&path, 9).len(), 3);
        assert!(tail(&folder.path().join("none"), 2).is_empty());
    }

    #[test]
    fn the_last_lines_are_in_the_order_of_their_times() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.log");
        let [first, second, third] =
            ["2026-12-22T20:41:29.100Z a", "2026-12-22T20:41:29.200Z b", "2026-12-22T20:41:29.300Z c"];
        std::fs::write(&path, format!("{first}\n{third}\n  under c\n{second}\n")).unwrap();
        assert_eq!(tail(&path, 9), [first, second, third, "  under c"]);
    }

    #[test]
    fn the_oldest_problem_is_forgotten() {
        for number in 0..=KEPT {
            keep(&format!("problem {number}"));
        }
        let problems = problems();
        assert_eq!(problems.len(), KEPT);
        assert!(!problems.contains(&"problem 0".to_string()));
    }
}
