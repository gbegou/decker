//! The apps among themselves: asking an errand of the others, and the one decker Library.
//!
//! The windows of the libraries belong to one program, `decker-library`, which runs once
//! whoever starts it: the menu of the system, the command `decker bibliography`, a button in
//! decker Write. So a file has one window, and two windows never write it in turns.
//! [`take_turn`] is how a second start finds the first.

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use decker_host::pipes::Remote;
use decker_host::{Errand, ErrandDone, Neighbors, Shown};
use decker_session::MasterKind;
use serde_json::json;

use super::reach::Reach;
use super::{place, Asked, Given};

/// How long an app may take for an errand. Putting an entry in a long document takes longest.
const PATIENCE: Duration = Duration::from_secs(10);

/// How long a second start waits for the first to have its door open.
const STARTING: Duration = Duration::from_secs(20);

/// The other apps that are running.
pub struct Apps {
    /// The connections with them.
    reach: Mutex<Reach>,
    /// The name of this app's own door.
    own: Option<String>,
}

impl Apps {
    /// The apps but the one whose door has this name.
    #[must_use]
    pub fn besides(own: Option<String>) -> Apps {
        Apps { reach: Mutex::default(), own }
    }

    /// The connections with those that run now.
    fn running(&self) -> Vec<Arc<Remote>> {
        self.reach.lock().unwrap_or_else(PoisonError::into_inner).apps_besides(self.own.as_deref())
    }
}

/// Asks an errand of an app.
pub(super) fn run_errand(app: &Remote, errand: &Errand) -> ErrandDone {
    let since = Instant::now();
    let answer = app.call_while(json!(Asked::Errand(errand.clone())), || since.elapsed() < PATIENCE);
    match answer.map(serde_json::from_value) {
        Some(Ok(Given::Errand(done))) => done,
        // It ended meanwhile, or is another version of decker.
        _ => ErrandDone::NotHere,
    }
}

impl Neighbors for Apps {
    fn ask(&self, errand: &Errand) -> Vec<ErrandDone> {
        self.running().iter().map(|app| run_errand(app, errand)).collect()
    }

    fn start(&self, shown: &Shown) -> Result<(), String> {
        start(shown)
    }
}

/// The name of the program of the libraries in its folder.
fn program() -> String {
    format!("decker-library{}", std::env::consts::EXE_SUFFIX)
}

/// Where the program of the libraries may be, given where this one is: beside it, or in the
/// bundle `decker Library.app` beside this one's bundle.
fn places(own: &Path) -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = own.parent() {
        places.push(folder.join(program()));
        // decker Write.app/Contents/MacOS/decker-write → decker Library.app/Contents/MacOS/decker-library
        if let Some(apps) = folder.parent().and_then(Path::parent).and_then(Path::parent) {
            places.push(apps.join("decker Library.app").join("Contents").join("MacOS").join(program()));
        }
    }
    places
}

/// The arguments that show a library: what [`shown_by`] reads.
fn arguments(shown: &Shown) -> Vec<std::ffi::OsString> {
    let mut arguments: Vec<std::ffi::OsString> = vec![shown.kind.word().into()];
    arguments.extend(shown.path.iter().map(|path| path.clone().into_os_string()));
    if let Some(from) = &shown.from {
        arguments.push("--from".into());
        arguments.push(from.clone().into_os_string());
    }
    arguments
}

/// Reads the arguments of the program of the libraries: `bibliography` or `notations`, then a
/// file, which alone tells what it is by its end. `None` when they name nothing: the program
/// then shows its start screen.
#[must_use]
pub fn shown_by(arguments: impl IntoIterator<Item = std::ffi::OsString>) -> Option<Shown> {
    let mut shown = Shown { kind: MasterKind::Bibliography, path: None, from: None };
    let mut said = false;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let word = argument.to_string_lossy();
        if let Some(kind) = MasterKind::of_word(&word) {
            (shown.kind, said) = (kind, true);
        } else if word == "--from" {
            shown.from = arguments.next().map(PathBuf::from);
        } else if !word.starts_with('-') {
            let path = PathBuf::from(&argument);
            if !said && path.extension().is_some_and(|end| end.eq_ignore_ascii_case("toml")) {
                shown.kind = MasterKind::Notations;
            }
            // A second start has another folder than the program that will open the file.
            shown.path = Some(std::path::absolute(&path).unwrap_or(path));
            said = true;
        }
    }
    said.then_some(shown)
}

/// Starts the program of the libraries on one. When it runs already, it hands the request over
/// and ends by itself.
///
/// # Errors
///
/// A sentence when it is not installed or the system refuses.
pub fn start(shown: &Shown) -> Result<(), String> {
    let own = std::env::current_exe().and_then(|own| own.canonicalize()).map_err(|error| error.to_string())?;
    let looked = places(&own);
    let Some(found) = looked.iter().find(|place| place.is_file()) else {
        let looked: Vec<String> = looked.iter().map(|place| place.display().to_string()).collect();
        return Err(format!("Could not find decker Library (looked for {}). Reinstall decker.", looked.join(" and ")));
    };
    let mut command = Command::new(found);
    command.args(arguments(shown));
    if decker_host::diagnosis::debug_is_on() {
        command.arg("--debug");
    }
    // It lives on its own, in no terminal.
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start decker Library: {}.", decker_disk::why(found, &error)))?;
    // Waited for when it ends, so that it leaves nothing behind.
    thread::spawn(move || log::debug!("the decker Library started here ended: {:?}", child.wait()));
    Ok(())
}

/// The sign that this program is the one that has the windows of the libraries. Keep it until
/// the program ends: the system takes the lock back then, however it ends.
#[derive(Debug)]
pub struct Turn {
    /// The file that is locked.
    _lock: File,
}

/// Becomes the one program of the libraries, or hands `shown` to the one that runs and gives
/// `None`: the caller then ends.
///
/// # Errors
///
/// What the system says when the lock cannot be made.
pub fn take_turn(shown: Option<&Shown>) -> io::Result<Option<Turn>> {
    take_turn_in(&place::folder(), shown, STARTING)
}

/// Does the work of [`take_turn`] with the lock in a given folder.
fn take_turn_in(folder: &Path, shown: Option<&Shown>, patience: Duration) -> io::Result<Option<Turn>> {
    place::private(folder)?;
    let lock = File::options().create(true).write(true).truncate(false).open(folder.join("library.lock"))?;
    let since = Instant::now();
    let apps = Apps::besides(None);
    // The window it had last, when nothing is named.
    let any = Shown { kind: MasterKind::Bibliography, path: None, from: None };
    let errand = Errand::Show(shown.cloned().unwrap_or(any));
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Some(Turn { _lock: lock })),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(error),
        }
        let running = apps.reach.lock().unwrap_or_else(PoisonError::into_inner).connected(&place::running_at(folder));
        if running.iter().any(|app| run_errand(app, &errand) == ErrandDone::Shown) {
            return Ok(None);
        }
        // The other is starting and has no door yet, or is ending and leaves the lock soon.
        if since.elapsed() > patience {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "decker Library runs already and does not answer"));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use decker_host::{Area, Host};

    use super::*;
    use crate::link::door;

    #[test]
    fn a_library_is_named_by_words_or_by_its_file() {
        let read = |words: &[&str]| shown_by(words.iter().map(std::ffi::OsString::from));
        assert_eq!(read(&[]), None);
        assert_eq!(read(&["--debug"]), None);
        assert_eq!(read(&["notations"]).map(|one| (one.kind, one.path)), Some((MasterKind::Notations, None)));
        let file = read(&["my.toml"]).expect("a file");
        assert!(file.kind == MasterKind::Notations && file.path.is_some_and(|path| path.is_absolute()));
        let whole = Shown {
            kind: MasterKind::Bibliography,
            path: Some(std::env::temp_dir().join("a b.bib")),
            from: Some(std::env::temp_dir().join("paper")),
        };
        assert_eq!(shown_by(arguments(&whole)), Some(whole));
    }

    #[test]
    fn the_program_is_beside_the_others_and_in_its_bundle_on_a_mac() {
        let found = places(Path::new("/Applications/decker Write.app/Contents/MacOS/decker-write"));
        assert!(found[0].starts_with("/Applications/decker Write.app/Contents/MacOS"));
        assert!(found[1].starts_with("/Applications/decker Library.app/Contents/MacOS"));
    }

    #[test]
    fn a_second_start_shows_the_window_of_the_first() {
        let home = tempfile::tempdir().expect("a folder");
        let folder = home.path().join("run");
        let soon = Duration::from_millis(300);
        let first = take_turn_in(&folder, None, soon).expect("locked").expect("the first");
        let shown = Shown { kind: MasterKind::Notations, path: Some("/a.toml".into()), from: None };
        // The first has no door yet: the second waits, then says so.
        let late = take_turn_in(&folder, Some(&shown), soon).expect_err("nobody answers");
        assert_eq!(late.kind(), io::ErrorKind::TimedOut);
        let host = Host::new(|_| {}).with_area(Area::at(&home.path().join("open")));
        let (told, asked) = channel();
        host.on_show(move |one| drop(told.send(one.clone())));
        let door = door::open_in(&host, &folder).expect("open");
        assert!(take_turn_in(&folder, Some(&shown), soon).expect("answered").is_none());
        assert_eq!(asked.try_recv(), Ok(shown));
        drop((first, door));
        assert!(take_turn_in(&folder, None, soon).expect("free").is_some());
    }
}
