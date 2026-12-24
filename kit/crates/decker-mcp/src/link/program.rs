//! Starting an app from another: they are one program, started again with the word of the app.
//!
//! Each app is a process of its own, so a failure of one leaves the others as they are. Where the
//! installer gives the program a name for each app, the app is started by it, since the system tells
//! the apps apart by it: `decker-talk.exe` on Windows (the taskbar), `decker Talk.app` on a Mac (the
//! Dock).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::place;

/// The command that starts an app: `word` is what names it on a command line (`talk`), `name` what
/// a person calls it (`decker Talk`). The caller adds what it is started with.
///
/// # Errors
///
/// A sentence when the system does not say where this program is.
pub fn app(word: &str, name: &str) -> Result<Command, String> {
    let own = std::env::current_exe().map_err(|error| format!("Could not start {name}: {error}."))?;
    // The file itself, not a link to it (`/usr/local/bin/decker` on a Mac).
    let real = decker_session::full_path(&own);
    let named = [in_its_bundle(&real, word, name), by_its_name(&own, word)];
    let program = named.into_iter().flatten().find(|program| program.is_file());
    let mut command = Command::new(program.unwrap_or_else(|| still_there(own)));
    command.arg(word);
    Ok(command)
}

/// How long a command of a terminal watches the app it started. An app that cannot run (no screen, a
/// library of the system missing) ends within a fraction of it.
const WATCHED: Duration = Duration::from_secs(1);

/// How often it looks.
const LOOK: Duration = Duration::from_millis(20);

/// Starts an app and leaves it: it lives on its own, in no terminal. The debug mode of this run is
/// its too. `name` is what a person calls it.
///
/// # Errors
///
/// A sentence when the system refuses.
pub fn leave(command: Command, name: &'static str) -> Result<(), String> {
    let mut child = spawn(command, name, Stdio::null())?;
    // Waited for when it ends, so that it leaves nothing behind.
    std::thread::spawn(move || log::debug!("the {name} started here ended: {:?}", child.wait()));
    Ok(())
}

/// Starts an app from a terminal: watches it for a moment, then leaves it as [`leave`] does. An app
/// that failed meanwhile would otherwise be a command that ends well and shows nothing.
///
/// What the app says goes to a file, not to a pipe: it outlives this command, and a program that
/// writes to a pipe nobody holds any more fails.
///
/// # Errors
///
/// A sentence when the system refuses, or with what the app said when it ended in a failure.
pub fn leave_from_terminal(command: Command, name: &'static str) -> Result<(), String> {
    let folder = place::folder();
    let said = folder.join(format!("start-{}.txt", std::process::id()));
    // Without the file the app is started all the same, and what it says is lost.
    let errors = place::private(&folder).and_then(|()| File::create(&said)).map_or_else(|_| Stdio::null(), Stdio::from);
    let mut child = spawn(command, name, errors)?;
    let since = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(None) if since.elapsed() < WATCHED => std::thread::sleep(LOOK),
            Ok(ended) => break ended,
            Err(_) => break None,
        }
    };
    let words = std::fs::read(&said).unwrap_or_default();
    // The app may still hold the file: the system then removes it when the app ends.
    let _ = std::fs::remove_file(&said);
    match ended {
        Some(status) if !status.success() => {
            let words = String::from_utf8_lossy(&words).trim().to_string();
            // An app that knows why it cannot start says it in a sentence of its own.
            let told = words.starts_with("Could not start");
            Err(if told { words } else { format!("Could not start {name}: it ended at once.\n{words}") })
        }
        // It runs, or it handed over to the one that runs already.
        _ => Ok(()),
    }
}

/// Starts an app in no terminal, in the debug mode of this run, with what it says going to `errors`.
fn spawn(mut command: Command, name: &str, errors: Stdio) -> Result<Child, String> {
    if decker_host::diagnosis::debug_is_on() {
        command.arg("--debug");
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(errors);
    command
        .spawn()
        .map_err(|error| format!("Could not start {name}: {}.", decker_disk::why(command.get_program(), &error)))
}

/// The program of the bundle of an app, given the program of the bundle beside it:
/// `decker Write.app/Contents/MacOS/decker-write` gives `decker Talk.app/Contents/MacOS/decker-talk`.
/// `None` when this program is in no bundle, as on the other systems.
fn in_its_bundle(own: &Path, word: &str, name: &str) -> Option<PathBuf> {
    let bundle = own.ancestors().nth(3).filter(|folder| folder.extension().is_some_and(|end| end == "app"))?;
    let program = bundle.with_file_name(format!("{name}.app")).join("Contents").join("MacOS");
    Some(program.join(format!("decker-{word}")))
}

/// The name the program has for an app on Windows, beside this one: `decker-talk.exe`.
fn by_its_name(own: &Path, word: &str) -> Option<PathBuf> {
    cfg!(windows).then(|| own.with_file_name(format!("decker-{word}.exe")))
}

/// The program at the place this one had. Linux adds `(deleted)` to the path of a program that was
/// replaced while it ran, as an update does: the new one is at the same place.
fn still_there(own: PathBuf) -> PathBuf {
    let replaced = own.to_str().and_then(|path| path.strip_suffix(" (deleted)")).map(PathBuf::from);
    replaced.filter(|_| cfg!(target_os = "linux") && !own.exists()).unwrap_or(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_this_program_with_a_word() {
        let command = app("talk", "decker Talk").expect("a command");
        assert_eq!(Path::new(command.get_program()), std::env::current_exe().expect("this program"));
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["talk"]);
    }

    /// Not a test: a program that runs longer than it is watched, for the test below.
    #[test]
    #[ignore = "started by the test of `leave_from_terminal`"]
    fn a_program_that_stays() {
        std::thread::sleep(WATCHED * 3);
    }

    #[test]
    fn an_app_that_ends_in_a_failure_at_once_is_told_with_what_it_said() {
        let start = |arguments: &[&str]| {
            // This program of tests, which refuses an option it does not know.
            let mut command = Command::new(std::env::current_exe().expect("this program"));
            command.args(arguments);
            leave_from_terminal(command, "decker Library")
        };
        let refused = start(&["--no-such-option"]).expect_err("it failed");
        assert!(refused.starts_with("Could not start decker Library: it ended at once.\n"), "{refused}");
        assert!(refused.contains("no-such-option"), "{refused}");
        assert_eq!(start(&["--list"]), Ok(()), "one that ended well handed over");
        assert_eq!(start(&["--ignored", "a_program_that_stays"]), Ok(()), "one that runs is left");
    }

    #[test]
    fn on_a_mac_an_app_is_started_through_its_bundle() {
        let own = Path::new("/Applications/decker/decker Write.app/Contents/MacOS/decker-write");
        let found = in_its_bundle(own, "library", "decker Library").expect("a bundle");
        assert_eq!(found, Path::new("/Applications/decker/decker Library.app/Contents/MacOS/decker-library"));
        assert_eq!(in_its_bundle(Path::new("/usr/bin/decker"), "talk", "decker Talk"), None);
    }

    #[test]
    fn a_program_replaced_while_it_runs_is_at_its_place() {
        if cfg!(target_os = "linux") {
            assert_eq!(still_there("/none/decker (deleted)".into()), Path::new("/none/decker"));
        }
        let own = std::env::current_exe().expect("this program");
        assert_eq!(still_there(own.clone()), own);
    }
}
