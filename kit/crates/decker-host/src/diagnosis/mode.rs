//! The debug mode: whether the very detailed log is written.
//!
//! Off, the log says what goes wrong and the main events. On, it says everything the program
//! does (each call and its duration, the keys, the focus, typesetting stage by stage), in a
//! file of its own (see `journal.rs`). It is on:
//!
//! - when the person switched it on (Help, Debug mode): a small file in the folder of the
//!   logs remembers it, for the three apps, until it is switched off;
//! - for one run, when the program is started with `--debug` or with the environment variable
//!   `DECKER_DEBUG=1`. `DECKER_DEBUG=text` also lets the text of the document in the log,
//!   which is otherwise never there; `DECKER_DEBUG=0` keeps it off whatever was chosen.

use std::sync::atomic::{AtomicBool, Ordering};

/// The variable that switches the debug mode on for one run.
const VARIABLE: &str = "DECKER_DEBUG";

/// The file that remembers that the person switched it on.
const MARK: &str = "debug-mode";

/// Whether the debug mode is on.
static ON: AtomicBool = AtomicBool::new(false);

/// Whether the text of the document may be written in the log.
static TEXT: AtomicBool = AtomicBool::new(false);

/// Whether the debug mode is on.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whether the text of the document may be written (`DECKER_DEBUG=text`).
pub(crate) fn with_text() -> bool {
    TEXT.load(Ordering::Relaxed)
}

/// Works out the mode when the program starts. `asked` says that `--debug` was given.
pub(crate) fn begin(asked: bool) {
    let variable = std::env::var(VARIABLE).unwrap_or_default();
    let remembered = super::journal::folder().is_some_and(|folder| folder.join(MARK).exists());
    let (on, text) = chosen(&variable, asked, remembered);
    TEXT.store(text, Ordering::Relaxed);
    apply(on);
}

/// Whether the mode is on and whether the text may be written, from the variable, the option
/// and what the person chose before.
fn chosen(variable: &str, asked: bool, remembered: bool) -> (bool, bool) {
    match variable.trim() {
        "" => (asked || remembered, false),
        "0" | "off" | "false" => (asked, false),
        "text" => (true, true),
        _ => (true, false),
    }
}

/// Switches the mode on or off, now and for the next runs of the apps.
pub(crate) fn set(on: bool) -> Result<(), String> {
    apply(on);
    log::info!("debug mode switched {}", if on { "on" } else { "off" });
    let Some(folder) = super::journal::folder() else { return Ok(()) };
    let mark = folder.join(MARK);
    let done = if on {
        std::fs::create_dir_all(&folder).and_then(|()| {
            std::fs::write(
                &mark,
                "Debug mode is on (Help ▸ Debug \
         mode).\n",
            )
        })
    } else if mark.exists() {
        std::fs::remove_file(&mark)
    } else {
        Ok(())
    };
    done.map_err(|error| format!("{}: {error}", mark.display()))
}

/// Makes the mode what is said: the `log` macros then skip, for the price of reading one
/// number, all that the mode does not want.
pub(crate) fn apply(on: bool) {
    ON.store(on, Ordering::Relaxed);
    log::set_max_level(if on { log::LevelFilter::Trace } else { log::LevelFilter::Info });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_the_option_and_the_choice_of_the_person_are_heard() {
        assert_eq!(chosen("", false, false), (false, false));
        assert_eq!(chosen("", true, false), (true, false));
        assert_eq!(chosen("", false, true), (true, false));
        assert_eq!(chosen("0", false, true), (false, false));
        assert_eq!(chosen("1", false, false), (true, false));
        assert_eq!(chosen("text", false, false), (true, true));
    }
}
