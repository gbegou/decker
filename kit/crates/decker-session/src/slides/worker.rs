//! The thread of an open presentation.
//!
//! It works as the thread of a document does (`worker.rs`, which explains the
//! channel, the questions and why typesetting waits for the queue to be empty), and
//! sends the same [`Event`]s: [`Event::SlideDelta`] and [`Event::SlideShown`] where a
//! document sends [`Event::Delta`] and [`Event::Shown`]; [`Event::Refused`],
//! [`Event::Saved`] and [`Event::Outside`] as a document does.
//!
//! The loop is written again here rather than shared: it is short, and the two differ
//! in what they ask of what they hold.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use decker_container::KeptWork;
use decker_slides::edit::{Command, Selection};
use decker_typeset::{Engine, Patience};

use super::whole::SlideWhole;
use super::{OpenPresentation, SlideInput};
use crate::folder::FolderError;
use crate::listener::Listener;
use crate::open::Outside;
use crate::queue::Queue;
use crate::requests::{Event, Settled};
use crate::typesetting::Typesetting;
use crate::whole::State;
use crate::worker::{Now, PANICKED, RECOVERY_EVERY, SOON, TICK};

/// A function run on the thread with the open presentation: see
/// [`SlideSession::ask`]. It may change what the presentation keeps beside it (the
/// pages of clicks typeset for presenting), so it is lent the presentation to change
/// (`&mut`); the questions of the host change nothing a person made.
type Question = Box<dyn FnOnce(&mut OpenPresentation) + Send>;

/// A function run on the thread that may change the open presentation: see
/// [`SlideSession::change`]. It says whether it changed anything.
type Change = Box<dyn FnOnce(&mut OpenPresentation) -> bool + Send>;

/// What an app asks of an open presentation.
pub enum SlideRequest {
    /// Run an editing command on what is selected.
    Run(Command),
    /// Select something else.
    Select(Selection),
    /// A key or a click in the text of an element. Answered by a [`Event::SlideShown`]
    /// (even when it is refused), then, if it changed the presentation, by a
    /// [`Event::SlideDelta`].
    Input(SlideInput),
    /// Undo the last command.
    Undo,
    /// Do again the last command undone.
    Redo,
    /// Make the presentation the one this text of `presentation.toml` describes: what
    /// a source view sends.
    SetSource(String),
    /// From now on, sign with this name.
    SetAuthor(String),
    /// Save the presentation.
    Save,
    /// Save the presentation even over what someone else wrote.
    SaveOver,
    /// Read the presentation again from its file, dropping unsaved changes.
    Reload,
    /// Take the text of the recovery copy as the presentation.
    UseRecovery(String),
    /// Drop the recovery copy.
    ForgetRecovery,
    /// Send every page again: a window opened on the presentation.
    ShowAll,
    /// Run a function on the presentation: made by [`SlideSession::ask`].
    Ask(Question),
    /// Run a function that may change the presentation: made by [`SlideSession::change`].
    Change(Change),
    /// Typeset now if the presentation changed, and say how it came out: made by
    /// [`SlideSession::settle`].
    Settle(Sender<Settled>),
    /// Look at the files now and read again what someone else wrote, when nothing is lost by it, then
    /// say so: made by [`SlideSession::look_later`].
    LookOutside(Sender<()>),
    /// The presentation was typeset whole on another thread: made by the session itself.
    /// `None` when that failed by a mistake of decker.
    Typeset(Option<Box<TypesetSlides>>),
    /// The same thread shows the presentation without the Typst code of its own that takes long.
    Begun(Box<TypesetSlides>),
    /// Stop the thread.
    Close,
}

/// Pages typeset, on their way back to the thread of their presentation.
pub struct TypesetSlides(pub(super) SlideWhole);

/// An open presentation on its thread, as the app holds it. Dropping it stops the
/// thread, after a recovery copy of unsaved work is written.
pub struct SlideSession {
    /// The end of the channel requests are sent into.
    requests: Sender<SlideRequest>,
    /// The thread, to wait for when closing.
    thread: Option<JoinHandle<()>>,
    /// How long the presentation's own Typst code is waited for.
    patience: Arc<Patience>,
}

impl SlideSession {
    /// The answer to [`Event::TakesLong`]: see [`crate::Session::answer_long`].
    pub fn answer_long(&self, wait: bool) {
        crate::worker::answer(&self.patience, wait);
    }

    /// Opens the presentation at a path (its folder or its `presentation.toml`) and
    /// starts its thread. The first event is a [`Event::SlideDelta`] with every page.
    /// Also gives the text of the recovery copy when there is one: ask the person, then
    /// send [`SlideRequest::UseRecovery`] or [`SlideRequest::ForgetRecovery`].
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the presentation cannot be read; no thread is started.
    pub fn open(
        path: &Path,
        author: &str,
        engine: Arc<Engine>,
        listener: impl FnMut(Event) + Send + 'static,
    ) -> Result<(SlideSession, Option<String>), FolderError> {
        SlideSession::open_keeping(path, author, None, engine, listener)
    }

    /// As [`SlideSession::open`], with the place where this computer keeps unsaved work (see
    /// [`OpenPresentation::open_keeping`]).
    ///
    /// # Errors
    ///
    /// The same as [`SlideSession::open`].
    pub fn open_keeping(
        path: &Path,
        author: &str,
        place: Option<KeptWork>,
        engine: Arc<Engine>,
        listener: impl FnMut(Event) + Send + 'static,
    ) -> Result<(SlideSession, Option<String>), FolderError> {
        let (mut open, recovery) = OpenPresentation::open_keeping(path, author, place)?;
        let (requests, received) = channel();
        let settled = Settled { revision: 0, page_count: 0, diagnostics: Vec::new(), old_numbers: false };
        // The first page does not wait for the spell checking.
        open.read_dictionaries_aside();
        let typesetting = Typesetting::new(Arc::clone(&engine), requests.clone());
        let (listener, kept) = (Listener::new(listener), Instant::now());
        let patience = listener.patience();
        open.waited_for_by(Arc::clone(&patience));
        let requests_in = Queue::new(received);
        let worker = Worker {
            requests: requests_in,
            open,
            engine,
            listener,
            stale: true,
            typesetting,
            apart: None,
            kept,
            settled,
        };
        let thread = crate::room::spawn(move || worker.work());
        Ok((SlideSession { requests, thread: Some(thread), patience }, recovery))
    }

    /// Sends a request; what it did comes back as events.
    pub fn send(&self, request: SlideRequest) {
        // Fails only when the thread is gone: there is nobody to do the request.
        let _ = self.requests.send(request);
    }

    /// Runs `question` on the presentation's thread, after the requests sent before,
    /// and waits for its answer. `None` when the session is closed.
    pub fn ask<T: Send + 'static>(
        &self,
        question: impl FnOnce(&mut OpenPresentation) -> T + Send + 'static,
    ) -> Option<T> {
        self.ask_later(question)?.recv().ok()
    }

    /// Asks a question as [`SlideSession::ask`] does, without waiting: the answer comes in
    /// the channel given back. `None` when the session is closed.
    pub fn ask_later<T: Send + 'static>(
        &self,
        question: impl FnOnce(&mut OpenPresentation) -> T + Send + 'static,
    ) -> Option<Receiver<T>> {
        let (answer, answered) = channel();
        let question: Question = Box::new(move |open| {
            let _ = answer.send(question(open));
        });
        self.requests.send(SlideRequest::Ask(question)).ok()?;
        Some(answered)
    }

    /// Runs a function that may change the open presentation, and waits for its answer. The
    /// function gives the answer and whether it changed anything: the pages are then sent
    /// again, as after any command. `None` when the session is closed.
    pub fn change<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut OpenPresentation) -> (T, bool) + Send + 'static,
    ) -> Option<T> {
        self.change_later(change)?.recv().ok()
    }

    /// Runs a function as [`SlideSession::change`] does, without waiting: the answer comes in
    /// the channel given back. `None` when the session is closed.
    pub fn change_later<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut OpenPresentation) -> (T, bool) + Send + 'static,
    ) -> Option<Receiver<T>> {
        let (answer, answered) = channel();
        let change: Change = Box::new(move |open| {
            let (reply, changed) = change(open);
            let _ = answer.send(reply);
            changed
        });
        self.requests.send(SlideRequest::Change(change)).ok()?;
        Some(answered)
    }

    /// Waits until the presentation is typeset as it is now, and says how it came out;
    /// `page_count` is the number of slides. `None` when the session is closed.
    pub fn settle(&self) -> Option<Settled> {
        self.settle_later()?.recv().ok()
    }

    /// Has the presentation typeset as [`SlideSession::settle`] does, without waiting: how it
    /// came out is said in the channel given back. `None` when the session is closed.
    pub fn settle_later(&self) -> Option<Receiver<Settled>> {
        let (answer, answered) = channel();
        self.requests.send(SlideRequest::Settle(answer)).ok()?;
        Some(answered)
    }

    /// Looks at the files now, as [`crate::Session::look_later`] does.
    pub fn look_later(&self) -> Option<Receiver<()>> {
        let (answer, answered) = channel();
        self.requests.send(SlideRequest::LookOutside(answer)).ok()?;
        Some(answered)
    }
}

// A session nobody holds any more does not leave its thread behind.
impl Drop for SlideSession {
    fn drop(&mut self) {
        self.patience.close();
        let _ = self.requests.send(SlideRequest::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What lives on the thread.
struct Worker {
    /// What it is asked to do.
    requests: Queue<SlideRequest>,
    /// The open presentation.
    open: OpenPresentation,
    /// The typesetter.
    engine: Arc<Engine>,
    /// Where events go.
    listener: Listener,
    /// Whether something changed since the window was last told.
    stale: bool,
    /// When the whole presentation is typeset.
    typesetting: Typesetting<SlideRequest>,
    /// The state of the presentation that another thread is typesetting, or was last.
    apart: Option<State>,
    /// When a recovery copy was last looked after.
    kept: Instant,
    /// How the last typesetting came out, for [`SlideSession::settle`].
    settled: Settled,
}

impl Worker {
    /// The life of the thread: do what is asked; when nothing is, show what changed, have the
    /// whole typeset when it is time, and look after the files.
    fn work(mut self) {
        loop {
            let rest = if self.open.awaits_dictionaries() { SOON } else { TICK };
            let due = self.typesetting.due();
            let wait = if self.stale { Duration::ZERO } else { due.map_or(rest, |due| due.min(rest)) };
            match self.requests.next(wait) {
                Ok(SlideRequest::Close) => break,
                Ok(request) => self.guarded(|worker| worker.handle(request)),
                Err(RecvTimeoutError::Timeout) if self.stale => self.guarded(Worker::show),
                Err(RecvTimeoutError::Timeout) if self.typesetting.due() == Some(Duration::ZERO) => {
                    self.guarded(Worker::typeset_apart);
                }
                Err(RecvTimeoutError::Timeout) if self.open.awaits_dictionaries() => {
                    self.guarded(Worker::meet_dictionaries);
                }
                Err(RecvTimeoutError::Timeout) => self.guarded(Worker::look_after),
                Err(RecvTimeoutError::Disconnected) => break,
            }
            // Not only when nothing is asked: someone who types without a pause has work to lose.
            if self.kept.elapsed() >= RECOVERY_EVERY {
                self.guarded(Worker::keep_copy);
            }
        }
        // Work that was not saved is kept for the next opening.
        let _ = self.open.keep_recovery();
    }

    /// Does a part of the work, and goes on when it panics, as a document's thread does (see
    /// `crate::worker`).
    fn guarded(&mut self, work: impl FnOnce(&mut Worker)) {
        if catch_unwind(AssertUnwindSafe(|| work(self))).is_err() {
            self.failed();
        }
    }

    /// What follows a mistake of decker met while showing or changing the presentation.
    fn failed(&mut self) {
        self.stale = false;
        self.typesetting.forget();
        let _ = catch_unwind(AssertUnwindSafe(|| self.open.keep_recovery()));
        self.emit(Event::Refused(PANICKED.to_string()));
    }

    /// Does one request.
    fn handle(&mut self, request: SlideRequest) {
        match request {
            SlideRequest::Run(command) => {
                let command = self.open.measured(&self.engine, command);
                let is_new = matches!(command, Command::InsertElement { .. });
                let done = self.open.run(command).map(|()| true).map_err(|error| error.to_string());
                // The page may take seconds, the first time a package is read: the place of what is new shows now.
                if is_new && done.is_ok() {
                    let shown = self.open.shown();
                    self.emit(Event::SlideShown(shown));
                }
                self.did(done);
            }
            SlideRequest::Select(selection) => {
                let shown = self.open.select(&selection);
                self.emit(Event::SlideShown(shown));
                // The page of a layout or a theme comes with the next delta.
                self.stale |= self.open.shown_design().is_some();
            }
            SlideRequest::Input(input) => {
                let done = self.open.input(input).map_err(|error| error.to_string());
                self.did(done);
                let shown = self.open.shown();
                self.emit(Event::SlideShown(shown));
            }
            SlideRequest::Undo => {
                let done = self.open.undo().map_err(|error| error.to_string());
                self.did(done);
            }
            SlideRequest::Redo => {
                let done = self.open.redo().map_err(|error| error.to_string());
                self.did(done);
            }
            SlideRequest::SetSource(text) => {
                let done = self.open.set_source(&text).map_err(|error| error.to_string());
                self.did(done);
            }
            SlideRequest::SetAuthor(author) => self.open.set_author(&author),
            SlideRequest::Save => self.save(false),
            SlideRequest::SaveOver => self.save(true),
            SlideRequest::Reload => {
                let done = self.open.reload().map(|()| true).map_err(|error| error.to_string());
                self.did(done);
            }
            SlideRequest::UseRecovery(text) => {
                let done = self.open.use_recovery(&text).map(|()| true).map_err(|error| error.to_string());
                self.did(done);
            }
            SlideRequest::ForgetRecovery => self.open.forget_recovery(),
            SlideRequest::ShowAll => {
                self.open.forget_reported();
                self.stale = true;
            }
            SlideRequest::Ask(question) => question(&mut self.open),
            SlideRequest::Change(change) => self.change(change),
            SlideRequest::Typeset(typeset) => self.typeset(typeset),
            SlideRequest::Begun(typeset) => self.begun(typeset.0),
            SlideRequest::Settle(answer) => self.settle(&answer),
            SlideRequest::LookOutside(answer) => self.look_now(&answer),
            // Taken by `work` before it gets here.
            SlideRequest::Close => {}
        }
    }

    /// Runs a function that may change the presentation, and shows what it changed.
    fn change(&mut self, change: Change) {
        if change(&mut self.open) {
            // It may have changed a file of the folder rather than the presentation.
            self.open.files_changed();
            self.stale = true;
        }
    }

    /// Saves the presentation and says so.
    fn save(&mut self, over: bool) {
        let there = self.open.folder().file().exists();
        match if over { self.open.save_over() } else { self.open.save() } {
            Ok(()) => {
                self.emit(Event::Saved);
                if !there {
                    self.emit(Event::MadeAgain(self.open.folder().file().display().to_string()));
                }
                // The delta says whether the presentation is modified.
                self.stale = true;
            }
            // The window asks the person what to do.
            Err(FolderError::Changed { .. }) => self.emit(Event::FileChanged(Vec::new())),
            Err(error) => self.emit(Event::Refused(error.to_string())),
        }
    }

    /// Tells what a change did: when it changed something, the pages follow; when it
    /// could not be done, why.
    fn did(&mut self, done: Result<bool, String>) {
        match done {
            Ok(changed) => self.stale |= changed,
            Err(why) => self.emit(Event::Refused(why)),
        }
    }

    /// Shows what changed, as fast as it can be. A short presentation is typeset whole; of a
    /// longer one, only the slide that is shown, alone, and the whole a moment later.
    fn show(&mut self) {
        if (self.open.is_settled() || self.open.is_short()) && self.typeset_now() != Now::Waits {
            return;
        }
        let started = Instant::now();
        let first = self.open.first(&self.engine);
        self.stale = false;
        // Without it, nothing shows the change until the whole does: that is started at once.
        self.typesetting.changed(first.is_none());
        if let Some(delta) = first {
            let took = started.elapsed().as_secs_f64() * 1e3;
            log::debug!("slide shown alone: revision {}, {took:.1} ms", delta.revision);
            self.emit(Event::SlideDelta(Box::new(delta)));
        }
    }

    /// Typesets the presentation whole on this thread if it needs it, and sends what changed,
    /// with the selection.
    fn typeset_now(&mut self) -> Now {
        let started = Instant::now();
        if !self.open.is_settled() {
            let mut job = self.open.job();
            job.files = job.files.in_a_hurry();
            let whole = job.run(&self.engine);
            if whole.is_to_wait {
                return Now::Waits;
            }
            if whole.is_early {
                self.typesetting.changed(false);
                self.stale = false;
                self.show_early(whole);
                return Now::Early;
            }
            self.open.take(whole);
        }
        let delta = self.open.delta(&self.engine);
        self.stale = false;
        self.typesetting.settled();
        log::debug!("slides shown: revision {}, {:.1} ms", delta.revision, started.elapsed().as_secs_f64() * 1e3);
        self.settled = Settled {
            revision: delta.revision,
            page_count: delta.slides.len(),
            diagnostics: delta.diagnostics.clone(),
            old_numbers: false,
        };
        self.emit(Event::SlideDelta(Box::new(delta)));
        Now::Whole
    }

    /// Typesets what changed, and tells a script how it came out.
    fn settle(&mut self, answer: &Sender<Settled>) {
        if !self.open.is_settled() {
            self.wait_for_pages();
        }
        if (self.stale || !self.open.is_settled()) && self.typeset_now() != Now::Whole {
            self.typeset_and_wait();
        }
        // The script may have stopped waiting.
        let _ = answer.send(self.settled.clone());
    }

    /// Shows what the other thread has while its run goes on: of an earlier state when something was done since, which
    /// is shown next.
    fn begun(&mut self, whole: SlideWhole) {
        if self.typesetting.is_running() {
            self.show_early(whole);
        }
    }

    /// Shows the presentation without the Typst code of its own that is still tried elsewhere.
    fn show_early(&mut self, whole: SlideWhole) {
        if self.open.take(whole) {
            let delta = self.open.delta(&self.engine);
            self.emit(Event::SlideDelta(Box::new(delta)));
        }
    }

    /// Waits for the pages that another thread is making, when they are those of the presentation as it
    /// is: made here too, both would take twice as long.
    fn wait_for_pages(&mut self) {
        if !self.typesetting.is_running() || self.apart != Some(self.open.state()) {
            return;
        }
        if let Some(SlideRequest::Typeset(typeset)) =
            self.requests.wait_for(|request| matches!(request, SlideRequest::Typeset(_)))
        {
            self.typeset(typeset);
        }
    }

    /// Has the presentation typeset whole on another thread, waits until it is, and sends what changed.
    fn typeset_and_wait(&mut self) {
        while !self.open.is_settled() {
            // One that is going on is of an earlier state.
            if !self.typesetting.is_running() {
                self.typeset_apart();
            }
            let came = self.requests.wait_for(|request| matches!(request, SlideRequest::Typeset(_)));
            let Some(SlideRequest::Typeset(typeset)) = came else { return };
            let failed = typeset.is_none();
            self.typeset(typeset);
            if failed {
                return;
            }
        }
        self.typeset_now();
    }

    /// Has the presentation as it is now typeset whole on another thread.
    fn typeset_apart(&mut self) {
        let job = self.open.job();
        self.apart = Some(job.state);
        let sent = |whole: Option<_>| SlideRequest::Typeset(whole.map(|whole| Box::new(TypesetSlides(whole))));
        let run = move |engine: &Engine, session: &Sender<SlideRequest>| {
            // The presentation may have been closed meanwhile: nobody receives.
            let session = session.clone();
            job.run_showing(engine, move |whole| {
                drop(session.send(SlideRequest::Begun(Box::new(TypesetSlides(whole)))))
            })
        };
        self.typesetting.start(run, sent);
    }

    /// Takes the pages typeset on the other thread. When the presentation changed meanwhile,
    /// what is new in them is sent with what changed since.
    fn typeset(&mut self, typeset: Option<Box<TypesetSlides>>) {
        self.typesetting.ended();
        let Some(typeset) = typeset else { return self.failed() };
        if self.open.take(typeset.0) {
            self.stale = true;
        }
    }

    /// Asks whether the dictionaries being read have come. When one has, the pages are sent
    /// again with the misspelled words.
    fn meet_dictionaries(&mut self) {
        if self.open.dictionaries_have_come() {
            log::debug!("a dictionary has come");
            self.stale = true;
        }
    }

    /// Writes the recovery copy, when there is something new to keep.
    fn keep_copy(&mut self) {
        self.kept = Instant::now();
        if let Err(error) = self.open.keep_recovery() {
            self.emit(Event::Refused(format!("Could not save the recovery copy: {error}")));
        }
    }

    /// What is done when nothing is asked: a look at the files.
    fn look_after(&mut self) {
        let outside = self.open.look_outside();
        if outside != Outside::Nothing {
            if outside == Outside::Conflict {
                // It changes nothing here: the window asks the person.
                return self.emit(Event::FileChanged(Vec::new()));
            }
            self.stale = true;
            self.emit(Event::Outside(outside));
        }
    }

    /// Looks at the files because a program is about to read, and tells it when that is done.
    fn look_now(&mut self, answer: &Sender<()>) {
        if !self.open.in_step() {
            self.look_after();
        }
        let _ = answer.send(());
    }

    /// Sends an event to the app.
    fn emit(&self, event: Event) {
        self.listener.tell(event);
    }
}
