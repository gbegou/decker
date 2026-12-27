//! The process where the Typst code of a document runs first, as it may never end.
//!
//! It is this same program, started as `decker typesetter` ([`work`]); [`Typesetters`] is this side of it: one
//! process for each document that needs it, started at the first source, and ended when a source takes too
//! long or too much memory. The next source starts another. When and why: `docs/dev/architecture/own-code.md`.
//!
//! ```text
//! this program ── a head (JSON) and the files, on its standard input ──▶ decker typesetter
//!              ◀── one byte once it is compiled, on its output ──────────
//! ```

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use decker_typeset::{Compiled, Elsewhere, Engine, Files, Rehearsal, Rehearsed};
use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// The word that starts the program as a typesetter. No command of the terminal has this name.
pub const MODE: &str = "typesetter";

/// What the typesetter answers: the source was compiled.
const DONE: u8 = 1;

/// What it answers when Typst refused the source.
const REFUSED: u8 = 2;

/// How it ends when it takes too much memory.
const TOO_MUCH: i32 = 3;

/// How often this side asks whether to go on waiting.
const EVERY: Duration = Duration::from_millis(100);

/// How often the typesetter looks at its memory.
const LOOK: Duration = Duration::from_millis(20);

/// How long a typesetter stays without anything to do.
const IDLE: Duration = Duration::from_secs(300);

/// The memory a typesetter may always take.
const LEAST: u64 = 512 * 1024 * 1024;

/// The room of the thread that typesets, as that of a session has.
const ROOM: usize = 32 * 1024 * 1024;

/// What comes before the files of a source.
#[derive(Debug, Serialize, Deserialize)]
struct Head {
    /// The source.
    source: String,
    /// The modules given with it.
    modules: Vec<(String, String)>,
    /// The folder of the document.
    folder: Option<PathBuf>,
    /// The files that follow, with their lengths.
    beside: Vec<(String, usize)>,
    /// Whether it is the document itself.
    is_document: bool,
}

/// Writes a source for the typesetter: the length of the head, the head, the files.
fn write_to(to: &mut impl Write, rehearsal: &Rehearsal<'_>) -> std::io::Result<()> {
    let head = Head {
        source: rehearsal.source.to_string(),
        modules: rehearsal.modules.iter().map(|(path, text)| ((*path).to_string(), (*text).to_string())).collect(),
        folder: rehearsal.folder.map(Path::to_path_buf),
        beside: rehearsal.beside.iter().map(|(path, content)| (path.clone(), content.len())).collect(),
        is_document: rehearsal.is_document,
    };
    let head = serde_json::to_vec(&head)?;
    to.write_all(&(head.len() as u64).to_le_bytes())?;
    to.write_all(&head)?;
    for (_, content) in &rehearsal.beside {
        to.write_all(content)?;
    }
    to.flush()
}

/// Reads what [`write_to`] wrote.
fn read_from(from: &mut impl Read) -> std::io::Result<(Head, Files)> {
    let mut length = [0; 8];
    from.read_exact(&mut length)?;
    let mut take = |length: u64| {
        let mut content = Vec::new();
        from.by_ref().take(length).read_to_end(&mut content).map(|_| content)
    };
    let head: Head = serde_json::from_slice(&take(u64::from_le_bytes(length))?)?;
    let mut files = head.folder.as_deref().map_or_else(Files::none, Files::folder);
    for (path, length) in &head.beside {
        files = files.with(path, take(*length as u64)?);
    }
    Ok((head, files))
}

/// A typesetter that runs.
struct Process {
    /// The process.
    child: Child,
    /// Where sources are written.
    input: ChildStdin,
    /// What it answers.
    answers: Receiver<u8>,
}

impl Process {
    /// Starts one.
    fn start(program: &Path) -> std::io::Result<Process> {
        let mut command = Command::new(program);
        command.arg(MODE).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            /// `CREATE_NO_WINDOW` of the Windows API.
            const NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let (Some(input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("no pipes"));
        };
        let (send, answers) = channel();
        std::thread::Builder::new().name(String::from("typesetter")).spawn(move || {
            let mut one = [0];
            while output.read_exact(&mut one).is_ok() && send.send(one[0]).is_ok() {}
        })?;
        Ok(Process { child, input, answers })
    }

    /// Has a source compiled. A process that did not come to the end of it is of no more use.
    fn compile(&mut self, rehearsal: &Rehearsal<'_>, goes_on: &dyn Fn(Duration) -> bool) -> std::io::Result<Rehearsed> {
        let started = Instant::now();
        write_to(&mut self.input, rehearsal)?;
        loop {
            match self.answers.recv_timeout(EVERY) {
                Ok(DONE) => return Ok(Rehearsed::Done),
                Ok(REFUSED) => return Ok(Rehearsed::Refused),
                Ok(_) => return Err(std::io::Error::other("the program is not a typesetter")),
                Err(RecvTimeoutError::Timeout) if goes_on(started.elapsed()) => {}
                Err(RecvTimeoutError::Timeout) => return Ok(Rehearsed::TooLong),
                Err(RecvTimeoutError::Disconnected) => {
                    let much = self.child.wait().is_ok_and(|status| status.code() == Some(TOO_MUCH));
                    return Ok(if much { Rehearsed::TooMuch } else { Rehearsed::Broken });
                }
            }
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // It may have ended already.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The typesetter of one document, when it runs. A lock: one source at a time.
type Seat = Arc<Mutex<Option<Process>>>;

/// The typesetters of the open documents.
pub struct Typesetters {
    /// The program they are started from.
    program: PathBuf,
    /// Those that run, by the folder of their document.
    running: Mutex<HashMap<Option<PathBuf>, Seat>>,
}

impl Typesetters {
    /// Started from `program`, `decker` or one that calls [`work`] too. None runs yet.
    #[must_use]
    pub fn new(program: &Path) -> Typesetters {
        Typesetters { program: program.to_path_buf(), running: Mutex::default() }
    }

    /// The seat of a document. Those whose process went away by itself are cleared.
    fn seat(&self, folder: Option<&Path>) -> Seat {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.retain(|_, seat| match seat.try_lock() {
            Ok(mut process) => process.as_mut().is_some_and(|one| matches!(one.child.try_wait(), Ok(None))),
            // It is at work.
            Err(_) => true,
        });
        Arc::clone(running.entry(folder.map(Path::to_path_buf)).or_default())
    }
}

impl Elsewhere for Typesetters {
    fn rehearse(&self, rehearsal: &Rehearsal<'_>, goes_on: &dyn Fn(Duration) -> bool) -> Rehearsed {
        let started = Instant::now();
        let seat = self.seat(rehearsal.folder);
        let mut process = seat.lock().unwrap_or_else(PoisonError::into_inner);
        // One that had nothing to do for long ends by itself, and is found gone when it is written to.
        for _ in 0..2 {
            let running = match process.take() {
                Some(running) => Ok(running),
                None => Process::start(&self.program),
            };
            let compiled = running.and_then(|mut one| Ok((one.compile(rehearsal, goes_on)?, one)));
            match compiled {
                Ok((rehearsed, one)) => {
                    if matches!(rehearsed, Rehearsed::Done | Rehearsed::Refused) {
                        *process = Some(one);
                    }
                    let what = if rehearsal.is_document { "the document" } else { "a piece of its code" };
                    log::debug!("typesetter: {what}, {rehearsed:?} in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
                    return rehearsed;
                }
                Err(error) => log::debug!("typesetter: {error}"),
            }
        }
        Rehearsed::Unavailable
    }
}

/// What the program does as a typesetter: compiles the sources it is given, one after the other, until its input
/// ends, it has nothing to do for long, or it is ended.
#[must_use]
pub fn work() -> bool {
    let (send, sources) = channel();
    // The input is read on a thread of its own, so that the end of the other program is seen even while
    // Typst runs: this one has then nobody to work for.
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Ok(source) = read_from(&mut input) {
            if send.send(source).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });
    let typesetting = std::thread::Builder::new().stack_size(ROOM).spawn(move || compile_all(&sources));
    typesetting.is_ok_and(|thread| thread.join().is_ok())
}

/// Compiles the sources as they come.
fn compile_all(sources: &Receiver<(Head, Files)>) {
    let engine = Engine::new();
    let mut before: Option<Compiled> = None;
    let memory = Memory::watched();
    while let Ok((head, files)) = sources.recv_timeout(IDLE) {
        memory.allow();
        let modules: Vec<(&str, &str)> =
            head.modules.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        let from = before.as_ref().filter(|_| head.is_document);
        let compiled = engine.compile_after(&head.source, &files, &modules, from);
        let answer = if compiled.is_ok() { DONE } else { REFUSED };
        if let (true, Ok(compiled)) = (head.is_document, compiled) {
            before = Some(compiled);
        }
        let mut output = std::io::stdout().lock();
        if output.write_all(&[answer]).and_then(|()| output.flush()).is_err() {
            return;
        }
    }
}

/// The memory this process may take.
struct Memory(Arc<Mutex<u64>>);

impl Memory {
    /// Looks at the memory from now on, on a thread of its own, and ends the process when it is too much.
    fn watched() -> Memory {
        let most = Arc::new(Mutex::new(u64::MAX));
        let allowed = Arc::clone(&most);
        std::thread::spawn(move || {
            let mut system = System::new();
            loop {
                std::thread::sleep(LOOK);
                if taken(&mut system) > *allowed.lock().unwrap_or_else(PoisonError::into_inner) {
                    // At once: nothing is to be put away.
                    std::process::exit(TOO_MUCH);
                }
            }
        });
        Memory(most)
    }

    /// Allows half of the memory that is free now, what is taken already counted as free: the program that
    /// waits is to do the same work after, while this one still has its own.
    fn allow(&self) {
        let mut system = System::new();
        let taken = taken(&mut system);
        system.refresh_memory();
        let most = (system.available_memory().saturating_add(taken) / 2).max(LEAST);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = most;
    }
}

/// The memory this process takes; 0 where the system does not say.
fn taken(system: &mut System) -> u64 {
    let Ok(this) = sysinfo::get_current_pid() else { return 0 };
    let memory = ProcessRefreshKind::nothing().with_memory().without_tasks();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[this]), true, memory);
    system.process(this).map_or(0, sysinfo::Process::memory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_read_as_it_was_written() {
        let modules = [("notations.typ", "#let a = $b$")];
        let beside = vec![(String::from("a.bib"), b"@article{}".to_vec()), (String::from("b.svg"), Vec::new())];
        let folder = Some(Path::new("folder"));
        let given = Rehearsal { source: "é #a", modules: &modules, folder, beside, is_document: true };
        let mut written = Vec::new();
        write_to(&mut written, &given).expect("written");
        write_to(
            &mut written,
            &Rehearsal { source: "b", modules: &[], folder: None, beside: Vec::new(), is_document: false },
        )
        .expect("written");
        let mut from = written.as_slice();
        let (head, files) = read_from(&mut from).expect("read");
        assert_eq!((head.source.as_str(), head.modules.len(), head.is_document), ("é #a", 1, true));
        assert_eq!(head.beside, [(String::from("a.bib"), 10), (String::from("b.svg"), 0)]);
        drop(files);
        assert_eq!(read_from(&mut from).expect("read").0.source, "b");
        assert!(read_from(&mut from).is_err(), "nothing more");
    }

    #[test]
    fn without_a_program_there_is_no_typesetter() {
        let none = Typesetters::new(Path::new("/nowhere/decker"));
        let given = Rehearsal { source: "a", modules: &[], folder: None, beside: Vec::new(), is_document: false };
        assert_eq!(none.rehearse(&given, &|_| true), Rehearsed::Unavailable);
    }
}
