//! What goes wrong, kept where a person can find it and send it back: the log file, and
//! the facts of "Copy diagnostics".
//!
//! An app that fails without a word is the worst kind of failure to help with from afar.
//! So the apps write what goes wrong to a log file in the config folder of decker
//! (`logs/decker.log`: `~/.config/decker/logs` on Linux, `%APPDATA%\decker\logs` on
//! Windows), and "Copy diagnostics" (Help menu) puts on the clipboard what is needed to
//! read a report: the version, the system, the toolchain the programs were built with,
//! where the files are, and the last problems ([`About`]).
//!
//! What is written: the calls a window reports as failed (through [`Call::Log`]), the
//! problems of a page (an error thrown, a call that could not be made), and a panic of the
//! Rust side (see [`log_panics`]). Never the text of a document.
//!
//! [`Call::Log`]: crate::Call::Log

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many of the last problems are kept in memory, for "Copy diagnostics".
const KEPT: usize = 40;

/// The size past which the log starts again (the old one is kept once, as `decker.old.log`):
/// a log nobody reads must not fill a disk.
const LOG_LIMIT: u64 = 1_000_000;

/// The name of the log file, in the `logs` folder of the config folder.
const LOG_FILE: &str = "decker.log";

/// The facts a report of a problem needs, gathered by the Rust side: what the window
/// itself knows (its web view, the keys it saw) is added by the window. Answers
/// [`Call::About`](crate::Call::About).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct About {
    /// The version of decker: `0.1.0`.
    pub version: String,
    /// The program that answers: `decker-write`, `decker serve`…
    pub program: String,
    /// The system: `windows`, `linux`, `macos`.
    pub os: String,
    /// The processor: `x86_64`, `aarch64`.
    pub arch: String,
    /// What the program was built with: `gnu` (MinGW on Windows), `msvc` (Visual Studio),
    /// or empty for the usual one of the system.
    pub toolchain: String,
    /// The config folder of decker (settings, dictionaries, logs); `None` when the system
    /// gives no home folder.
    pub config_folder: Option<String>,
    /// The log file; `None` when there is no config folder.
    pub log_file: Option<String>,
    /// Where the working folders of open `.dkw` and `.dks` files are.
    pub working_folders: String,
    /// The last problems, the oldest first, each with its time.
    pub problems: Vec<String>,
}

/// The program that writes the log, set once by the app (see [`set_program`]).
static PROGRAM: OnceLock<String> = OnceLock::new();

/// The last problems, in memory: what "Copy diagnostics" lists.
static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Names the program in the log and in [`About`]: `decker-write`. Called once, when the
/// app starts; later calls change nothing.
pub fn set_program(name: &str) {
    let _ = PROGRAM.set(name.to_string());
}

/// The program named by [`set_program`], `decker` when none was.
fn program() -> &'static str {
    PROGRAM.get().map_or("decker", String::as_str)
}

/// The log file: `logs/decker.log` in the config folder; `None` without a config folder.
pub fn log_file() -> Option<PathBuf> {
    decker_spell::config_folder().map(|folder| folder.join("logs").join(LOG_FILE))
}

/// Keeps a problem: in memory for [`About`], and at the end of the log file. Writing the
/// log may fail (a full disk, a folder that cannot be made): the problem is then only in
/// memory, since there is nowhere left to say so.
pub fn note(problem: &str) {
    let line = format!("{} {}: {}", timestamp(SystemTime::now()), program(), problem.trim());
    keep(line.clone());
    if let Some(file) = log_file() {
        let _ = append(&file, &line);
    }
}

/// Keeps a line among the last problems, forgetting the oldest past [`KEPT`].
fn keep(line: String) {
    if let Ok(mut recent) = RECENT.lock() {
        if recent.len() == KEPT {
            recent.pop_front();
        }
        recent.push_back(line);
    }
}

/// Adds a line to the log, starting it again when it has grown too large.
fn append(file: &std::path::Path, line: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if std::fs::metadata(file).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        std::fs::rename(file, file.with_file_name("decker.old.log"))?;
    }
    let mut log = OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(log, "{line}")
}

/// Writes a panic of the Rust side to the log as well as where Rust says it (the
/// terminal, which an app started from the Start menu does not have).
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(&format!("panic: {info}"));
        before(info);
    }));
}

/// The facts of this program and the last problems: see [`About`].
pub fn about(working_folders: &std::path::Path) -> About {
    let toolchain = if cfg!(target_env = "gnu") {
        "gnu"
    } else if cfg!(target_env = "msvc") {
        "msvc"
    } else {
        ""
    };
    let path = |path: PathBuf| path.to_string_lossy().into_owned();
    About {
        version: env!("CARGO_PKG_VERSION").to_string(),
        program: program().to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        toolchain: toolchain.to_string(),
        config_folder: decker_spell::config_folder().map(path),
        log_file: log_file().map(path),
        working_folders: working_folders.to_string_lossy().into_owned(),
        problems: RECENT.lock().map(|recent| recent.iter().cloned().collect()).unwrap_or_default(),
    }
}

/// A moment as the log writes it, in UTC: `2026-12-22T14:05:09Z`. Written by hand, from
/// the seconds since 1970, to need no date library for one line.
fn timestamp(moment: SystemTime) -> String {
    let seconds = moment.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_date(days);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// The year, month and day of a number of days since 1970-01-01: the method of Howard
/// Hinnant's `civil_from_days` (eras of 400 years, years starting in March).
fn civil_date(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_moment_is_written_in_utc() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        // 2024-02-29 (a leap day) at 12:34:56.
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_709_210_096)), "2024-02-29T12:34:56Z");
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_798_761_599)), "2026-12-31T23:59:59Z");
    }

    #[test]
    fn the_log_starts_again_when_it_is_too_large() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("logs").join(LOG_FILE);
        append(&file, "first").unwrap();
        std::fs::write(&file, vec![b'x'; usize::try_from(LOG_LIMIT).unwrap() + 1]).unwrap();
        append(&file, "after").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "after\n");
        assert!(file.with_file_name("decker.old.log").exists());
    }

    #[test]
    fn the_facts_name_the_system_and_the_last_problems() {
        // `keep`, not `note`: a test must not write to the person's log.
        keep("a call failed: no such session".to_string());
        let about = about(std::path::Path::new("open"));
        assert_eq!(about.os, std::env::consts::OS);
        assert!(about.problems.iter().any(|problem| problem.ends_with("a call failed: no such session")));
        assert_eq!(about.version, env!("CARGO_PKG_VERSION"));
    }
}
