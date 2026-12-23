//! When the program fails: the report of a panic, and how the next start knows.
//!
//! - **A panic** (a mistake of decker met while running) is written, with where it happened
//!   and the calls that led there, in a file `crash-….txt` beside the logs. The panics of a
//!   call or of a session are caught: the person is told ([`sentence`]) and goes on.
//! - **A program that vanished** (the main thread failed, the system ended it) could say
//!   nothing. While an app runs, it holds a lock on a small file, `running/write-1234.lock`,
//!   which it removes when it ends properly. The next start finds the file with nobody holding
//!   it and offers the report ([`Unfinished`]).

use std::cell::Cell;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{clock, journal, private};

/// How many reports of a panic are kept.
const KEPT: usize = 10;

/// The option an app started again after a failure is given: once is enough.
pub const AFTER_CRASH: &str = "--after-crash";

/// A run of this app that did not end properly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Unfinished {
    /// When that run started, in UTC.
    pub started: String,
    /// The report of its panic, as a path; `None` when it left none (it was ended from
    /// outside, or the computer stopped).
    pub report: Option<String>,
}

/// The mark of this run, held until the program ends properly.
static MARK: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

/// The run before, when it did not end properly.
static BEFORE: Mutex<Option<Unfinished>> = Mutex::new(None);

thread_local! {
    /// Whether this thread met a panic since [`met_here`] was last asked.
    static MET: Cell<bool> = const { Cell::new(false) };
}

/// The last report written by this program.
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Locks a value, whatever a thread that panicked left.
fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From here on, a panic writes its report before the program does anything else.
pub(crate) fn watch_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Said for sure to be asked only where the panic was: the thread that has it.
        MET.set(true);
        let thread = std::thread::current().name().unwrap_or("-").to_string();
        let place = info.location().map(ToString::to_string).unwrap_or_default();
        let said = private::sentence(&said_by(info));
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let what = format!("panic in thread {thread} at {place}: {said}");
        let saved = save(&what, &trace);
        log::error!("{what} (report: {})", saved.as_deref().map_or("not written".into(), Path::to_string_lossy));
        before(info);
    }));
}

/// The sentence of a panic: a text written in the program, or one made when it happened.
fn said_by(info: &std::panic::PanicHookInfo) -> String {
    let payload = info.payload();
    let fixed = payload.downcast_ref::<&str>().map(ToString::to_string);
    fixed.or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// Writes the report of a panic. Gives its path; `None` when it could not be written.
fn save(what: &str, trace: &str) -> Option<PathBuf> {
    let folder = journal::folder()?;
    let run = journal::run_name().replace('#', "-");
    let file = folder.join(format!("crash-{}-{run}.txt", clock::file_stamp()));
    std::fs::create_dir_all(&folder).ok()?;
    let text = format!(
        "decker met a problem and wrote this report. The report contains no document text.\n\n{}\n{} \
         {}\n{what}\n\n{trace}\n",
        clock::timestamp(std::time::SystemTime::now()),
        journal::run_name(),
        super::facts::version(),
    );
    std::fs::write(&file, private::clean(&text)).ok()?;
    *locked(&LAST) = Some(file.clone());
    forget_oldest(&folder);
    Some(file)
}

/// The reports of a folder, the oldest first (their names start with the time).
pub(crate) fn reports(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let named = |path: &PathBuf| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("crash-"));
    let mut found: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(named).collect();
    found.sort();
    found
}

/// Removes the oldest reports past [`KEPT`].
fn forget_oldest(folder: &Path) {
    let found = reports(folder);
    for old in &found[..found.len().saturating_sub(KEPT)] {
        let _ = std::fs::remove_file(old);
    }
}

/// Whether this thread met a panic since the last time it was asked.
pub(crate) fn met_here() -> bool {
    MET.replace(false)
}

/// What a person is told after a panic that was caught.
pub(crate) fn sentence() -> String {
    match &*locked(&LAST) {
        Some(file) => format!("decker met a problem. The report is in {}.", file.display()),
        None => "decker met a problem and could not save a report.".to_string(),
    }
}

/// Marks that the program runs, and looks whether the last run of the same program ended
/// properly. `restarted` says that this start follows a failure: the program that failed may
/// not be gone yet, and is waited for a moment.
pub(crate) fn mark(program: &str, restarted: bool) {
    let Some(folder) = journal::folder().map(|folder| folder.join("running")) else { return };
    let until = Instant::now() + if restarted { Duration::from_secs(3) } else { Duration::ZERO };
    let mut found = unfinished(&folder, program);
    while found.is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
        found = unfinished(&folder, program);
    }
    if let Some(run) = &found {
        log::warn!("the last run, started {}, did not end properly", run.started);
    }
    *locked(&BEFORE) = found;
    *locked(&MARK) = held(&folder, program);
}

/// Makes the mark of this run and locks it. `None` when the disk refuses: a crash will then
/// not be known, which must not stop the program.
fn held(folder: &Path, program: &str) -> Option<(PathBuf, File)> {
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join(format!("{program}-{}.lock", std::process::id()));
    let mut file = File::create(&path).ok()?;
    file.try_lock().ok()?;
    let now = clock::timestamp(std::time::SystemTime::now());
    write!(file, "{now}\n{}\n", journal::run_name().replace('#', "-")).ok()?;
    Some((path, file))
}

/// The last run of a program whose mark nobody holds. The marks found are removed.
fn unfinished(folder: &Path, program: &str) -> Option<Unfinished> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut found: Option<Unfinished> = None;
    for path in entries.flatten().map(|entry| entry.path()) {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if !name.starts_with(&format!("{program}-")) {
            continue;
        }
        let Ok(file) = File::options().read(true).write(true).open(&path) else { continue };
        if file.try_lock().is_err() {
            continue;
        }
        // On Windows a file cannot be read through another handle while it is locked.
        drop(file);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        let mut lines = text.lines();
        let started = lines.next().unwrap_or_default().to_string();
        let run = lines.next().unwrap_or("-").to_string();
        if found.as_ref().is_none_or(|other| other.started < started) {
            let report = folder.parent().and_then(|logs| {
                let mut reports = reports(logs);
                reports.retain(|report| report.to_string_lossy().ends_with(&format!("-{run}.txt")));
                // A number of a run can come back months later: the report must be of that run.
                reports.pop().filter(|_| !run.is_empty() && run != "-")
            });
            found = Some(Unfinished { started, report: report.map(|path| path.to_string_lossy().into_owned()) });
        }
    }
    found
}

/// The run before, when it did not end properly.
pub(crate) fn before() -> Option<Unfinished> {
    locked(&BEFORE).clone()
}

/// The person has seen that the run before did not end properly: it is not said again.
pub(crate) fn seen() {
    *locked(&BEFORE) = None;
}

/// The program ends properly: its mark goes.
pub fn end() {
    if let Some((path, file)) = locked(&MARK).take() {
        log::info!("ended");
        // A file cannot be removed on Windows while it is open.
        drop(file);
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_did_not_end_is_found_once_and_one_that_runs_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let running = folder.path().join("running");
        std::fs::create_dir_all(&running).unwrap();
        std::fs::write(running.join("decker-write-1.lock"), "2026-01-01T00:00:00.000Z\nwrite-0001\n").unwrap();
        std::fs::write(running.join("decker-talk-2.lock"), "2026-01-02T00:00:00.000Z\ntalk-0002\n").unwrap();
        let report = folder.path().join("crash-2026-01-01-000100-write-0001.txt");
        std::fs::write(&report, "a panic").unwrap();
        let held = held(&running, "decker-write").unwrap();

        let found = unfinished(&running, "decker-write").unwrap();
        assert_eq!(found.started, "2026-01-01T00:00:00.000Z");
        assert_eq!(found.report, Some(report.to_string_lossy().into_owned()));
        assert_eq!(unfinished(&running, "decker-write"), None);
        assert!(held.0.exists(), "the mark of a run that goes on stays");
        assert!(running.join("decker-talk-2.lock").exists(), "another program's mark stays");
    }

    #[test]
    fn only_the_last_reports_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        for number in 0..KEPT + 3 {
            std::fs::write(folder.path().join(format!("crash-{number:02}.txt")), "").unwrap();
        }
        forget_oldest(folder.path());
        let left = reports(folder.path());
        assert_eq!(left.len(), KEPT);
        assert!(left[0].ends_with("crash-03.txt"));
    }
}
