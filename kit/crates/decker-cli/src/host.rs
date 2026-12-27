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
//! recovery copy on this computer, which the next opening offers. The program ends once
//! everything it said was read, or when nobody has read anything for a while ([`PATIENCE`]): a
//! script may forget the output it holds.

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use decker_host::frame::{answer, line, Heard, Told};
use decker_host::Host;

/// How long the program stays, once its input is closed, for a script that reads nothing of what it said.
const PATIENCE: Duration = Duration::from_secs(10);

/// The arguments of `decker host`: none.
#[derive(clap::Args)]
pub struct Arguments {}

/// Runs the command: answers the calls on standard input until it is closed.
pub fn run(_: &Arguments) -> Result<(), String> {
    serve(std::io::stdin().lock(), std::io::stdout(), PATIENCE)
}

/// Reads calls, one to a line, from `input`, and writes answers and pushes, one to a
/// line, to `output`, until `input` ends. The pushes come from the threads of the
/// sessions, the answers from this one, and a thread of its own writes them, in order: a
/// script that is slow to read makes nobody wait, least of all the session that is to write
/// its recovery copy. What it has not read is kept in memory until it does. After the end of
/// `input`, that lasts as long as a line is read every `patience`.
fn serve(input: impl BufRead, output: impl Write + Send + 'static, patience: Duration) -> Result<(), String> {
    let (sender, lines) = channel::<String>();
    let (read, (done, ended)) = (Arc::new(AtomicU64::new(0)), channel());
    let counted = Arc::clone(&read);
    thread::spawn(move || {
        // Nobody listens any more when the program has ended without it.
        let _ = done.send(write_out(output, &lines, &counted));
    });
    let pushes = sender.clone();
    let host = Host::new(move |push| {
        // A client that no longer reads has gone: there is nobody to tell.
        let _ = line(&Told { push: &push }).map(|text| pushes.send(text));
    })
    .typesetting_first_elsewhere();
    let mut heard = Heard::default();
    let mut outcome = Ok(());
    for text in input.lines() {
        let text = match text {
            Ok(text) => text,
            Err(error) => {
                outcome = Err(error.to_string());
                break;
            }
        };
        if text.trim().is_empty() {
            continue;
        }
        match line(&answer(&host, &text, &mut heard)) {
            Ok(text) => {
                // The writer has ended: it says why, below.
                if sender.send(text).is_err() {
                    break;
                }
            }
            Err(message) => {
                outcome = Err(message);
                break;
            }
        }
    }
    // What was not saved is on the disk before the last lines are waited for.
    heard.close_all(&host);
    drop((host, sender));
    outcome.and(last_lines(&ended, &read, patience))
}

/// Waits until the last lines are written, and gives how that went; no longer than `patience` without a line
/// read. The thread that writes them then goes with the program.
fn last_lines(ended: &Receiver<Result<(), String>>, read: &AtomicU64, patience: Duration) -> Result<(), String> {
    loop {
        let before = read.load(Ordering::Relaxed);
        match ended.recv_timeout(patience) {
            Ok(written) => return written,
            Err(RecvTimeoutError::Timeout) if read.load(Ordering::Relaxed) != before => {}
            Err(RecvTimeoutError::Timeout) => {
                log::warn!("the script has closed its end and reads nothing: the last lines are dropped");
                return Ok(());
            }
            // The thread failed: there is nothing to wait for.
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Writes the lines as they come, each sent on at once, until nobody has more to say. `read` counts them.
fn write_out(mut output: impl Write, lines: &Receiver<String>, read: &AtomicU64) -> Result<(), String> {
    for text in lines {
        writeln!(output, "{text}").and_then(|()| output.flush()).map_err(|error| error.to_string())?;
        read.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Instant;

    /// An output that takes so many lines, each after a while, and then none.
    struct Script {
        /// The lines it still reads.
        reads: usize,
        /// How long it takes for each.
        each: Duration,
        /// What it has read.
        heard: Arc<Mutex<String>>,
    }

    impl Write for Script {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.heard.lock().expect("whole").push_str(&String::from_utf8_lossy(bytes));
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            thread::sleep(if self.reads == 0 { Duration::from_secs(3600) } else { self.each });
            self.reads = self.reads.saturating_sub(1);
            Ok(())
        }
    }

    /// Asks three things of a program whose script reads so, and gives how long it took and what was read.
    fn asked_by(reads: usize, each: Duration, patience: Duration) -> (Duration, String) {
        let heard = Arc::new(Mutex::new(String::new()));
        let started = Instant::now();
        let script = Script { reads, each, heard: Arc::clone(&heard) };
        serve("one\ntwo\nthree\n".as_bytes(), script, patience).expect("it ends well");
        let heard = heard.lock().expect("whole").clone();
        (started.elapsed(), heard)
    }

    #[test]
    fn a_script_that_holds_the_output_and_reads_nothing_does_not_keep_the_program() {
        let (took, _) = asked_by(0, Duration::ZERO, Duration::from_millis(300));
        assert!(took < Duration::from_secs(60), "{took:?}");
    }

    #[test]
    fn a_slow_script_is_told_everything() {
        // Longer in all than the patience, which is for one line.
        let (_, heard) = asked_by(3, Duration::from_millis(400), Duration::from_millis(700));
        assert_eq!(heard.lines().count(), 3, "{heard}");
    }
}
