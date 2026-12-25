//! `decker host`: the host protocol on standard input and output, for a script.
//!
//! The Python package (`decker-kit`, imported as `decker`) starts this command as a child
//! process and talks to it: the same calls, replies and pushes as the windows of the apps
//! and `decker serve` (`decker_host`), in the same frames (`decker_host::frame`), one JSON
//! message to a line.
//!
//! ```text
//! the script writes      {"id": 7, "call": {"type": "Save", "value": {"session": 1}}}
//! the host writes        {"id": 7, "reply": {"type": "Done"}}
//! and, on its own        {"push": {"session": 1, "event": {"type": "Saved"}}}
//! ```
//!
//! One host to a process, one client to a host: no port, no token, and nothing else can
//! connect. Only frames go to standard output; anything meant for a person (a refusal to
//! start, a log) goes to standard error. A push may come at any moment, also before the
//! answer to the call that made it happen (a session pushes its pages as soon as it has
//! them), so a client must keep what it hears until it asks. When standard input is
//! closed, the script has ended: the sessions are closed, and what was not saved stays as a
//! recovery copy on this computer, which the next opening offers.

use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};

use decker_host::frame::{answer, line, Heard, Told};
use decker_host::Host;

/// The arguments of `decker host`: none.
#[derive(clap::Args)]
pub struct Arguments {}

/// Runs the command: answers the calls on standard input until it is closed.
pub fn run(_: &Arguments) -> Result<(), String> {
    serve(std::io::stdin().lock(), std::io::stdout())
}

/// Reads calls, one to a line, from `input`, and writes answers and pushes, one to a
/// line, to `output`, until `input` ends. The pushes come from the threads of the
/// sessions, the answers from this thread: they share `output` one line at a time.
fn serve(input: impl BufRead, output: impl Write + Send + 'static) -> Result<(), String> {
    let output = Arc::new(Mutex::new(output));
    let pushed_to = Arc::clone(&output);
    let host = Host::new(move |push| {
        // A client that no longer reads has gone: there is nobody to tell.
        let _ = line(&Told { push: &push }).and_then(|text| write_line(&pushed_to, &text));
    });
    let mut heard = Heard::default();
    let mut ended = Ok(());
    for text in input.lines() {
        let text = match text {
            Ok(text) => text,
            Err(error) => {
                ended = Err(error.to_string());
                break;
            }
        };
        if text.trim().is_empty() {
            continue;
        }
        let answered = line(&answer(&host, &text, &mut heard)).and_then(|text| write_line(&output, &text));
        if let Err(message) = answered {
            ended = Err(message);
            break;
        }
    }
    heard.close_all(&host);
    ended
}

/// Writes one line and sends it on. The lock is held for that line only, so that two
/// threads never mix their lines.
fn write_line(output: &Mutex<impl Write>, text: &str) -> Result<(), String> {
    let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
    writeln!(output, "{text}").and_then(|()| output.flush()).map_err(|error| error.to_string())
}
