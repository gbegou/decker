//! The files the system hands to an app that runs already.
//!
//! macOS names the files a person opens in the Finder in a message to the app, never on its command
//! line, and it goes on doing so while the app runs. The other systems start the program again with
//! the file on its command line, so there nothing comes this way.
//!
//! ```text
//! macOS ── RunEvent::Opened ──▶ FromSystem ──▶ keep(): waits in Handed ── event "handed" ──▶ the page
//! the page ── invoke("take_handed") ──▶ opens the first when its window shows nothing yet
//!          ── invoke("open_another") ──▶ the app, started once more, for each of the others
//! ```
//!
//! The page decides, because only it knows whether its window is free (`ui/src/backend/handed.ts`).
//! A second document gets a program of its own, as on the other systems. decker Library, which has
//! a window for each file in one program, opens them itself (`apps/library.rs`).

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use decker_mcp::link::program;
use decker_mode::Start;
use tauri::{AppHandle, Emitter, Manager, State};

/// The name of the event that tells the page that a file waits.
const HANDED: &str = "handed";

/// What the system hands over, before the app sees it: kept until the app is set up, and without
/// what the app was started with.
pub struct FromSystem {
    /// The words of the command line as files. macOS takes them for files to open and hands them
    /// over too: the word `write` of `decker-write write a.dkw`, and `a.dkw`, which the app opens
    /// by itself. To open them again would start one program after another without end.
    started_with: Vec<PathBuf>,
    /// The files that came before the app was set up; `None` once it is.
    early: Option<Vec<PathBuf>>,
}

impl FromSystem {
    /// For an app started with these arguments.
    pub fn new(arguments: impl Iterator<Item = OsString>) -> FromSystem {
        let started_with = arguments.filter_map(|word| std::path::absolute(word).ok()).collect();
        FromSystem { started_with, early: Some(Vec::new()) }
    }

    /// The app is set up: gives the files that came before.
    pub fn ready(&mut self) -> Vec<PathBuf> {
        self.early.take().unwrap_or_default()
    }

    /// The system hands files over: gives those to open now.
    // Only macOS hands files over; the tests run on every system.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn take(&mut self, files: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
        let (known, files): (Vec<_>, Vec<_>) = files.partition(|file| self.started_with.contains(file));
        if !known.is_empty() {
            log::debug!("handed over, but on the command line already: {known:?}");
        }
        match &mut self.early {
            Some(early) => {
                early.extend(files);
                Vec::new()
            }
            None => files,
        }
    }
}

/// The files that wait for the page.
#[derive(Default)]
pub struct Handed(Mutex<Vec<String>>);

/// Keeps a file for the page, and tells it.
// It is given to `shell::run_opening`, which gives the file away.
#[allow(clippy::needless_pass_by_value)]
pub fn keep(app: &AppHandle, file: PathBuf) {
    let waiting = app.state::<Handed>();
    waiting.0.lock().unwrap_or_else(PoisonError::into_inner).push(file.to_string_lossy().into_owned());
    // A page that does not listen yet asks when it does.
    let _ = app.emit(HANDED, ());
}

/// Gives the page the files that wait, once.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn take_handed(waiting: State<'_, Handed>) -> Vec<String> {
    std::mem::take(&mut *waiting.0.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Starts the same app once more, on a file: this window shows another already.
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn open_another(asked: State<'_, Start>, path: String) -> Result<(), String> {
    let mut command = program::app(asked.app.word(), asked.app.name())?;
    command.arg(path);
    program::leave(command, asked.app.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `take` gives for files named by their paths.
    fn take(from: &mut FromSystem, files: &[&str]) -> Vec<PathBuf> {
        from.take(files.iter().map(|file| std::path::absolute(file).unwrap()))
    }

    #[test]
    fn a_file_that_comes_early_waits_until_the_app_is_set_up() {
        let mut from = FromSystem::new(std::iter::empty());
        assert!(take(&mut from, &["a.dkw", "b.dkw"]).is_empty());
        assert_eq!(from.ready().len(), 2);
        assert_eq!(take(&mut from, &["c.dkw"]).len(), 1);
        assert!(from.ready().is_empty(), "given once");
    }

    #[test]
    fn what_the_app_was_started_with_is_not_opened_again() {
        let mut from = FromSystem::new(["write", "a.dkw", "--debug"].into_iter().map(OsString::from));
        assert!(take(&mut from, &["write", "a.dkw"]).is_empty());
        assert!(from.ready().is_empty());
        assert!(take(&mut from, &["a.dkw"]).is_empty());
        assert_eq!(take(&mut from, &["b.dkw"]).len(), 1);
    }
}
