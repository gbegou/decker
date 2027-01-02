//! The open sessions of an app, and the answers to the calls of its windows.
//!
//! [`Host`] is what every program that shows documents holds, whatever carries its messages: a
//! desktop app, `decker serve`, the Python package, an assistant. It finds the session a
//! [`Call`] is for, hands the call on, and gives the [`Reply`]. It takes no decision about a
//! document: those are the session's.
//!
//! This file has the list of the sessions, how a call finds who answers it, and the calls that open,
//! change, save and close a document. The questions about one are in `questions.rs`; the other
//! subjects are in files of their own too (`slides.rs`, `bibliography.rs`, `macros/`…), as more
//! `impl Host` blocks.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};

use decker_container::{Area, OnlyWindow, Scratch, Working};
use decker_session::{create_exam, ChapterAt, Event, Folder, ProjectSession, Request, Session, SlideRequest};
use decker_typeset::Engine;

use crate::exchange::{fonts_of, import};
use crate::macros::Macros;
use crate::messages::{Call, OpenedKind, Push, Reply, SessionId};
use crate::saving::repacked_by;
use crate::slides::OpenedSlides;
use crate::versions;

/// What a part of the host does with a call: its answer, or the call given back (`Err`) when it is
/// for another part.
type Answerer = fn(&Host, Call) -> Result<Reply, Call>;

/// A session and what is kept beside it.
struct Opened {
    /// The thread that holds the document and answers about it.
    session: Session,
    /// The text of the recovery copy found when the document was opened, until the
    /// person has said what to do with it.
    recovery: Option<String>,
    /// The file of the chapter, for one that is open alone.
    chapter: Option<String>,
}

/// Where pushes go: a function the app gives. `Arc<dyn Fn…>` is a function, whichever
/// it is, that several threads may hold and call (every session has its thread).
pub(crate) type Pusher = Arc<dyn Fn(Push) + Send + Sync>;

/// A question about an open document: a function that reads it and gives the reply.
pub(crate) type Question = Box<dyn FnOnce(&decker_session::OpenDocument) -> Reply + Send>;

/// The sessions of an app. A `Host` is cheap to clone: the clones share the same sessions,
/// which is how the threads of a macro run (`macros/run.rs`) reach the host they belong to.
#[derive(Clone)]
pub struct Host {
    /// The typesetter, shared by the sessions: the fonts are loaded once.
    pub(crate) engine: Arc<Engine>,
    /// Where pushes go.
    pub(crate) pusher: Pusher,
    /// The open sessions. A `Mutex` lets one thread at a time use the list: calls may
    /// come from several windows at once.
    sessions: Arc<Mutex<HashMap<SessionId, Opened>>>,
    /// The open Typst projects (see `project.rs`). They share the numbers of the
    /// sessions: a number names one or the other.
    projects: Arc<Mutex<HashMap<SessionId, Arc<ProjectSession>>>>,
    /// The open presentations (see `slides.rs`), under numbers of the same row.
    pub(crate) presentations: Arc<Mutex<HashMap<SessionId, OpenedSlides>>>,
    /// Which chapters have windows of their own.
    alone: Arc<crate::chapter::OpenAlone>,
    /// The number the next session gets. "Atomic" means it can be raised from several
    /// threads without a lock.
    next: Arc<AtomicU32>,
    /// The macros that run (see `macros/`).
    pub(crate) macros: Arc<Macros>,
    /// Where the working folders of the files that are open are kept (see `files.rs`).
    pub(crate) area: Area,
    /// The files that are open, by session: a `.dkw` or `.dks` file is unpacked in a working
    /// folder, which the session opens. Documents and presentations alike.
    pub(crate) files: Arc<Mutex<HashMap<SessionId, Arc<Mutex<Working>>>>>,
    /// What makes this host the only one with a document that is a folder, by session. A file has
    /// that from its working folder.
    pub(crate) held: Arc<Mutex<HashMap<SessionId, OnlyWindow>>>,
    /// The drawings that are open, by session, with the session of the document they belong
    /// to: saving a drawing saves the file of its document.
    pub(crate) drawings: Arc<Mutex<HashMap<SessionId, SessionId>>>,
    /// The folders of the comparisons that are open (see `comparison.rs`).
    pub(crate) comparisons: Arc<Mutex<HashMap<SessionId, Scratch>>>,
    /// Whether the area was swept of old working folders by this host already.
    pub(crate) swept: Arc<AtomicBool>,
    /// Whether this host only looks at files (decker Talk): it opens a private copy of a
    /// file, which can be open for work in decker Stage at the same time.
    pub(crate) viewing: bool,
    /// The assistants that work on what is open (see `assistants.rs`).
    pub(crate) assistants: Arc<crate::assistants::Assistants>,
    /// What decker Talk presents and draws, and the PDFs opened to be presented (see `talk.rs`).
    pub(crate) talks: Arc<crate::talk::Talks>,
    /// The pictures made small for small views (see `small_views.rs`).
    pub(crate) small: Arc<decker_typeset::small::SmallPictures>,
    /// The libraries that are open by themselves (see `manager/`).
    pub(crate) libraries: Arc<crate::manager::Libraries>,
}

impl Host {
    /// A host without sessions. `pusher` is called, on a session's thread, with what
    /// that session has to show.
    pub fn new(pusher: impl Fn(Push) + Send + Sync + 'static) -> Host {
        Host {
            engine: Arc::new(Engine::new()),
            pusher: Arc::new(pusher),
            sessions: Arc::default(),
            projects: Arc::default(),
            presentations: Arc::default(),
            alone: Arc::default(),
            next: Arc::new(AtomicU32::new(1)),
            macros: Arc::new(Macros::new()),
            area: Area::standard(),
            files: Arc::default(),
            held: Arc::default(),
            drawings: Arc::default(),
            comparisons: Arc::default(),
            swept: Arc::new(AtomicBool::new(false)),
            viewing: false,
            talks: Arc::default(),
            small: Arc::default(),
            assistants: Arc::default(),
            libraries: Arc::default(),
        }
    }

    /// The same host, which first runs the Typst code of a document in another process, as it may never
    /// end (`typesetter.rs`). `program` is a program that starts [`typesetter::work`](crate::typesetter::work) when
    /// its first argument is [`MODE`](crate::typesetter::MODE). The tests, and commands that make one thing, do without.
    #[must_use]
    pub fn typesetting_first_in(mut self, program: &Path) -> Host {
        let engine = Arc::try_unwrap(self.engine).unwrap_or_default();
        self.engine = Arc::new(engine.rehearsed_by(Box::new(crate::typesetter::Typesetters::new(program))));
        self
    }

    /// As [`Host::typesetting_first_in`], in the program that runs, which must be `decker`.
    #[must_use]
    pub fn typesetting_first_elsewhere(self) -> Host {
        // On Linux, the program that runs even when its file was replaced meanwhile, by an update.
        let own = Path::new("/proc/self/exe");
        let program =
            if cfg!(target_os = "linux") && own.exists() { Ok(own.to_path_buf()) } else { std::env::current_exe() };
        match program {
            Ok(program) => self.typesetting_first_in(&program),
            Err(error) => {
                // Started from nowhere, it says of each piece of code why it was not run.
                log::warn!("typesetter: {error}");
                self.typesetting_first_in(Path::new(""))
            }
        }
    }

    /// The same host, keeping the working folders of open files in another place: what the
    /// tests use, so that they touch nothing of the person's.
    #[must_use]
    pub fn with_area(mut self, area: Area) -> Host {
        self.area = area;
        self
    }

    /// The same host, for an app that only looks at files (decker Talk): a `.dkw` or `.dks`
    /// file is opened as a private copy, with no lock, which cannot be saved and leaves
    /// nothing behind, so that a presentation can be presented while it is open in
    /// decker Stage.
    #[must_use]
    pub fn for_viewing(mut self) -> Host {
        self.viewing = true;
        self
    }

    /// Answers a call of a window. While a macro runs on a session, the calls that would change
    /// it are refused (see `macros/mod.rs`).
    ///
    /// Every call is counted and timed on the way, and logged in debug mode; those that are
    /// about the diagnosis itself are not (see `diagnosis/`).
    pub fn call(&self, call: Call) -> Reply {
        if let Call::Diagnosis(call) = call {
            return crate::diagnosis::answer(call, Some(self));
        }
        crate::diagnosis::watched(call, |call| self.answered(call))
    }

    /// The work of [`Host::call`].
    fn answered(&self, call: Call) -> Reply {
        let closing = if let Call::Close { session } = &call { Some(*session) } else { None };
        self.note_place(&call);
        let reply = match self.macro_guard(&call).or_else(|| self.chapter_guard(&call)) {
            Some(refusal) => refusal,
            None => self.dispatch(call),
        };
        // The windows that only follow a session are told that it is gone.
        if let (Some(session), Reply::Done) = (closing, &reply) {
            self.forget_talk(session);
            self.forget_library_looks(session);
            (self.pusher)(Push { session, event: Event::Closed });
        }
        reply
    }

    /// Answers a call, whoever makes it: the window's calls come through [`Host::call`], which
    /// refuses some during a macro; the macro's own come here.
    pub(crate) fn dispatch(&self, call: Call) -> Reply {
        let call = match self.reuse_call(call) {
            Ok(reply) => return reply,
            Err(call) => call,
        };
        let call = match self.extensions_call(call) {
            Ok(reply) => return reply,
            Err(call) => call,
        };
        let call = match self.bank_call(call) {
            Ok(reply) => return reply,
            Err(call) => call,
        };
        let call = match self.file_call(call) {
            Ok(reply) => return reply,
            Err(call) => call,
        };
        // A call that changes what the document keeps on the disk also packs the file.
        let saves = repacked_by(&call);
        let whole = matches!(call, Call::Save { .. });
        let reply = self.dispatch_in_folder(call);
        match saves {
            Some(session) if !matches!(reply, Reply::Failed(_)) => self.repack(session, reply, whole),
            _ => reply,
        }
    }

    /// Answers a call as if every document were a folder: what the session does, whatever
    /// the file or folder it came from (see `files.rs`).
    pub(crate) fn dispatch_in_folder(&self, call: Call) -> Reply {
        match self.call_elsewhere(call) {
            Ok(reply) => reply,
            Err(call) => self.call_here(call),
        }
    }

    /// Offers a call to each part of the host that answers its own family of calls
    /// (macros, scripts, libraries, presentations, Typst projects, the bibliography, the library
    /// files, notations, spelling, the clipboard, drawings), in turn. `Ok` is the answer of the
    /// part that took it; `Err` gives the call back when none did, for [`Host::call_here`].
    fn call_elsewhere(&self, call: Call) -> Result<Reply, Call> {
        // The order counts only where two of them take the same call: the first answers.
        let areas: [Answerer; 14] = [
            Host::macros_call,
            Host::scripting_call,
            Host::follow_call,
            Host::manager_call,
            Host::assistants_call,
            Host::talk_call,
            Host::slides_call,
            Host::project_call,
            Host::bibliography_call,
            Host::library_call,
            Host::notations_call,
            Host::spelling_call,
            Host::clipboard_call,
            Host::drawing_call,
        ];
        let mut call = call;
        for answer in areas {
            match answer(self, call) {
                Ok(reply) => return Ok(reply),
                Err(given_back) => call = given_back,
            }
        }
        Err(call)
    }

    /// Answers the calls that no other part took: opening, closing, typing, saving and
    /// the questions about a document.
    fn call_here(&self, call: Call) -> Reply {
        match call {
            Call::Open { path, .. } if crate::project::is_project(&path) => self.open_project(&path),
            Call::Open { path, author } => self.open_document(&path, &author),
            Call::Close { session } => self.close(session),
            Call::Input { session, input } => self.send(session, Request::Input(input)),
            Call::Run { session, command, before } => self.send(session, Request::Run { command: *command, before }),
            Call::Create { path, title, locale, exam, .. } => {
                let create = if exam { create_exam } else { Folder::create_with };
                match create(Path::new(&path), &title, &decker_layout::starting_for(&locale)) {
                    Ok(_) => Reply::Done,
                    Err(error) => Reply::Failed(error.to_string()),
                }
            }
            Call::Bases => Reply::Bases(decker_layout::offered().cloned().collect()),
            Call::Fonts { session } => self.folder_of(session).map_or_else(|no| no, |at| fonts_of(&self.engine, &at)),
            Call::ComputerFonts => Reply::ComputerFonts(
                decker_typeset::computer_math_fonts().iter().map(|font| font.family.clone()).collect(),
            ),
            Call::SetAuthor { session, author } => self.send(session, Request::SetAuthor(author)),
            Call::Speak { language } => self.speak(&language),
            Call::Save { session } => self.send(session, Request::Save),
            Call::Reload { session } => self.send(session, Request::Reload),
            Call::ReloadChapters { session } => self.send(session, Request::ReloadChapters),
            Call::ShowAll { session } => self.send(session, Request::ShowAll),
            Call::Look { session, first, last, scale } => {
                self.send(session, Request::Look { first, last, scale });
                Reply::Done
            }
            Call::SetSource { session, text } => self.send(session, Request::SetSource(text)),
            Call::Recover { session, take } => self.recover(session, take),
            Call::SaveVersion { session, note, signer } => {
                // The files must hold the document as the person sees it. The question
                // is answered after the save: a session does what it is sent in order.
                self.send(session, Request::Save);
                self.question(
                    session,
                    Box::new(move |open| versions::save(open.folder(), open.is_modified(), &note, &signer)),
                )
            }
            Call::RestoreVersion { session, version, signer } => self.restore(session, version, signer),
            Call::ShareWith { session, place } => self.share_with(session, place),
            Call::Send { session, key, signer } => self.send_versions(session, key, signer),
            Call::Receive { session, key, signer } => self.receive(session, &key, signer),
            Call::SharedName { place, key } => crate::sharing::shared_name(&place, &key),
            Call::Join { place, path, key } => self.join(&place, &path, &key),
            Call::ChapterPath { path, chapter } => {
                self.chapter_path(Path::new(&path), &chapter).map_or_else(Reply::Failed, Reply::Path)
            }
            Call::Import { source, path } => import(&source, &path),
            Call::OpenAddress { address } => {
                crate::address::open(&address).map_or_else(Reply::Failed, |()| Reply::Done)
            }
            Call::OpenExported { path, show } => crate::address::exported_call(&path, show),
            Call::FilesThere { paths } => {
                Reply::FilesThere(paths.into_iter().filter(|path| Path::new(path).exists()).collect())
            }
            Call::MergeWord { session, path, signer } => self.merge_word(session, path, signer),
            Call::Choose { session, difference, keep } => self.choose(session, difference, keep),
            Call::CompareVersion { session, version } => self.compare_version(session, &version),
            other => self.ask(other),
        }
    }

    /// Closes a session and stops its thread.
    fn close(&self, session: SessionId) -> Reply {
        // Taken out of the list first, so that the lock is not held while the
        // session's thread stops.
        let closed = self.sessions().remove(&session);
        self.alone.closed(session);
        // Its folder goes after the thread that reads it.
        let folder = crate::files::locked(&self.comparisons).remove(&session);
        match closed {
            Some(opened) => {
                opened.session.close();
                drop(folder);
                Reply::Done
            }
            None => unknown(session),
        }
    }

    /// Adds a session that no file stands behind.
    pub(crate) fn add(&self, id: SessionId, session: Session) {
        self.sessions().insert(id, Opened { session, recovery: None, chapter: None });
    }

    /// The list of sessions, locked for the caller. A lock left by a thread that
    /// panicked is taken all the same: the list is still good.
    fn sessions(&self) -> MutexGuard<'_, HashMap<SessionId, Opened>> {
        self.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The numbers of the open documents.
    pub(crate) fn document_ids(&self) -> Vec<SessionId> {
        self.sessions().keys().copied().collect()
    }

    /// The list of open Typst projects, locked for the caller.
    pub(crate) fn projects(&self) -> MutexGuard<'_, HashMap<SessionId, Arc<ProjectSession>>> {
        self.projects.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The number of a new session.
    pub(crate) fn next_id(&self) -> SessionId {
        SessionId(self.next.fetch_add(1, Ordering::Relaxed))
    }

    /// Opens a document.
    pub(crate) fn open_document(&self, path: &str, author: &str) -> Reply {
        let id = self.next_id();
        // The session gets its own copy of the pointer to the pusher, and adds its
        // number to what it says.
        let pusher = Arc::clone(&self.pusher);
        let chapter = ChapterAt::of(Path::new(path));
        let folder = Folder::at(chapter.as_ref().map_or(Path::new(path), |at| &at.main)).path().to_path_buf();
        let (text, named) = match &chapter {
            Some(at) => (at.path(), at.path()),
            None => (Folder::at(Path::new(path)).file().to_path_buf(), folder.clone()),
        };
        if let Err(busy) = self.hold(id, &text, &named) {
            return busy;
        }
        let (alone, of) = (Arc::clone(&self.alone), folder.clone());
        let listener = move |event| {
            let event = alone.without_ours(&of, crate::diagnosis::noted(id, event));
            pusher(Push { session: id, event });
        };
        match Session::open_keeping(Path::new(path), author, self.kept_work(), Arc::clone(&self.engine), listener) {
            Ok((session, recovery)) => {
                let found = recovery.is_some();
                let file = chapter.as_ref().map(|at| at.file.clone());
                self.sessions().insert(id, Opened { session, recovery, chapter: file });
                if let Some(at) = &chapter {
                    self.alone.opened(id, &folder, &at.file);
                }
                Reply::Opened {
                    session: id,
                    recovery: found,
                    source_only: false,
                    kind: OpenedKind::Document,
                    folder: folder.display().to_string(),
                    chapter: chapter.map(|at| Box::new(at.into())),
                }
            }
            Err(error) => {
                self.let_other_windows(id);
                Reply::Failed(error.to_string())
            }
        }
    }

    /// The file of the chapter that a session has open alone.
    pub(crate) fn chapter_of(&self, session: SessionId) -> Option<String> {
        self.sessions().get(&session)?.chapter.clone()
    }

    /// Passes a request to a session.
    pub(crate) fn send(&self, session: SessionId, request: Request) -> Reply {
        match self.sessions().get(&session) {
            Some(opened) => {
                opened.session.send(request);
                Reply::Done
            }
            None => unknown(session),
        }
    }

    /// Passes on to a document the answer about its code that takes long.
    pub(crate) fn document_answers_long(&self, session: SessionId, wait: bool) -> Reply {
        match self.sessions().get(&session) {
            Some(opened) => {
                opened.session.answer_long(wait);
                Reply::Done
            }
            None => unknown(session),
        }
    }

    /// Has the person asked about unsaved work of an earlier run that has no recovery copy: this
    /// text of the document.
    pub(crate) fn offer(&self, session: SessionId, text: String) {
        if let Some(opened) = self.sessions().get_mut(&session) {
            opened.recovery = Some(text);
        }
    }

    /// No longer asks about the work of an earlier run: the session went on with a copy.
    pub(crate) fn forget_offer(&self, session: SessionId) {
        if let Some(opened) = self.sessions().get_mut(&session) {
            opened.recovery = None;
        }
        if let Some(opened) = self.presentations().get_mut(&session) {
            opened.recovery = None;
        }
    }

    /// Takes or drops the recovery copy of a session.
    fn recover(&self, session: SessionId, take: bool) -> Reply {
        let mut sessions = self.sessions();
        let Some(opened) = sessions.get_mut(&session) else { return unknown(session) };
        // `take()` leaves `None` in the place of the text: the question is settled.
        match (opened.recovery.take(), take) {
            (Some(text), true) => opened.session.send(Request::UseRecovery(text)),
            (Some(_), false) => opened.session.send(Request::ForgetRecovery),
            (None, _) => {}
        }
        Reply::Done
    }

    /// Brings a version back as the document of a session.
    fn restore(&self, session: SessionId, version: decker_history::VersionId, signer: decker_history::Signer) -> Reply {
        // What was not saved yet is saved, so that it is in the version kept before
        // going back.
        self.send(session, Request::Save);
        let restored = move |open: &decker_session::OpenDocument| match open.chapter_alone() {
            Some(file) => crate::chapter::restore(open, file, &version, &signer),
            None => versions::restore(open.folder(), &version, &signer),
        };
        let reply = self.question(session, Box::new(restored));
        if matches!(reply, Reply::Versions(_)) {
            // The files changed under the session: it reads them again.
            self.send(session, Request::Reload);
        }
        reply
    }

    /// Asks a session a question, and waits for its answer.
    pub(crate) fn question(&self, id: SessionId, question: Question) -> Reply {
        self.ask_for(id, question).unwrap_or_else(|| unknown(id))
    }

    /// Asks a session a question whose answer is not a reply: `None` when no such
    /// session is open.
    pub(crate) fn ask_for<T: Send + 'static>(
        &self,
        id: SessionId,
        question: impl FnOnce(&decker_session::OpenDocument) -> T + Send + 'static,
    ) -> Option<T> {
        self.ask_later(id, question)?.recv().ok()
    }

    /// Asks a session a question without waiting: the answer comes in the channel. The list of
    /// the sessions is free again at once, so a session that takes long (or is stuck) keeps no
    /// call to another one waiting.
    pub(crate) fn ask_later<T: Send + 'static>(
        &self,
        id: SessionId,
        question: impl FnOnce(&decker_session::OpenDocument) -> T + Send + 'static,
    ) -> Option<Receiver<T>> {
        self.sessions().get(&id).and_then(|opened| opened.session.ask_later(question))
    }

    /// Speaks the language a window shows. The pages have messages in it, the boxes in the place of what Typst refused:
    /// what is open is typeset again.
    fn speak(&self, language: &str) -> Reply {
        if decker_words::follow(language) {
            for opened in self.sessions().values() {
                opened.session.send(Request::Refresh);
            }
            for presentation in self.presentations().values() {
                presentation.session().send(SlideRequest::Change(Box::new(|_| true)));
            }
        }
        Reply::Done
    }

    /// The numbers of everything that is open: documents, presentations, Typst projects.
    pub(crate) fn open_sessions(&self) -> Vec<SessionId> {
        let mut all: Vec<SessionId> = self.sessions().keys().copied().collect();
        all.extend(self.presentations().keys().copied());
        all.extend(self.projects().keys().copied());
        all.extend(self.library_ids());
        all.sort_by_key(|id| id.0);
        all
    }

    /// Closes everything that is open. Work that was not saved is kept, and offered at the next opening.
    pub fn close_everything(&self) {
        for session in self.open_sessions() {
            self.call(Call::Close { session });
        }
    }

    /// Waits until a document or a presentation is typeset once.
    pub(crate) fn wait_until_typeset(&self, id: SessionId) {
        if self.settle_for(id).is_none() {
            self.settle_slides(id);
        }
    }

    /// Waits until a document's session has typeset what it was sent: `None` when no such
    /// document is open.
    pub(crate) fn settle_for(&self, id: SessionId) -> Option<decker_session::Settled> {
        self.settle_document_later(id)?.recv().ok()
    }

    /// The same without waiting. As for a question, the list of the sessions is free again at once.
    pub(crate) fn settle_document_later(&self, id: SessionId) -> Option<Receiver<decker_session::Settled>> {
        self.sessions().get(&id).and_then(|opened| opened.session.settle_later())
    }

    /// Has the files of a document looked at now, without waiting, as [`Host::look_outside`] does.
    pub(crate) fn look_at_document_later(&self, id: SessionId) -> Option<Receiver<()>> {
        self.sessions().get(&id).and_then(|opened| opened.session.look_later())
    }

    /// Runs a function that changes the open document of a session, and waits for its
    /// answer: `None` when no such session is open.
    pub(crate) fn change_for<T: Send + 'static>(
        &self,
        id: SessionId,
        change: impl FnOnce(&mut decker_session::OpenDocument) -> (T, Option<decker_session::Done>) + Send + 'static,
    ) -> Option<T> {
        let changed = self.sessions().get(&id).and_then(|opened| opened.session.change_later(change));
        changed?.recv().ok()
    }
}

/// The answer to a call that names a session that is not open.
pub(crate) fn unknown(session: SessionId) -> Reply {
    Reply::Failed(format!("Document {} is no longer open.", session.0))
}
