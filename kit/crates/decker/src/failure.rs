//! When the thread that draws the windows fails: the app cannot go on, and must not vanish.
//!
//! The report of the failure is written by `decker_host::diagnosis` as for any panic. Here the
//! app is then started again, once: the new one finds the mark of the old, says that decker met a
//! problem, and offers the report; the session offers the work that was not saved. An app that
//! fails again right after is left closed, with the reason in a small window of the system.
//!
//! One failure is no mistake of decker: Linux without a display (over ssh, on a server). It is looked
//! for before a window is asked for ([`need_display`]). When a display is named and does not answer,
//! the library of the windows panics: the person is told the same sentence, and the panic is only in
//! the log.

use std::ffi::OsString;
use std::panic::PanicHookInfo;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::ThreadId;

use decker_host::diagnosis::{self, quiet, AFTER_CRASH};

use decker_mode::{App, Start};

/// The options that say an app is run by another through pipes (decker Talk by decker Stage):
/// started again it would have nobody to talk to.
const JOINED: &str = "--follow";

/// Ends an app that has no display to open its window on, with the reason. For Linux: the other
/// systems always have one.
pub fn need_display(app: App) {
    if cfg!(target_os = "linux") && !has_display(|name| std::env::var_os(name)) {
        log::error!("no display: neither DISPLAY nor WAYLAND_DISPLAY is set");
        end_without_display(app);
    }
}

/// Whether the variables of the system name a display.
fn has_display(variable: impl Fn(&str) -> Option<OsString>) -> bool {
    let named = |name: &str| variable(name).filter(|value| !value.is_empty());
    // `GDK_BACKEND` may ask for a display of another kind. Without `WAYLAND_DISPLAY`, a program of
    // Wayland tries the display named `wayland-0`.
    let usual = || named("XDG_RUNTIME_DIR").is_some_and(|folder| Path::new(&folder).join("wayland-0").exists());
    ["DISPLAY", "WAYLAND_DISPLAY", "GDK_BACKEND"].into_iter().any(|name| named(name).is_some()) || usual()
}

/// Tells that there is no display, and ends the app.
fn end_without_display(app: App) -> ! {
    tell(&no_display(app));
    // The reason was told: the next start need not say that this one failed.
    diagnosis::end();
    std::process::exit(1);
}

/// What the library of the windows says, as it panics, when Linux has no display for it.
const NO_DISPLAY: &str = "Failed to initialize gtk";

/// Keeps the text of the panic for want of a display out of the terminal. To be called before the
/// reports of the panics are set up: they pass each panic on to this once it is in the log.
pub fn hide_no_display() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !is_no_display(info) {
            print(info);
        }
    }));
}

/// Whether a panic is the one for want of a display.
fn is_no_display(info: &PanicHookInfo) -> bool {
    let payload = info.payload();
    let made = payload.downcast_ref::<String>().map(String::as_str);
    made.or_else(|| payload.downcast_ref::<&str>().copied()).is_some_and(|said| said.starts_with(NO_DISPLAY))
}

/// What a person is told then.
fn no_display(app: App) -> String {
    format!(
        "Could not start {}: no display was found. This is usual over ssh or on a server. Start it from \
         the desktop of the computer.",
        app.name()
    )
}

/// Watches for a panic of the thread that calls it, which is the one that draws. `asked` is what
/// the app was started with, to start it again.
pub fn watch_main_thread(asked: Start) {
    let main: ThreadId = std::thread::current().id();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // First the report is written.
        before(info);
        if std::thread::current().id() != main {
            return;
        }
        if is_no_display(info) {
            end_without_display(asked.app);
        }
        start_again(&asked);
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
    let sentence = &decker_words::told(sentence);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_is_named_by_the_variables_of_the_system() {
        let folder = tempfile::tempdir().expect("a folder");
        let runtime = folder.path().to_str().expect("a name").to_string();
        let with = |set: &[(&str, &str)]| {
            has_display(|name| set.iter().find(|(known, _)| *known == name).map(|(_, value)| OsString::from(value)))
        };
        assert!(with(&[("DISPLAY", ":0")]));
        assert!(with(&[("WAYLAND_DISPLAY", "wayland-1")]));
        assert!(!with(&[]) && !with(&[("DISPLAY", "")]));
        assert!(!with(&[("XDG_RUNTIME_DIR", &runtime)]));
        std::fs::write(folder.path().join("wayland-0"), "").expect("written");
        assert!(with(&[("XDG_RUNTIME_DIR", &runtime)]));
    }

    #[test]
    fn a_missing_display_is_told_from_the_other_failures() {
        // What tao 0.38 says (`platform_impl/linux/event_loop.rs`), and a mistake of decker.
        let met = |sentence: &'static str| {
            let (heard, hears) = std::sync::mpsc::channel();
            let before = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = heard.send(is_no_display(info));
            }));
            let _ = std::panic::catch_unwind(|| std::panic::panic_any(sentence.to_string()));
            std::panic::set_hook(before);
            hears.recv().expect("the panic was heard")
        };
        assert!(met("Failed to initialize gtk backend!: BoolError { message: \"Failed to initialize GTK\" }"));
        assert!(!met("index out of bounds: the len is 3 but the index is 3"));
        assert!(no_display(App::Library).starts_with("Could not start decker Library: no display was found."));
    }
}
