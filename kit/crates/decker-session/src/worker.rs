//! The thread of an open document.
//!
//! Typesetting takes a few hundredths of a second, sometimes more. Done on the thread
//! that draws the window, it would freeze the window at every key. So each open
//! document lives on a thread of its own: the app sends it [`Request`]s and goes on;
//! the thread answers with [`Event`]s when it has something to show.
//!
//! How the two talk:
//!
//! - **A channel** carries the requests. A channel is a queue between threads: one end
//!   sends, the other receives, in order.
//! - **A function given at opening** receives the events. The app decides there what an
//!   event becomes (a message to its window, say).
//! - **A question** ([`Session::ask`]) is a function sent to the thread, which runs it
//!   on the document and sends the answer back.
//!
//! The thread shows what changed when its queue is empty: three keys pressed while it was
//! busy are applied one after the other, then shown once.
//!
//! A document of a few pages is typeset whole for that. A longer one takes longer than the
//! time between two keys, so it is shown in two steps ([`Typesetting`] says when):
//!
//! - at once, an **echo** ([`Event::Echo`]): what changed, put on the pages there are;
//! - when the person stops for a moment, the **whole**, typeset on a thread of its own while
//!   this one goes on answering. Its result comes back through the same channel as the
//!   requests ([`Request::Typeset`]). When keys came in the meantime, their echo is made again
//!   on the new pages, and the whole is typeset again later: work is never piled up.
//!
//! Everything the thread does is a call to [`OpenDocument`], where the logic is.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use decker_container::KeptWork;
use decker_typeset::Engine;

use crate::folder::FolderError;
use crate::open::{Done, OpenDocument, Outside};
use crate::requests::Begun;
use crate::requests::{Change, Event, Question, Request, Settled, Typeset};
use crate::typesetting::Typesetting;

/// How long the thread waits for a request before looking after the files.
pub(crate) const TICK: Duration = Duration::from_millis(500);

/// How long it waits while a dictionary is being read, before asking whether it has come.
pub(crate) const SOON: Duration = Duration::from_millis(20);

/// How often a recovery copy is written while the document has unsaved changes.
pub(crate) const RECOVERY_EVERY: Duration = Duration::from_secs(15);

/// What is said when the thread met a mistake of decker itself. The host, which writes the
/// report of it, says where the report is instead.
pub(crate) const PANICKED: &str = "Could not do this: decker met an internal problem. Choose Help ▸ Copy \
 diagnostics to report it.";

/// The function an app gives to receive the events. `FnMut` because it may keep
/// something it changes at each call (a counter, a channel).
type Listener = Box<dyn FnMut(Event) + Send>;

/// An open document on its thread, as the app holds it.
///
/// Dropping the session stops the thread.
pub struct Session {
    /// The end of the channel requests are sent into.
    requests: Sender<Request>,
    /// The thread, to wait for when closing. `Option` so that it can be taken out.
    thread: Option<JoinHandle<()>>,
}

impl Session {
    /// Opens the document at a path and starts its thread.
    ///
    /// - `author` signs tracked changes and comments;
    /// - `engine` is shared by all the sessions of an app (`Arc` is a pointer several
    ///   owners can hold: the fonts are loaded once);
    /// - `listener` is called on the session's thread with each event.
    ///
    /// The first event is a [`Event::Delta`] with every page, or, for a long document, a
    /// [`Event::Echo`] with the first pages. Also gives the text of
    /// the recovery copy when there is one: ask the person, then send
    /// [`Request::UseRecovery`] or [`Request::ForgetRecovery`].
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the document cannot be read; no thread is started.
    pub fn open(
        path: &Path,
        author: &str,
        engine: Arc<Engine>,
        listener: impl FnMut(Event) + Send + 'static,
    ) -> Result<(Session, Option<String>), FolderError> {
        Session::open_keeping(path, author, None, engine, listener)
    }

    /// As [`Session::open`], with the place where this computer keeps unsaved work (see
    /// [`OpenDocument::open_keeping`]).
    ///
    /// # Errors
    ///
    /// The same as [`Session::open`].
    pub fn open_keeping(
        path: &Path,
        author: &str,
        place: Option<KeptWork>,
        engine: Arc<Engine>,
        listener: impl FnMut(Event) + Send + 'static,
    ) -> Result<(Session, Option<String>), FolderError> {
        // The file is read here, on the caller's thread, so that the error comes back
        // as a plain result.
        let (mut open, recovery) = OpenDocument::open_keeping(path, author, place)?;
        let (requests, received) = channel();
        // The thread also sends to itself, what is typeset on another.
        let typesetting = Typesetting::new(Arc::clone(&engine), requests.clone());
        let settled = Settled { revision: 0, page_count: 0, diagnostics: Vec::new(), old_numbers: false };
        // The first page does not wait for the spell checking.
        open.read_dictionaries_aside();
        let worker = Worker {
            open,
            engine,
            listener: Box::new(listener),
            stale: true,
            typesetting,
            kept: Instant::now(),
            settled,
        };
        // `move` gives the worker to the new thread: from here on, only that thread
        // touches the document.
        let thread = crate::room::spawn(move || worker.work(&received));
        Ok((Session { requests, thread: Some(thread) }, recovery))
    }

    /// Sends a request. It is done later, on the session's thread; what it did comes
    /// back as events.
    pub fn send(&self, request: Request) {
        // Sending fails only when the thread is gone, after `Close`: there is then
        // nobody to do the request, and nothing to do about it.
        let _ = self.requests.send(request);
    }

    /// Asks a question about the document: runs `question` on the session's thread,
    /// after the requests sent before, and waits for its answer.
    ///
    /// ```no_run
    /// # fn example(session: &decker_session::Session) {
    /// let words = session.ask(|open| decker_session::count(open.document()).words);
    /// # }
    /// ```
    ///
    /// `None` when the session is closed.
    pub fn ask<T: Send + 'static>(&self, question: impl FnOnce(&OpenDocument) -> T + Send + 'static) -> Option<T> {
        self.ask_later(question)?.recv().ok()
    }

    /// Asks a question as [`Session::ask`] does, without waiting: the answer comes in the
    /// channel given back. `None` when the session is closed.
    pub fn ask_later<T: Send + 'static>(
        &self,
        question: impl FnOnce(&OpenDocument) -> T + Send + 'static,
    ) -> Option<Receiver<T>> {
        // A channel made for this one answer.
        let (answer, answered) = channel();
        let question: Question = Box::new(move |open| {
            let _ = answer.send(question(open));
        });
        self.requests.send(Request::Ask(question)).ok()?;
        Some(answered)
    }

    /// Runs a function that may change the open document, and waits for its answer. The
    /// function gives the answer, and what it did to the document (`None` when nothing
    /// changed): the pages are then sent again, as after any command.
    ///
    /// `None` when the session is closed.
    pub fn change<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut OpenDocument) -> (T, Option<Done>) + Send + 'static,
    ) -> Option<T> {
        self.change_later(change)?.recv().ok()
    }

    /// Runs a function as [`Session::change`] does, without waiting: the answer comes in the
    /// channel given back. `None` when the session is closed.
    pub fn change_later<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut OpenDocument) -> (T, Option<Done>) + Send + 'static,
    ) -> Option<Receiver<T>> {
        let (answer, answered) = channel();
        let change: Change = Box::new(move |open| {
            let (reply, done) = change(open);
            let _ = answer.send(reply);
            done
        });
        self.requests.send(Request::Change(change)).ok()?;
        Some(answered)
    }

    /// Waits until the document is typeset as it is now (the requests sent before are
    /// done first), and says how it came out. `None` when the session is closed.
    pub fn settle(&self) -> Option<Settled> {
        self.settle_later()?.recv().ok()
    }

    /// Has the document typeset as [`Session::settle`] does, without waiting: how it came out is
    /// said in the channel given back. `None` when the session is closed.
    pub fn settle_later(&self) -> Option<Receiver<Settled>> {
        let (answer, answered) = channel();
        self.requests.send(Request::Settle(answer)).ok()?;
        Some(answered)
    }

    /// Looks at the files now, for a program that reads the document right after a file was written:
    /// the look that is made when nothing is asked may be half a second away, or further when much
    /// is asked. The channel says when it is done; what was read again comes as events, before. Not
    /// in the middle of a step, which must stay one that can be taken back.
    pub fn look_later(&self) -> Option<Receiver<()>> {
        let (answer, answered) = channel();
        self.requests.send(Request::LookOutside(answer)).ok()?;
        Some(answered)
    }

    /// Stops the thread and waits for it. If the document has unsaved changes, a
    /// recovery copy is written first.
    pub fn close(mut self) {
        self.stop();
    }

    /// Asks the thread to stop and waits until it has.
    fn stop(&mut self) {
        let _ = self.requests.send(Request::Close);
        if let Some(thread) = self.thread.take() {
            // `join` waits for the thread. Its error is a panic of the thread, already
            // reported by Rust.
            let _ = thread.join();
        }
    }
}

// `Drop` is what Rust runs when a value goes away: a session nobody holds any more
// does not leave its thread behind.
impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What lives on the thread.
struct Worker {
    /// The open document.
    open: OpenDocument,
    /// The typesetter.
    engine: Arc<Engine>,
    /// Where events go.
    listener: Listener,
    /// Whether something changed since the window was last told.
    stale: bool,
    /// When the whole document is typeset.
    typesetting: Typesetting<Request>,
    /// When a recovery copy was last looked after.
    kept: Instant,
    /// How the last typesetting came out, for [`Session::settle`].
    settled: Settled,
}

impl Worker {
    /// The life of the thread: do what is asked; when nothing is, show what changed, have the
    /// whole typeset when it is time, and look after the files.
    fn work(mut self, received: &Receiver<Request>) {
        loop {
            // With work waiting to be shown, only take what is already in the queue;
            // otherwise sleep until a request comes or it is time to look around.
            let dictionaries = self.open.awaits_dictionaries();
            let due = self.typesetting.due();
            let next = if self.stale {
                received.try_recv().map_err(|_| RecvTimeoutError::Timeout)
            } else {
                let rest = if dictionaries { SOON } else { TICK };
                received.recv_timeout(due.map_or(rest, |due| due.min(rest)))
            };
            match next {
                Ok(Request::Close) => break,
                Ok(request) => self.guarded(|worker| worker.handle(request)),
                Err(RecvTimeoutError::Timeout) if self.stale => self.guarded(Worker::show),
                Err(RecvTimeoutError::Timeout) if self.typesetting.due() == Some(Duration::ZERO) => {
                    self.guarded(Worker::typeset_apart);
                }
                Err(RecvTimeoutError::Timeout) if dictionaries => self.guarded(Worker::meet_dictionaries),
                Err(RecvTimeoutError::Timeout) => self.guarded(Worker::look_after),
                // Every `Session` is gone: nobody can ask anything any more.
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

    /// Does a part of the work, and goes on when it panics (a mistake of decker): the
    /// work is kept in the recovery copy, the person is told, and the document stays open
    /// rather than leaving a window that nothing answers.
    fn guarded(&mut self, work: impl FnOnce(&mut Worker)) {
        // `AssertUnwindSafe`: a command that stopped half way may leave the document half
        // changed, which is still a document; the recovery copy lets the person compare.
        if catch_unwind(AssertUnwindSafe(|| work(self))).is_err() {
            self.failed();
        }
    }

    /// What follows a mistake of decker met while showing or changing the document.
    fn failed(&mut self) {
        // Not typeset again until something changes: it would fail for ever.
        self.stale = false;
        self.typesetting.forget();
        // Writing the copy goes through the same document: it may fail the same way.
        let _ = catch_unwind(AssertUnwindSafe(|| self.open.keep_recovery()));
        self.emit(Event::Refused(PANICKED.to_string()));
    }

    /// Does one request.
    fn handle(&mut self, request: Request) {
        match request {
            Request::Input(input) => match self.open.input(input) {
                // The document changed: the selection is sent with the new pages.
                Ok(true) => self.stale = true,
                Ok(false) => self.emit_shown(),
                Err(error) => self.emit(Event::Refused(error.to_string())),
            },
            Request::Save => self.save(false),
            Request::SaveOver => self.save(true),
            Request::Reload => self.replaced(|open| open.reload()),
            Request::ReloadChapters => self.replaced(|open| open.reload_chapters()),
            Request::UseRecovery(text) => self.replaced(|open| open.use_recovery(&text)),
            Request::ForgetRecovery => self.open.forget_recovery(),
            Request::SetAuthor(author) => self.open.set_author(&author),
            // The files changed under the document (a drawing was saved): typeset again.
            Request::Refresh => {
                self.open.files_changed();
                self.stale = true;
            }
            Request::UpdateNumbers => {
                if self.open.update_numbers() {
                    // Nobody is typing: it is not made to wait.
                    self.typesetting.changed(true);
                    self.stale = true;
                }
            }
            Request::Look { first, last } => self.look(first, last),
            Request::Typeset(typeset) => self.typeset(typeset),
            Request::Begun(begun) => self.begun(*begun),
            Request::ShowAll => {
                self.open.forget_reported();
                self.stale = true;
            }
            Request::Ask(question) => question(&self.open),
            Request::Change(change) => {
                if let Some(done) = change(&mut self.open) {
                    self.did(Ok(Some(done)));
                }
            }
            Request::Settle(answer) => self.settle(&answer),
            Request::LookOutside(answer) => self.look_now(&answer),
            Request::Say(event) => self.say(*event),
            Request::ShowChangesSince(earlier) => {
                // Without a difference nothing changes: the panel that asked says that there is none.
                let done = self.open.show_changes_since(&earlier).map_err(|error| error.to_string());
                self.did(done);
            }
            edit => {
                let done = self.edit(edit);
                self.did(done);
            }
        }
    }

    /// Does a request that edits the document as a whole command does. The error says why it
    /// could not be done.
    fn edit(&mut self, request: Request) -> Result<Option<Done>, String> {
        let open = &mut self.open;
        match request {
            Request::Run { command, before } => open.run(command, before).map(Some).map_err(|error| error.to_string()),
            Request::SetSource(text) => open.set_source(&text).map_err(|error| error.to_string()),
            Request::Receive { base, theirs, author } => {
                open.receive(&base, &theirs, &author).map_err(|error| error.to_string())
            }
            Request::Undo(caret) => open.undo(caret).map_err(|error| error.to_string()),
            Request::Redo(caret) => open.redo(caret).map_err(|error| error.to_string()),
            // `Close` is taken by `work`, the others by `handle`.
            _ => Ok(None),
        }
    }

    /// Notes which pages the window shows, and sends the pictures it lacks.
    fn look(&mut self, first: usize, last: usize) {
        let pages = self.open.look(first, last);
        if !pages.is_empty() {
            self.emit(Event::Pages(pages));
        }
    }

    /// Says something to the windows once what was asked before is drawn: a request to show the
    /// selection must come after the selection moved.
    fn say(&mut self, event: Event) {
        self.catch_up();
        self.emit(event);
    }

    /// Saves the document and says so.
    fn save(&mut self, over: bool) {
        let started = Instant::now();
        let there = self.open.file().exists();
        match if over { self.open.save_over() } else { self.open.save() } {
            Ok(left) => {
                log::debug!("text written in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
                self.emit(Event::Saved);
                if !there {
                    self.emit(Event::MadeAgain(self.open.file().display().to_string()));
                }
                if !left.is_empty() {
                    self.emit(Event::LeftBehind(left));
                }
                // The delta says whether the document is modified.
                self.stale = true;
            }
            // The window asks the person what to do.
            Err(FolderError::Changed { .. }) => self.emit(Event::FileChanged(self.open.chapters_changed())),
            Err(error) => self.emit(Event::Refused(error.to_string())),
        }
    }

    /// Has the pages show the document as it is, typeset whole, before anything else is done.
    fn catch_up(&mut self) {
        if !self.open.is_settled() {
            self.typeset_now();
        } else if self.stale {
            self.show_whole();
        }
    }

    /// Typesets if the document changed, and tells a script how it came out.
    fn settle(&mut self, answer: &Sender<Settled>) {
        self.catch_up();
        // The script may have stopped waiting.
        let _ = answer.send(self.settled.clone());
    }

    /// Tells what a command, an undo or a redo did.
    fn did(&mut self, done: Result<Option<Done>, String>) {
        match done {
            Ok(Some(done)) => {
                self.stale = true;
                self.emit(Event::Done(done));
            }
            // Nothing to undo or redo: nothing to say.
            Ok(None) => {}
            Err(why) => self.emit(Event::Refused(why)),
        }
    }

    /// Runs something that puts another document in the place of the open one.
    fn replaced(&mut self, replace: impl FnOnce(&mut OpenDocument) -> Result<(), FolderError>) {
        match replace(&mut self.open) {
            Ok(()) => self.stale = true,
            Err(error) => self.emit(Event::Refused(error.to_string())),
        }
    }

    /// Shows what changed, as fast as it can be: see the start of this file.
    fn show(&mut self) {
        if self.open.is_settled() {
            // Nothing to typeset: a save, a dictionary that came.
            return self.show_whole();
        }
        if self.open.view().is_short() {
            return self.typeset_now();
        }
        let started = Instant::now();
        let first = self.open.view().geometry().is_none();
        let echo = if first { self.open.preview(&self.engine) } else { self.open.echo(&self.engine) };
        self.stale = false;
        match echo {
            Some(echo) => {
                let took = started.elapsed().as_secs_f64() * 1e3;
                log::debug!("echo shown: revision {}, {} patches, {took:.1} ms", echo.revision, echo.patches.len());
                self.typesetting.changed(first);
                self.emit(Event::Echo(echo));
                self.emit_shown();
            }
            // A short document just opened.
            None if first => self.typeset_now(),
            // Nothing shows the change until the whole does.
            None => self.typesetting.changed(true),
        }
    }

    /// Typesets the document whole on this thread, and sends what changed.
    fn typeset_now(&mut self) {
        let whole = self.open.job().run(&self.engine);
        self.open.take(whole);
        self.show_whole();
    }

    /// Has the document as it is now typeset whole on another thread.
    fn typeset_apart(&mut self) {
        let job = self.open.job();
        let sent = |whole: Option<_>| Request::Typeset(whole.map(|whole| Box::new(Typeset(whole))));
        let run = move |engine: &Engine, session: &Sender<Request>| {
            // The document may have been closed meanwhile: nobody receives.
            let early = |early| drop(session.send(Request::Begun(Box::new(Begun(early)))));
            job.run_showing(engine, Some(&early))
        };
        self.typesetting.start(run, sent);
    }

    /// Shows what the other thread has typeset so far: the chapter that was edited. The others
    /// come when it is done.
    fn begun(&mut self, begun: Begun) {
        if self.open.take_early(begun.0) {
            self.show();
        }
    }

    /// Takes the pages typeset on the other thread.
    fn typeset(&mut self, typeset: Option<Box<Typeset>>) {
        self.typesetting.ended();
        let Some(typeset) = typeset else { return self.failed() };
        // Pages typeset on this thread since are newer.
        if !self.open.take(typeset.0) {
            return;
        }
        if self.open.is_settled() {
            self.show_whole();
        } else {
            // Keys came in the meantime: they are shown on the new pages.
            self.show();
        }
    }

    /// Sends the pages as typeset whole, with everything there is to say about the document.
    fn show_whole(&mut self) {
        let started = Instant::now();
        let delta = self.open.delta();
        self.stale = false;
        self.typesetting.settled();
        log::debug!("document shown: revision {}, {:.1} ms", delta.revision, started.elapsed().as_secs_f64() * 1e3);
        self.settled = Settled {
            revision: delta.revision,
            page_count: delta.page_count,
            diagnostics: delta.diagnostics.clone(),
            old_numbers: delta.old_numbers,
        };
        self.emit(Event::Delta(delta));
        self.emit_shown();
        self.open.keep_places();
    }

    /// Sends what to draw of the selection.
    fn emit_shown(&mut self) {
        let shown = self.open.shown();
        self.emit(Event::Shown(shown));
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
        log::trace!("recovery copy looked after");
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
                return self.emit(Event::FileChanged(self.open.chapters_changed()));
            }
            self.open.files_changed();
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
    fn emit(&mut self, event: Event) {
        (self.listener)(event);
    }
}
