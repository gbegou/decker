//! Running a macro: the listener the script talks to, the interpreter, and the end of the run.
//!
//! One run is a few threads, all of them ending when the interpreter does:
//!
//! - the **supervisor** starts the interpreter, waits for it (looking now and then whether the
//!   person pressed Stop), and then ends the run: it keeps the step of undo or takes it back,
//!   and tells the window how it went;
//! - two **readers** pass what the script prints (and what Python writes about an error) to the
//!   window, a line at a time;
//! - the **connection** accepts the script's one connection (`decker.current()`), checks its
//!   token, and answers its calls on the session of the run, line by line.
//!
//! The script is the person's own code with the person's rights. The token and the check of the
//! session are a guard against accidents (a macro that names another document by mistake), not
//! a boundary: the macro could do anything else a program of the person can do.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use decker_session::{Event, MacroEnd, MacroEvent, MacroOutcome};
use serde_json::Value;

use super::python::{self, Program};
use super::{Place, Run};
use crate::extensions::{words_for, Agreement};
use crate::frame::{Answer, Asked};
use crate::host::Host;
use crate::messages::{Call, Push, Reply, SessionId};

/// How often the supervisor looks at the interpreter and at the Stop button.
const LOOK: Duration = Duration::from_millis(20);

/// How long a script that was asked to end may take before it is made to.
const GRACE: Duration = Duration::from_secs(2);

/// The exit code of the runner (`decker_kit/_macro.py`) when the script raised `decker.Abort`.
const ABORTED: i32 = 3;

/// How many lines of the error output are kept to find the traceback in.
const KEPT: usize = 400;

/// How many of the last lines a run printed are kept, for whoever waits for its end.
const PRINTED: usize = 60;

/// What a run is started with, besides the macro and the document.
struct Starting {
    /// The name of the macro.
    name: String,
    /// What it says in the language of the window (`extensions/words.rs`), and that language; `None` for English.
    words: Option<(String, String)>,
    /// Whether somebody can answer what it asks.
    has_person: bool,
}

impl Run {
    /// Waits until the run has ended, and says how.
    fn wait(&self) -> MacroEnd {
        let (lock, ended) = &self.ended;
        let mut end = lock.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(end) = &*end {
                return end.clone();
            }
            end = ended.wait(end).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Host {
    /// Starts a macro on a session; answers at once, the run goes on in threads and tells the
    /// window of it with pushes. Refused with a sentence when no Python can run it, when
    /// another macro runs on the session, or (as [`Reply::MacroNeedsConsent`]) when the macro
    /// came with the document, or is in an extension that did not come with decker, and the person has not yet agreed
    /// to run those, or (as [`Reply::MacroNeedsPython`]) when nobody has said yet which Python runs macros.
    pub(crate) fn run_macro(&self, session: SessionId, path: &str, consent: bool, language: Option<&str>) -> Reply {
        let Some(place) = self.macro_place(session) else { return crate::host::unknown(session) };
        let file = PathBuf::from(path);
        let Ok(text) = std::fs::read_to_string(&file) else {
            return Reply::Failed(format!("Could not read {path}. Check that the macro still exists."));
        };
        let name = super::find::heading_of(&text, &file_name(&file)).name;
        let settings = self.macros.settings();
        // Whose macros the person must agree to: an extension's, or those that came with the document.
        let extension = Agreement::of(&file, &settings, &place.beside());
        let is_agreed = match &extension {
            Some(extension) => extension.is_agreed(&settings),
            None => !comes_with_document(&file, &place.folder) || settings.macros_trusted(&place.key),
        };
        if !is_agreed && !consent {
            let folder = extension.as_ref().map_or(&place.key, |one| &one.key).to_string_lossy().into_owned();
            let covered = extension.as_ref().map(|one| files_covered(&one.folder, &file));
            let (path, extension) = (path.to_string(), extension.map(|one| one.name));
            let macros = || file.parent().map(|folder| files_covered(folder, &file)).unwrap_or_default();
            let others = covered.unwrap_or_else(macros);
            let consent = super::MacroConsent { path, name, extension, folder, text, others };
            return Reply::MacroNeedsConsent(Box::new(consent));
        }
        if !is_agreed {
            // Not being able to remember the answer only means being asked again.
            let _ = match &extension {
                Some(extension) => extension.agree(&settings),
                None => settings.trust_macros(&place.key),
            };
        }
        if !self.python_is_settled(session, &place) {
            return Reply::MacroNeedsPython;
        }
        let words =
            language.and_then(|to| Some((words_for(&file, &text, &place.extensions(&settings), to)?, to.to_string())));
        match self.launch(session, &place, &file, Starting { name, words, has_person: true }) {
            Ok(_) => Reply::Done,
            Err(why) => Reply::Failed(why),
        }
    }

    /// Runs a macro whose text the person has just agreed to, and waits for its end. The
    /// agreement is for this text and this time: the file must still hold it, and the
    /// document's other macros are asked about as before. Gives how it ended and the last
    /// lines it printed.
    ///
    /// # Errors
    ///
    /// Why the macro did not start, in words.
    pub fn run_macro_once(
        &self,
        session: SessionId,
        path: &str,
        text: &str,
    ) -> Result<(MacroEnd, Vec<String>), String> {
        let place = self.macro_place(session).ok_or("The document was closed.")?;
        let file = PathBuf::from(path);
        if !std::fs::read_to_string(&file).is_ok_and(|now| now == text) {
            return Err(format!("{path} has changed since you allowed it. Run the macro again."));
        }
        let name = super::find::heading_of(text, &file_name(&file)).name;
        let run = self.launch(session, &place, &file, Starting { name, words: None, has_person: false })?;
        let end = run.wait();
        let printed = run.printed.lock().unwrap_or_else(PoisonError::into_inner).clone();
        Ok((end, printed))
    }

    /// Finds the interpreter and starts a run with it, once it is agreed that the macro may
    /// run.
    fn launch(&self, session: SessionId, place: &Place, file: &Path, starting: Starting) -> Result<Arc<Run>, String> {
        let Starting { name, words, has_person } = starting;
        let package = python::package_folder();
        let found = self.macros.python_for(place);
        let Some(program) = found.program else {
            let why = found.report.problem.unwrap_or_default();
            return Err(format!("{why} Choose a Python in Macros ▸ Python interpreter."));
        };
        let run = Arc::new(Run {
            name,
            stop: AtomicBool::new(false),
            printed: Mutex::default(),
            ended: (Mutex::new(None), Condvar::new()),
            has_person,
            asking: super::ask::Asking::default(),
        });
        {
            let mut runs = self.macros.runs();
            if runs.contains_key(&session) {
                return Err("A macro is already running on this document. Stop it first.".to_string());
            }
            runs.insert(session, Arc::clone(&run));
        }
        if let Err(why) = self.start(session, place, file, (&program, package.as_deref(), words), &run) {
            self.macros.runs().remove(&session);
            return Err(why);
        }
        Ok(run)
    }

    /// Opens the step of undo, the listener and the interpreter of a run, and hands the run to
    /// its threads.
    fn start(
        &self,
        session: SessionId,
        place: &Place,
        file: &Path,
        (program, package, words): (&Program, Option<&Path>, Option<(String, String)>),
        run: &Arc<Run>,
    ) -> Result<(), String> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|error| error.to_string())?;
        let address = listener.local_addr().map_err(|error| error.to_string())?;
        let token = random_word();
        let selection = self.saved_selection(session);
        if let Reply::Failed(why) = self.dispatch(Call::BeginStep { session, name: format!("Macro: {}", run.name) }) {
            return Err(why);
        }
        let mut command = program.command(package);
        if let Some(own) = python::own_program() {
            // Another document that the macro opens is opened by this very decker.
            command.env("DECKER_BIN", own);
        }
        if let Some((words, language)) = words {
            command.env("DECKER_WORDS", words).env("DECKER_LANGUAGE", language);
        }
        let spawned = command
            .args(["-u", "-m", "decker_kit._macro"])
            .arg(file)
            .current_dir(&place.folder)
            .env("DECKER_ADDRESS", address.to_string())
            .env("DECKER_TOKEN", &token)
            .env("DECKER_SESSION", session.0.to_string())
            .env("DECKER_KIND", if place.presentation { "presentation" } else { "document" })
            .env("DECKER_FOLDER", &place.folder)
            // What the person calls the document: its file, or its folder.
            .env("DECKER_FILE", &place.key)
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn();
        let child = match spawned {
            Ok(child) => child,
            Err(error) => {
                let _ = self.dispatch(Call::EndStep { session, keep: false });
                return Err(format!(
                    "Could not start {}: {}.",
                    program.path.display(),
                    decker_disk::why(&program.path, &error)
                ));
            }
        };
        log::info!("macro on s{} started with {}", session.0, program.path.display());
        self.push_macro(session, MacroEvent::Started { name: run.name.clone() });
        let supervised =
            Supervised { host: self.clone(), session, run: Arc::clone(run), file: file.to_path_buf(), selection };
        thread::spawn(move || supervised.supervise(child, listener, &token));
        Ok(())
    }

    /// Asks the macro of a session to end: it is stopped, and the document put back.
    pub(crate) fn stop_macro(&self, session: SessionId) {
        if let Some(run) = self.macros.runs().get(&session) {
            run.stop.store(true, Ordering::SeqCst);
        }
    }

    /// Waits until the run of a session, if there is one, has ended.
    pub(crate) fn wait_for_macro(&self, session: SessionId) {
        let Some(run) = self.macros.runs().get(&session).cloned() else { return };
        run.wait();
    }

    /// Tells the window of a session something about a run.
    pub(super) fn push_macro(&self, session: SessionId, event: MacroEvent) {
        (self.pusher)(Push { session, event: Event::Macro(event) });
    }

    /// Whether the step of undo that is open on a session holds a change.
    fn step_changed(&self, session: SessionId) -> bool {
        let of_slides = self.ask_slides_later(session, |open| open.step_changed());
        match of_slides {
            Some(answered) => answered.recv().unwrap_or(false),
            None => self.ask_for(session, |open| open.step_changed()).unwrap_or(false),
        }
    }

    /// What is selected in a presentation before a macro runs, to select again after it: a
    /// macro that adds slides moves the selection, and the person's place is theirs to keep.
    fn saved_selection(&self, session: SessionId) -> Option<decker_slides::edit::Selection> {
        let asked = self.ask_slides(session, Box::new(|open| Reply::SlidesSelection(open.selection().clone())));
        match asked {
            Reply::SlidesSelection(selection) => Some(selection),
            _ => None,
        }
    }
}

/// The Python files that a yes to run `asked` covers besides it: those of the folder and of the folders inside, by the
/// path from there.
fn files_covered(folder: &Path, asked: &Path) -> Vec<super::MacroCode> {
    let mut files = Vec::new();
    crate::extensions::files_in(folder, &mut files);
    files.retain(|file| file != asked && file.extension().is_some_and(|ending| ending == "py"));
    files.sort();
    let code = |file: PathBuf| {
        let name = file.strip_prefix(folder).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        super::MacroCode { name, text: std::fs::read_to_string(&file).unwrap_or_default() }
    };
    files.into_iter().map(code).collect()
}

/// A word nobody can guess: the token of a run, or of a question to the person. 256 bits from the operating system's source, as hexadecimal.
/// `RandomState` is seeded by the system for every hash map, which is all that is needed here.
pub fn random_word() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..4).map(|_| format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish())).collect()
}

/// Adds a line to those kept, and lets the first go when there are more than `most`.
fn keep_last(kept: &Mutex<Vec<String>>, line: &str, most: usize) {
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    kept.push(line.to_string());
    if kept.len() > most {
        kept.remove(0);
    }
}

/// The name of a file, as text.
fn file_name(file: &Path) -> String {
    file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Whether a macro file is inside the folder of the document: it came with it, and a person
/// who received the document may not have read it.
fn comes_with_document(file: &Path, folder: &Path) -> bool {
    let (file, folder) = (file.canonicalize(), folder.canonicalize());
    matches!((file, folder), (Ok(file), Ok(folder)) if file.starts_with(&folder))
}

/// A run, with what its threads need.
struct Supervised {
    /// The host, to answer the script's calls and to end the step.
    host: Host,
    /// The session the macro works on.
    session: SessionId,
    /// The run, for Stop and for whoever waits for its end.
    run: Arc<Run>,
    /// The macro's file, to find its lines in a traceback.
    file: PathBuf,
    /// What was selected before, for a presentation.
    selection: Option<decker_slides::edit::Selection>,
}

impl Supervised {
    /// Runs the run: threads for the output and the connection, a wait for the interpreter, then
    /// the end.
    fn supervise(self, mut child: std::process::Child, listener: TcpListener, token: &str) {
        let over = Arc::new(AtomicBool::new(false));
        let errors: Arc<Mutex<Vec<String>>> = Arc::default();
        let mut helpers = Vec::new();
        if let Some(out) = child.stdout.take() {
            helpers.push(self.reader(out, false, None));
        }
        if let Some(err) = child.stderr.take() {
            helpers.push(self.reader(err, true, Some(Arc::clone(&errors))));
        }
        let connection = {
            let (host, session, over, token) = (self.host.clone(), self.session, Arc::clone(&over), token.to_string());
            thread::spawn(move || accept(&host, &listener, &token, session, &over))
        };
        let status = self.wait_for(&mut child);
        // The interpreter has ended: the connection and the readers finish what they hold.
        over.store(true, Ordering::SeqCst);
        helpers.push(connection);
        for helper in helpers {
            let _ = helper.join();
        }
        log::info!("macro on s{} ended with the code {status:?}", self.session.0);
        let lines = errors.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let end = self.end(status, &lines);
        // The run is gone before the window hears of its end: an edit or an undo made at once
        // was otherwise refused, the macro being "running" still.
        self.host.macros.runs().remove(&self.session);
        self.host.push_macro(self.session, MacroEvent::Finished(end.clone()));
        let (lock, ended) = &self.run.ended;
        *lock.lock().unwrap_or_else(PoisonError::into_inner) = Some(end);
        ended.notify_all();
    }

    /// A thread that passes the lines of an output of the interpreter to the window, and keeps
    /// the last of them when asked.
    fn reader(
        &self,
        source: impl Read + Send + 'static,
        error: bool,
        keep: Option<Arc<Mutex<Vec<String>>>>,
    ) -> JoinHandle<()> {
        let (host, session, run) = (self.host.clone(), self.session, Arc::clone(&self.run));
        thread::spawn(move || {
            for line in BufReader::new(source).split(b'\n').map_while(Result::ok) {
                let text = String::from_utf8_lossy(&line).trim_end_matches('\r').to_string();
                keep_last(&run.printed, &text, PRINTED);
                if let Some(keep) = &keep {
                    keep_last(keep, &text, KEPT);
                }
                host.push_macro(session, MacroEvent::Output { error, text });
            }
        })
    }

    /// Waits for the interpreter to end. When the person presses Stop it is asked to end, and
    /// made to after a grace. Gives its exit code, `None` when it was ended by the system.
    fn wait_for(&self, child: &mut std::process::Child) -> Option<i32> {
        let mut asked: Option<Instant> = None;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return status.code(),
                Ok(None) => {}
                Err(_) => return None,
            }
            if self.run.stop.load(Ordering::SeqCst) {
                match asked {
                    None => {
                        terminate(child);
                        asked = Some(Instant::now());
                    }
                    Some(when) if when.elapsed() > GRACE => {
                        let _ = child.kill();
                    }
                    Some(_) => {}
                }
            }
            thread::sleep(LOOK);
        }
    }

    /// Ends the step of undo (kept when the script succeeded, taken back otherwise) and says
    /// how the run went.
    fn end(&self, status: Option<i32>, errors: &[String]) -> MacroEnd {
        let stopped = self.run.stop.load(Ordering::SeqCst);
        let last = errors.iter().rev().find(|line| !line.trim().is_empty()).cloned().unwrap_or_default();
        let (outcome, message) = match status {
            _ if stopped => (MacroOutcome::Stopped, "Stopped.".to_string()),
            Some(0) => (MacroOutcome::Done, String::new()),
            Some(ABORTED) => (MacroOutcome::Aborted, last),
            Some(_) if !last.is_empty() => (MacroOutcome::Failed, last),
            _ => (MacroOutcome::Failed, "Python stopped unexpectedly.".to_string()),
        };
        let keep = outcome == MacroOutcome::Done;
        let changed = keep && self.host.step_changed(self.session);
        let ended = self.host.dispatch(Call::EndStep { session: self.session, keep });
        // A step that could not be ended (a bug of decker) is the macro's failure: the document
        // may not be as it was, and the person is told so.
        let (outcome, message, restored) = match ended {
            Reply::Failed(why) if keep => (MacroOutcome::Failed, why, false),
            Reply::Failed(why) => {
                (outcome, format!("{message} (Could not undo the changes of the macro: {why})"), false)
            }
            _ => (outcome, message, !keep),
        };
        if let Some(selection) = &self.selection {
            let _ = self.host.dispatch(Call::SlidesSelect { session: self.session, selection: selection.clone() });
        }
        let line = (outcome == MacroOutcome::Failed).then(|| line_in(errors, &self.file)).flatten();
        MacroEnd { outcome, message, line, restored, changed }
    }
}

/// The line of the macro's own file where an error was raised: the last `File "…", line N` of
/// the traceback that names it.
fn line_in(errors: &[String], file: &Path) -> Option<u32> {
    let name = file.to_string_lossy();
    errors.iter().rev().find_map(|line| {
        let after = line.split_once(&format!("File \"{name}\", line "))?.1;
        after.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    })
}

/// Asks the interpreter to end, as the system's own way to stop a program does: a request it
/// can answer (Python ends at once on it). Where there is none, it is ended on the spot.
fn terminate(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        if std::process::Command::new("kill").arg("-TERM").arg(child.id().to_string()).status().is_ok() {
            return;
        }
    }
    let _ = child.kill();
}

/// Accepts the script's connection, once it brings the right token, and answers its calls
/// until it leaves or the run is over.
fn accept(host: &Host, listener: &TcpListener, token: &str, session: SessionId, over: &AtomicBool) {
    if listener.set_nonblocking(true).is_err() {
        return;
    }
    while !over.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                if greeted(&stream, token, over) {
                    // The token is for one connection: the listener is dropped with this
                    // function, and nothing else can connect.
                    serve(host, stream, session, over);
                    return;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(LOOK),
            Err(_) => return,
        }
    }
}

/// Reads the first line of a connection and checks it carries the token; answers it.
fn greeted(stream: &TcpStream, token: &str, over: &AtomicBool) -> bool {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    let started = Instant::now();
    while !line.ends_with(b"\n") {
        if over.load(Ordering::SeqCst) || started.elapsed() > Duration::from_secs(5) {
            return false;
        }
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return false,
            Ok(_) => {}
            Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return false,
        }
    }
    let said: Value = serde_json::from_slice(&line).unwrap_or(Value::Null);
    let right = said.get("macro").and_then(Value::as_str) == Some(token);
    let mut writer = stream;
    let _ = writeln!(writer, "{{\"ready\":{right}}}");
    right
}

/// Answers the calls on a connection, one JSON frame to a line, until it closes.
fn serve(host: &Host, stream: TcpStream, session: SessionId, over: &AtomicBool) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    let mut line: Vec<u8> = Vec::new();
    loop {
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) if line.ends_with(b"\n") => {
                let answer = answer(host, &line, session, over);
                line.clear();
                let sent = serde_json::to_string(&answer).map_err(|error| error.to_string());
                if sent.and_then(|text| writeln!(writer, "{text}").map_err(|error| error.to_string())).is_err() {
                    return;
                }
            }
            Ok(_) => {}
            Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                // The interpreter has ended: nobody is left to read an answer.
                if over.load(Ordering::SeqCst) {
                    return;
                }
            }
            Err(_) => return,
        }
    }
}

/// The answer to one frame of the script. The calls are made without the guard that refuses a
/// window's edits during a run: the run is the script's.
fn answer(host: &Host, line: &[u8], session: SessionId, over: &AtomicBool) -> Answer {
    let refuse = |id: u64, why: &str| Answer { id, reply: Reply::Failed(why.to_string()) };
    let Ok(raw) = serde_json::from_slice::<Value>(line) else { return refuse(0, "not a call") };
    let id = raw.get("id").and_then(Value::as_u64).unwrap_or(0);
    if let Some(why) = foreign(raw.get("call").unwrap_or(&Value::Null), session) {
        return refuse(id, why);
    }
    match serde_json::from_value::<Asked>(raw) {
        Ok(Asked { id, call: Call::AskPerson { form, .. } }) => {
            Answer { id, reply: host.ask_person(session, form, over) }
        }
        Ok(asked) => Answer { id: asked.id, reply: host.dispatch(asked.call) },
        Err(error) => refuse(id, &format!("not a call: {error}")),
    }
}

/// Why a call is not for a macro, when it is not: it opens or closes a session, or names
/// another than the one the macro was started on (a mistake caught before it does harm).
fn foreign(call: &Value, session: SessionId) -> Option<&'static str> {
    const OTHER: &str = "A macro works on the document it was started on: use decker.open() for another one.";
    let kind = call.get("type").and_then(Value::as_str).unwrap_or("");
    if matches!(kind, "Open" | "Create" | "CreatePresentation" | "Import" | "Join" | "Close" | "OpenDrawing") {
        return Some(OTHER);
    }
    let value = call.get("value");
    if let Some(named) = value.and_then(|value| value.get("session")).and_then(Value::as_u64) {
        if named != u64::from(session.0) {
            return Some(OTHER);
        }
    }
    let inner = value.and_then(|value| value.get("calls")).and_then(Value::as_array);
    inner.into_iter().flatten().find_map(|one| foreign(one, session))
}
