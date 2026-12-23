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
//! The thread typesets when its queue is empty: three keys pressed while it was busy
//! are applied one after the other, then typeset once.
//!
//! Everything the thread does is a call to [`OpenDocument`], where the logic is.

use serde::Serialize;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use ts_rs::TS;

use decker_doc::edit::Command;
use decker_doc::{Diagnostic, Position};
use decker_typeset::Engine;

use crate::folder::FolderError;
use crate::macros::MacroEvent;
use crate::open::{Delta, Done, Input, OpenDocument, Outside, Shown};
use crate::slides::{InkChange, Presenting, SlideDelta, SlideShown};
use crate::window::WindowRequest;

/// How long the thread waits for a request before looking after the files.
pub(crate) const TICK: Duration = Duration::from_millis(500);

/// How long it waits while a dictionary is being read, before asking whether it has come.
pub(crate) const SOON: Duration = Duration::from_millis(20);

/// How often a recovery copy is written while the document has unsaved changes.
pub(crate) const RECOVERY_EVERY: Duration = Duration::from_secs(15);

/// What is said when the thread met a mistake of decker itself. The host, which writes the
/// report of it, says where the report is instead.
pub(crate) const PANICKED: &str = "decker met a problem and could not do this.";

/// A function run on the thread with the open document: see [`Session::ask`].
///
/// `Box<dyn FnOnce…>` is "some function, whichever, behind a pointer": functions
/// written in different places are different types, and the box lets one channel carry
/// them all. `Send` says it may cross to another thread.
type Question = Box<dyn FnOnce(&OpenDocument) + Send>;

/// A function run on the thread that may change the document, and says what it did if it
/// did: see [`Session::change`].
type Change = Box<dyn FnOnce(&mut OpenDocument) -> Option<Done> + Send>;

/// What a document is like once typesetting has caught up with every change asked so far:
/// what a script waits for before it exports or counts pages (see [`Session::settle`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Settled {
    /// The revision typeset.
    pub revision: u64,
    /// How many pages there are.
    pub page_count: usize,
    /// Everything there is to say about the document, the most serious first.
    pub diagnostics: Vec<Diagnostic>,
}

/// What an app asks of an open document.
pub enum Request {
    /// The person pressed a key or used the mouse: see [`Input`]. This is how a window
    /// edits; the selection is kept by the session.
    Input(Input),
    /// Run an editing command directly, whatever the selection (a panel changes a
    /// figure, the layout). `before` is where the caret is.
    Run {
        /// The command.
        command: Command,
        /// Where the caret is.
        before: Option<Position>,
    },
    /// Make the document the one this source describes: what the source editor sends.
    SetSource(String),
    /// Show, as tracked changes, what changed since this earlier text of the document
    /// (a version of its history).
    ShowChangesSince(String),
    /// Show, as tracked changes signed with their name, what a co-author changed in
    /// their copy of the document.
    Receive {
        /// The text both copies started from.
        base: String,
        /// The text of the co-author's copy.
        theirs: String,
        /// The co-author's name.
        author: String,
    },
    /// Undo the last command. The position is where the caret is.
    Undo(Option<Position>),
    /// Do again the last command undone.
    Redo(Option<Position>),
    /// From now on, sign tracked changes and comments with this name.
    SetAuthor(String),
    /// Save the document.
    Save,
    /// Read the document again from its file, dropping unsaved changes.
    Reload,
    /// Take the text of the recovery copy as the document.
    UseRecovery(String),
    /// Drop the recovery copy.
    ForgetRecovery,
    /// Typeset again: a file the document shows changed (a drawing of it was saved).
    /// The pages that changed are sent.
    Refresh,
    /// Send every page again: a window opened on the document.
    ShowAll,
    /// Run a function on the document: made by [`Session::ask`].
    Ask(Question),
    /// Run a function that changes the document: made by [`Session::change`].
    Change(Change),
    /// Typeset now if the document changed, and say how it came out: made by
    /// [`Session::settle`].
    Settle(Sender<Settled>),
    /// Say something to the windows of this session once everything asked before is done
    /// (and typeset, if the document changed): a window asks the others for something
    /// that must come after the edits it just sent (see [`WindowRequest`]).
    Say(Box<Event>),
    /// Stop the thread.
    Close,
}

/// What an open document, project or presentation tells the app.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Event {
    /// A command, an undo or a redo was done: where the caret goes. The pages follow in
    /// a [`Event::Delta`].
    Done(Done),
    /// A request could not be done, with why as a sentence. The document is unchanged.
    Refused(String),
    /// The document as it is now: the pages that changed, the diagnostics, the counts.
    Delta(Delta),
    /// What to draw of the selection: the caret, the boxes behind selected text. Sent
    /// when the selection moves, and after each [`Event::Delta`] (the pages moved
    /// under it).
    Shown(Shown),
    /// The document was saved.
    Saved,
    /// The files changed outside decker.
    Outside(Outside),
    /// The presentation as it is now: the pages of the slides that changed, what is
    /// selected, the diagnostics. What a presentation sends where a document sends
    /// [`Event::Delta`] (see [`crate::SlideSession`]).
    SlideDelta(Box<SlideDelta>),
    /// What is selected in a presentation moved, and nothing else changed: what to draw
    /// of it.
    SlideShown(SlideShown),
    /// The moment a presentation is presented at moved: what the audience is to see.
    /// Not sent by a session but by the host, to every window of the presentation,
    /// when the presenter's window says so (see [`Presenting`]).
    Presenting(Presenting),
    /// The ink drawn over a slide or page changed (decker Talk's pen). Sent by the host, as
    /// [`Event::Presenting`] is.
    Ink(InkChange),
    /// What a macro run from this window is doing (see [`MacroEvent`]). Sent by the host, not
    /// by the session.
    Macro(MacroEvent),
    /// An assistant that works on this document came, did something, asks something or went
    /// (see [`crate::AssistantState`]). Sent by the host, not by the session.
    Assistant(crate::AssistantState),
    /// A window of this session asks the others for something (see [`WindowRequest`]).
    /// Sent by the host when a window says so, after the edits it made before.
    Window(WindowRequest),
    /// The session was closed. Sent by the host, so that a window that only follows the
    /// session (a manager in a window of its own) knows to go away.
    Closed,
    /// The file (`.dkw`, `.dks`) was changed by someone else since it was opened here, so
    /// saving did not write it. The window asks the person: replace their version, save
    /// a copy elsewhere, or keep working; the first is the host's `SaveOver` call.
    /// Sent by the host, not by the session.
    FileChanged,
}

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
    /// The first event is a [`Event::Delta`] with every page. Also gives the text of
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
        // The file is read here, on the caller's thread, so that the error comes back
        // as a plain result.
        let (mut open, recovery) = OpenDocument::open(path, author)?;
        let (requests, received) = channel();
        let settled = Settled { revision: 0, page_count: 0, diagnostics: Vec::new() };
        // The first page does not wait for the spell checking.
        open.read_dictionaries_aside();
        let worker = Worker { open, engine, listener: Box::new(listener), stale: true, kept: Instant::now(), settled };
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
        let (answer, answered) = channel();
        let change: Change = Box::new(move |open| {
            let (reply, done) = change(open);
            let _ = answer.send(reply);
            done
        });
        self.requests.send(Request::Change(change)).ok()?;
        answered.recv().ok()
    }

    /// Waits until the document is typeset as it is now (the requests sent before are
    /// done first), and says how it came out. `None` when the session is closed.
    pub fn settle(&self) -> Option<Settled> {
        let (answer, answered) = channel();
        self.requests.send(Request::Settle(answer)).ok()?;
        answered.recv().ok()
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
    /// Whether the document changed since it was last typeset.
    stale: bool,
    /// When a recovery copy was last looked after.
    kept: Instant,
    /// How the last typesetting came out, for [`Session::settle`].
    settled: Settled,
}

impl Worker {
    /// The life of the thread: do what is asked; when nothing is, typeset if needed and
    /// look after the files.
    fn work(mut self, received: &Receiver<Request>) {
        loop {
            // With work waiting to be shown, only take what is already in the queue;
            // otherwise sleep until a request comes or it is time to look around.
            let next = if self.stale {
                received.try_recv().map_err(|_| RecvTimeoutError::Timeout)
            } else {
                received.recv_timeout(if self.open.awaits_dictionaries() { SOON } else { TICK })
            };
            match next {
                Ok(Request::Close) => break,
                Ok(request) => self.guarded(|worker| worker.handle(request)),
                Err(RecvTimeoutError::Timeout) if self.stale => self.guarded(Worker::show),
                Err(RecvTimeoutError::Timeout) if self.open.awaits_dictionaries() => {
                    self.guarded(Worker::meet_dictionaries);
                }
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
            // Not typeset again until something changes: it would fail for ever.
            self.stale = false;
            // Writing the copy goes through the same document: it may fail the same way.
            let _ = catch_unwind(AssertUnwindSafe(|| self.open.keep_recovery()));
            self.emit(Event::Refused(PANICKED.to_string()));
        }
    }

    /// Does one request.
    fn handle(&mut self, request: Request) {
        match request {
            Request::Input(input) => match self.open.input(input) {
                // The document changed: the selection is sent with the new pages.
                Ok(true) => self.stale = true,
                Ok(false) => {
                    let shown = self.open.shown();
                    self.emit(Event::Shown(shown));
                }
                Err(error) => self.emit(Event::Refused(error.to_string())),
            },
            Request::Run { command, before } => {
                let done = self.open.run(command, before).map(Some).map_err(|error| error.to_string());
                self.did(done);
            }
            Request::SetSource(text) => {
                let done = self.open.set_source(&text).map_err(|error| error.to_string());
                self.did(done);
            }
            Request::ShowChangesSince(earlier) => {
                match self.open.show_changes_since(&earlier) {
                    // The person asked to see changes: seeing none must not look like
                    // nothing happened.
                    Ok(None) => self.emit(Event::Refused("Nothing differs from that version.".to_string())),
                    done => self.did(done.map_err(|error| error.to_string())),
                }
            }
            Request::Receive { base, theirs, author } => {
                let done = self.open.receive(&base, &theirs, &author).map_err(|error| error.to_string());
                self.did(done);
            }
            Request::Undo(caret) => {
                let done = self.open.undo(caret).map_err(|error| error.to_string());
                self.did(done);
            }
            Request::Redo(caret) => {
                let done = self.open.redo(caret).map_err(|error| error.to_string());
                self.did(done);
            }
            Request::Save => self.save(),
            Request::Reload => self.replaced(|open| open.reload()),
            Request::UseRecovery(text) => self.replaced(|open| open.use_recovery(&text)),
            Request::ForgetRecovery => self.open.forget_recovery(),
            Request::SetAuthor(author) => self.open.set_author(&author),
            // The files changed under the document (a drawing was saved): typeset again.
            Request::Refresh => self.stale = true,
            Request::ShowAll => {
                self.open.forget_reported();
                self.stale = true;
            }
            Request::Ask(question) => question(&self.open),
            Request::Change(change) => {
                if let Some(done) = change(&mut self.open) {
                    self.stale = true;
                    self.emit(Event::Done(done));
                }
            }
            Request::Settle(answer) => self.settle(&answer),
            Request::Say(event) => self.say(*event),
            // Taken by `work` before it gets here.
            Request::Close => {}
        }
    }

    /// Says something to the windows once what was asked before is drawn: a request to show the
    /// selection must come after the selection moved.
    fn say(&mut self, event: Event) {
        if self.stale {
            self.show();
        }
        self.emit(event);
    }

    /// Saves the document and says so.
    fn save(&mut self) {
        let started = Instant::now();
        match self.open.save() {
            Ok(()) => {
                log::debug!("text written in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
                self.emit(Event::Saved);
                // The delta says whether the document is modified.
                self.stale = true;
            }
            Err(error) => self.emit(Event::Refused(error.to_string())),
        }
    }

    /// Typesets if the document changed, and tells a script how it came out.
    fn settle(&mut self, answer: &Sender<Settled>) {
        if self.stale {
            self.show();
        }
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

    /// Typesets the document and sends what changed.
    fn show(&mut self) {
        let started = Instant::now();
        let delta = self.open.refresh(&self.engine);
        self.stale = false;
        log::debug!("document shown: revision {}, {:.1} ms", delta.revision, started.elapsed().as_secs_f64() * 1e3);
        self.settled =
            Settled { revision: delta.revision, page_count: delta.page_count, diagnostics: delta.diagnostics.clone() };
        self.emit(Event::Delta(delta));
        let shown = self.open.shown();
        self.emit(Event::Shown(shown));
    }

    /// Asks whether the dictionaries being read have come. When one has, the pages are sent
    /// again with the misspelt words.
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
            self.emit(Event::Refused(format!("The recovery copy cannot be written: {error}")));
        }
    }

    /// What is done when nothing is asked: a look at the files.
    fn look_after(&mut self) {
        let outside = self.open.look_outside();
        if outside != Outside::Nothing {
            // A conflict changes nothing; anything else is shown.
            self.stale = outside != Outside::Conflict;
            self.emit(Event::Outside(outside));
        }
    }

    /// Sends an event to the app.
    fn emit(&mut self, event: Event) {
        (self.listener)(event);
    }
}
