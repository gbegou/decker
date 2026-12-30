//! Compiling first elsewhere what may not end.
//!
//! Typst cannot be stopped once it runs. So when a source has code that may not end (`own_code.rs`), an
//! engine that was given another process to try things in ([`Engine::rehearsed_by`]) has that code run there first, and
//! compiles it here only when it came to its end. What did not is refused, as a mistake at its place. The whole:
//! `docs/dev/architecture/own-code.md`.
//!
//! What was tried is remembered by its text: only what changed is tried again.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use typst::syntax::Source;

use crate::engine::{CompileError, Diagnostic, Engine};
use crate::files::Files;
use crate::own_code::{pieces, Piece, Place};

/// The stack of the thread that typesets a document without its code, that of a session.
const ROOM: usize = 32 * 1024 * 1024;

/// How long a rehearsal lasts before the person is asked.
const ASK_AFTER: Duration = Duration::from_secs(10);

/// How long it lasts when the person does not answer.
const UNANSWERED: Duration = Duration::from_secs(60);

/// How long it lasts when nobody can be asked.
const NOBODY: Duration = Duration::from_secs(20);

/// How many verdicts are remembered.
const REMEMBERED: usize = 10_000;

/// Another process, which can be ended, where a source is compiled first.
pub trait Elsewhere: Send + Sync {
    /// Compiles a source there. `goes_on` is asked again and again, with the time it took so far, whether to
    /// go on waiting.
    fn rehearse(&self, rehearsal: &Rehearsal<'_>, goes_on: &dyn Fn(Duration) -> bool) -> Rehearsed;
}

/// What is compiled in the other process.
#[derive(Debug)]
pub struct Rehearsal<'a> {
    /// The source.
    pub source: &'a str,
    /// The modules given with it, each as its path and its text.
    pub modules: &'a [(&'a str, &'a str)],
    /// The folder of the document.
    pub folder: Option<&'a Path>,
    /// The files that are not in the folder: their paths and contents.
    pub beside: Vec<(String, Vec<u8>)>,
    /// Whether it is the document itself, which will come again with small changes: the other process
    /// then starts from its last pages, as this one does.
    pub is_document: bool,
}

/// How a rehearsal ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rehearsed {
    /// The source was compiled.
    Done,
    /// Typst refused it.
    Refused,
    /// Nobody waited any longer.
    TooLong,
    /// It took more memory than it may.
    TooMuch,
    /// The process ended by itself.
    Broken,
    /// No other process could be started.
    Unavailable,
}

impl Rehearsed {
    /// Whether it did not come to its end: what was tried is not compiled here.
    fn is_stopped(self) -> bool {
        !matches!(self, Rehearsed::Done | Rehearsed::Refused)
    }
}

/// What is said of code that is not wrong: it takes long, and the pages are shown without it meanwhile.
const STILL_TRIED: &str = "its Typst code is still tried, as it takes long";

/// What to tell of a block, an element or a file the pages are without, from what was `said` of it: an error,
/// or a warning when its code is only still tried.
pub fn left_out(code: &'static str, place: decker_doc::Place, said: &str, message: String) -> decker_doc::Diagnostic {
    if said == STILL_TRIED {
        decker_doc::Diagnostic::warning(code, place, message)
    } else {
        decker_doc::Diagnostic::error(code, place, message)
    }
}

/// How long one piece is tried before the document is shown without it meanwhile.
const SLOW: Duration = Duration::from_secs(1);

/// How long the code of a document is waited for, and who decides. A document that is open keeps one.
pub struct Patience {
    /// What was answered so far.
    answers: Mutex<Answers>,
    /// Told that the person is to be asked, then, with `false`, that there is nothing to ask any more.
    tell: Box<dyn Fn(bool) + Send + Sync>,
    /// Woken when a run that is watched becomes slow, or is over.
    news: Condvar,
}

/// See [`Patience`].
#[derive(Debug, Default, Clone, Copy)]
struct Answers {
    /// Whether the question is shown.
    asked: bool,
    /// Whether the person chose to wait: they are not asked again.
    waits: bool,
    /// Whether they chose to stop what is going on.
    stops: bool,
    /// Whether the document is closed.
    closed: bool,
    /// Whether a run is watched ([`Patience::meanwhile`]).
    watched: bool,
    /// Whether code of that run was tried for long.
    slow: bool,
}

impl std::fmt::Debug for Patience {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Patience").field("answers", &*self.answers()).finish_non_exhaustive()
    }
}

impl Patience {
    /// `tell` is called with `true` when code takes long, and with `false` once that is over. It is called from
    /// the thread that typesets.
    pub fn new(tell: impl Fn(bool) + Send + Sync + 'static) -> Patience {
        Patience { answers: Mutex::default(), tell: Box::new(tell), news: Condvar::new() }
    }

    /// What was answered.
    fn answers(&self) -> MutexGuard<'_, Answers> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person waits, as long as the document is open.
    pub fn wait(&self) {
        self.answers().waits = true;
        self.over();
    }

    /// The person stops what is going on.
    pub fn stop(&self) {
        self.answers().stops = true;
        self.over();
    }

    /// The document is closed: nothing of it is waited for.
    pub fn close(&self) {
        self.answers().closed = true;
    }

    /// Typesets a document with `work`. When some of its code is tried for long meanwhile, `show` is called on another
    /// thread, to typeset it without that code (with [`Files::again_in_a_hurry`]).
    pub fn meanwhile<T>(&self, work: impl FnOnce() -> T, show: impl FnOnce() + Send) -> T {
        /// Ends the watch, whichever way the work ends.
        struct Watch<'a>(&'a Patience);
        impl Drop for Watch<'_> {
            fn drop(&mut self) {
                let mut answers = self.0.answers();
                (answers.watched, answers.slow) = (false, false);
                self.0.news.notify_all();
            }
        }
        self.answers().watched = true;
        std::thread::scope(|scope| {
            let watching = move || {
                let answers = self.news.wait_while(self.answers(), |answers| answers.watched && !answers.slow);
                let is_slow = answers.unwrap_or_else(PoisonError::into_inner).slow;
                if is_slow {
                    show();
                }
            };
            let watch = Watch(self);
            // Without another thread, the pages come when all is done.
            let watcher = std::thread::Builder::new().stack_size(ROOM).spawn_scoped(scope, watching);
            let done = work();
            drop(watch);
            // A mistake there is none of the work.
            let _ = watcher.map(std::thread::ScopedJoinHandle::join);
            done
        })
    }

    /// Whether code of the run that is watched was tried for long.
    fn is_slow(&self) -> bool {
        self.answers().slow
    }

    /// Notes that code is tried for long.
    fn is_long(&self) {
        let mut answers = self.answers();
        if answers.watched && !answers.slow {
            answers.slow = true;
            self.news.notify_all();
        }
    }

    /// Whether to go on waiting, after so long.
    fn goes_on(&self, took: Duration) -> bool {
        let mut answers = self.answers();
        if answers.stops || answers.closed {
            return false;
        }
        if answers.waits || took < ASK_AFTER {
            return true;
        }
        if !answers.asked {
            answers.asked = true;
            // The lock is let go first: whoever is told may answer at once.
            drop(answers);
            (self.tell)(true);
        }
        took < UNANSWERED
    }

    /// Notes that a rehearsal is over: the question, if it is shown, goes.
    fn over(&self) {
        let asked = std::mem::take(&mut self.answers().asked);
        if asked {
            (self.tell)(false);
        }
    }

    /// Before a rehearsal: the answer to the last does not count.
    fn starts(&self) {
        self.answers().stops = false;
    }
}

/// How the pieces tried by themselves came out, by their prints: what an engine remembers.
#[derive(Debug, Default)]
pub(crate) struct Verdicts(HashMap<u64, Rehearsed>);

/// What a source is to be compiled for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The pages of the document, as one source.
    Whole,
    /// The same, typeset by parts, each a source of its own.
    Parts,
    /// The echo of a key: nothing is waited for.
    Echo,
}

/// A source whose code is tried elsewhere: what every trial needs.
struct Trials<'a> {
    /// Where.
    elsewhere: &'a dyn Elsewhere,
    /// The files given with the source.
    files: &'a Files,
    /// The modules given with it.
    modules: &'a [(&'a str, &'a str)],
}

impl Trials<'_> {
    /// Has a source compiled elsewhere.
    fn run(&self, source: &str, is_document: bool) -> Rehearsed {
        let (folder, beside) = (self.files.folder_path(), self.files.beside());
        let rehearsal = Rehearsal { source, modules: self.modules, folder, beside, is_document };
        let patience = self.files.patience();
        match &patience {
            Some(patience) => {
                patience.starts();
                // The document as a whole takes as long as it takes: only code that will be asked about counts.
                let long = if is_document { ASK_AFTER } else { SLOW };
                let goes_on = |took| {
                    if took >= long {
                        patience.is_long();
                    }
                    patience.goes_on(took)
                };
                let rehearsed = self.elsewhere.rehearse(&rehearsal, &goes_on);
                patience.over();
                rehearsed
            }
            None => self.elsewhere.rehearse(&rehearsal, &|took| took < NOBODY),
        }
    }

    /// What to say of pieces that cannot be waited for: that they are still tried, when that takes long, and the
    /// document is shown without them.
    fn not_yet<'p>(&self, pieces: impl Iterator<Item = &'p Piece>) -> CompileError {
        if !self.files.patience().is_some_and(|patience| patience.is_slow()) {
            self.files.has_to_wait();
            return CompileError(Vec::new());
        }
        self.files.puts_stand_ins();
        CompileError(pieces.map(|piece| told(piece, STILL_TRIED)).collect())
    }

    /// Whether the document was closed meanwhile.
    fn is_closed(&self) -> bool {
        self.files.patience().is_some_and(|patience| patience.answers().closed)
    }
}

impl Engine {
    /// Has code that may not end compiled in another process first.
    #[must_use]
    pub fn rehearsed_by(mut self, elsewhere: Box<dyn Elsewhere>) -> Engine {
        self.elsewhere = Some(elsewhere);
        self
    }

    /// The verdicts so far.
    fn verdicts(&self) -> MutexGuard<'_, Verdicts> {
        self.verdicts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has what may not end in a source compiled elsewhere. Then gives whether the source can be compiled here: not
    /// by parts ([`Purpose::Parts`]) when its code reads the document, as a part is another source than the whole. An error
    /// without anything in it says that there is something to try, and that it cannot be waited for ([`Files::in_a_hurry`]).
    pub(crate) fn rehearse(
        &self,
        main: &Source,
        files: &Files,
        modules: &[(&str, &str)],
        purpose: Purpose,
    ) -> Result<bool, CompileError> {
        let Some(elsewhere) = &self.elsewhere else { return Ok(true) };
        let found = pieces(main, modules);
        if found.is_empty() {
            return Ok(true);
        }
        let trials = Trials { elsewhere: elsewhere.as_ref(), files, modules };
        let hurried = purpose == Purpose::Echo || files.is_hurried();
        let of_document = self.rehearse_alone(found, &trials, hurried)?;
        if of_document.is_empty() {
            return Ok(true);
        }
        if purpose == Purpose::Parts {
            return Ok(false);
        }
        if hurried {
            return Err(trials.not_yet(of_document.iter().map(|(piece, _)| piece)));
        }
        // Each time: what it reads may have changed where its text did not.
        let rehearsed = trials.run(main.text(), true);
        if !rehearsed.is_stopped() {
            return Ok(true);
        }
        if trials.is_closed() {
            return Err(CompileError(Vec::new()));
        }
        // Any of those that depend on the document: none ends here for sure.
        let problems = of_document.iter().map(|(piece, print)| {
            self.remember(*print, rehearsed);
            problem(piece, rehearsed)
        });
        Err(CompileError(problems.collect()))
    }

    /// Has each piece compiled elsewhere by itself, unless it is known how that comes out. Gives those that must also be
    /// tried in the document, with their prints; an error with those that did not end.
    fn rehearse_alone(
        &self,
        found: Vec<Piece>,
        trials: &Trials<'_>,
        hurried: bool,
    ) -> Result<Vec<(Piece, u64)>, CompileError> {
        let (mut refused, mut of_document) = (Vec::new(), Vec::new());
        // The sources of the pieces that did not end.
        let mut stopped: Vec<String> = Vec::new();
        // Those that cannot be waited for.
        let mut untried: Vec<Piece> = Vec::new();
        for piece in found {
            // One that follows definitions that do not end has them in its source: its turn comes without them.
            if stopped.iter().any(|definitions| piece.alone.starts_with(definitions)) {
                continue;
            }
            let print = print_of(&piece.alone, trials);
            let known = self.verdicts().0.get(&print).copied();
            let rehearsed = match known {
                Some(known) => known,
                None if hurried => {
                    stopped.push(piece.alone.clone());
                    untried.push(piece);
                    continue;
                }
                None => trials.run(&piece.alone, false),
            };
            if trials.is_closed() {
                return Err(CompileError(Vec::new()));
            }
            self.remember(print, rehearsed);
            if rehearsed.is_stopped() {
                refused.push(problem(&piece, rehearsed));
                stopped.push(piece.alone);
            } else if piece.reads_document || rehearsed == Rehearsed::Refused {
                // Alone, it says little of the document: it must be tried there.
                of_document.push((piece, print));
            }
        }
        if !untried.is_empty() {
            let CompileError(untried) = trials.not_yet(untried.iter());
            if untried.is_empty() {
                return Err(CompileError(untried));
            }
            refused.extend(untried);
        }
        if refused.is_empty() {
            Ok(of_document)
        } else {
            Err(CompileError(refused))
        }
    }

    /// Notes how a rehearsal came out.
    fn remember(&self, print: u64, rehearsed: Rehearsed) {
        // It may be there the next time.
        if rehearsed == Rehearsed::Unavailable {
            return;
        }
        let mut verdicts = self.verdicts();
        if verdicts.0.len() >= REMEMBERED {
            verdicts.0.clear();
        }
        verdicts.0.insert(print, rehearsed);
    }
}

/// The print of a source: its text, that of its modules, and the opening of the document, so that what was stopped
/// is tried again once it is opened again.
fn print_of(source: &str, trials: &Trials<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    let opening = trials.files.patience().map(|patience| std::sync::Arc::as_ptr(&patience) as usize);
    (source, trials.modules, trials.files.folder_path(), opening).hash(&mut hasher);
    hasher.finish()
}

/// What is said of a piece that did not come to its end.
fn problem(piece: &Piece, rehearsed: Rehearsed) -> Diagnostic {
    let message = match rehearsed {
        Rehearsed::TooMuch => "its Typst code was stopped, as it takes too much memory",
        Rehearsed::Broken => "its Typst code stops Typst",
        Rehearsed::Unavailable => {
            "its Typst code was not run, as the process to try it in did not start. Close decker and open it again"
        }
        _ => "its Typst code was stopped, as it takes too long",
    };
    told(piece, message)
}

/// Something to say of a piece, at its place.
fn told(piece: &Piece, message: &str) -> Diagnostic {
    let (source, file) = match &piece.place {
        Place::Here(range) => (Some(range.clone()), None),
        Place::Module(path) => (None, Some(path.clone())),
    };
    Diagnostic { message: message.to_string(), hints: Vec::new(), source, file, line: None, warning: false }
}

#[cfg(test)]
#[path = "rehearsal/tests.rs"]
mod tests;
