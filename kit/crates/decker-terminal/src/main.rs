//! `decker.exe`, what a terminal starts on Windows.
//!
//! Windows makes a program either one with a console or one with windows. decker is both. As one
//! with a console, it would flash a black window each time an app is started from the Start menu;
//! as one with windows, a terminal would not wait for its commands, nor get their exit code, nor show
//! what they write. So the program itself (`deckerw.exe`) has windows, and this small one, which has
//! a console, hands it the commands: `decker export paper.dkw --to word` runs `deckerw.exe` with the
//! same words, shows what it writes, waits, and ends with the same code.
//!
//! - **An app** (`decker write`) is started and left: the terminal is free again, and closing it
//!   closes nothing.
//! - **A command** is tied to this program by a *job* of Windows: when an assistant's program or a
//!   script ends `decker mcp`, or the person presses Control+C, the command ends too, but not what
//!   that command started (`decker bibliography` leaves decker Library open).
//!
//! The other systems have no such difference, and do not install this program.

use std::ffi::OsString;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::thread::JoinHandle;

use decker_mode::Start;

/// The program that does everything, beside this one once installed.
const PROGRAM: &str = "deckerw.exe";

/// Hands over what was typed.
fn main() -> ExitCode {
    let mut given = std::env::args_os();
    let name = given.next().unwrap_or_default();
    let arguments: Vec<OsString> = given.collect();
    let program = std::env::current_exe().unwrap_or_default().with_file_name(PROGRAM);
    let done = match Start::read(&name, &arguments) {
        Some(start) => leave(&program, &start),
        None => wait_for(&program, &arguments),
    };
    done.unwrap_or_else(|error| {
        eprintln!("decker: Could not start {}: {error}", program.display());
        ExitCode::FAILURE
    })
}

/// Starts an app, which lives on its own, by the name the program has for it (`decker-write.exe`): the
/// taskbar tells the apps apart by it.
fn leave(program: &Path, start: &Start) -> std::io::Result<ExitCode> {
    let named = program.with_file_name(format!("{}.exe", start.app.program()));
    let mut command = Command::new(if named.is_file() { &named } else { program });
    command.args(start.again()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(|_| ExitCode::SUCCESS)
}

/// Runs a command to its end and gives its code. A file or a pipe is handed over as it is. A console is
/// not: a program with windows cannot use that of another, so what passes through is copied.
fn wait_for(program: &Path, arguments: &[OsString]) -> std::io::Result<ExitCode> {
    let (input, output, errors) = (std::io::stdin(), std::io::stdout(), std::io::stderr());
    let copied = |is_console: bool| if is_console { Stdio::piped() } else { Stdio::inherit() };
    let mut command = Command::new(program);
    command.args(arguments);
    command
        .stdin(copied(input.is_terminal()))
        .stdout(copied(output.is_terminal()))
        .stderr(copied(errors.is_terminal()));
    let mut child = command.spawn()?;
    // Kept until this program ends, however it ends: the system then closes the job.
    let _tie = tie(&child);
    // The thread that reads the keyboard is not waited for: nobody may type anything.
    drop(child.stdin.take().map(|pipe| copy(input, pipe)));
    let written =
        [child.stdout.take().map(|pipe| copy(pipe, output)), child.stderr.take().map(|pipe| copy(pipe, errors))];
    let code = child.wait()?.code().unwrap_or(1);
    for thread in written.into_iter().flatten() {
        let _ = thread.join();
    }
    // Codes of Windows have 32 bits, more than `ExitCode` holds.
    std::process::exit(code)
}

/// Copies what comes to where it goes, as it comes, in a thread of its own.
fn copy(mut from: impl Read + Send + 'static, mut to: impl Write + Send + 'static) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut piece = [0; 8192];
        while let Ok(read @ 1..) = from.read(&mut piece) {
            if to.write_all(&piece[..read]).and_then(|()| to.flush()).is_err() {
                return;
            }
        }
    })
}

/// Ties a program to this one. When the system refuses, the command only outlives a terminal that
/// is ended by force.
#[cfg(windows)]
fn tie(child: &Child) -> Option<win32job::Job> {
    use std::os::windows::io::AsRawHandle;
    let mut limits = win32job::ExtendedLimitInfo::new();
    // What the command starts in its turn is let go: decker Library stays.
    limits.limit_kill_on_job_close().limit_silent_breakaway_ok();
    let job = win32job::Job::create_with_limit_info(&limits).ok()?;
    job.assign_process(child.as_raw_handle() as isize).ok()?;
    Some(job)
}

/// This program is for Windows; elsewhere it is only compiled, with the others.
#[cfg(not(windows))]
fn tie(_child: &Child) -> Option<()> {
    None
}
