//! The open sessions of an app, and the answers to the calls of its windows.
//!
//! [`Host`] is what every program that shows documents holds, whatever carries its messages: a
//! desktop app, `decker serve`, the Python package, an assistant. It finds the session a
//! [`Call`] is for, hands the call on, and gives the [`Reply`]. It takes no decision about a
//! document: those are the session's.
//!
//! This file has the calls about documents and the general ones; the other subjects are in
//! files of their own (`slides.rs`, `bibliography.rs`, `macros/`…), as more `impl Host` blocks.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};

use decker_container::{Area, Working};
use decker_doc::{BlockKind, Part};
use decker_session::{Event, Folder, ProjectSession, Request, Session};
use decker_typeset::{families_for_text, Engine, Files};

use crate::macros::Macros;
use crate::messages::{Call, ExportFormat, Now, OpenedKind, OutlineEntry, Push, Reply, SessionId};
use crate::saving::repacked_by;
use crate::slides::OpenedSlides;
use crate::versions;

/// A session and what is kept beside it.
struct Opened {
    /// The session.
    session: Session,
    /// The text of the recovery copy found when the document was opened, until the
    /// person has said what to do with it.
    recovery: Option<String>,
}

/// Where pushes go: a function the app gives. `Arc<dyn Fn…>` is a function, whichever
/// it is, that several threads may hold and call (every session has its thread).
pub(crate) type Pusher = Arc<dyn Fn(Push) + Send + Sync>;

/// A question about an open document: a function that reads it and gives the reply.
type Question = Box<dyn FnOnce(&decker_session::OpenDocument) -> Reply + Send>;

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
    projects: Arc<Mutex<HashMap<SessionId, ProjectSession>>>,
    /// The open presentations (see `slides.rs`), under numbers of the same row.
    pub(crate) presentations: Arc<Mutex<HashMap<SessionId, OpenedSlides>>>,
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
    /// The drawings that are open, by session, with the session of the document they belong
    /// to: saving a drawing saves the file of its document.
    pub(crate) drawings: Arc<Mutex<HashMap<SessionId, SessionId>>>,
    /// Whether the area was swept of old working folders by this host already.
    pub(crate) swept: Arc<AtomicBool>,
    /// Whether this host only looks at files (decker Talk): it opens a private copy of a
    /// file, which can be open for work in decker Stage at the same time.
    pub(crate) viewing: bool,
    /// The assistants that work on what is open (see `assistants.rs`).
    pub(crate) assistants: Arc<crate::assistants::Assistants>,
    /// What decker Talk presents and draws, and the PDFs opened to be presented (see `talk.rs`).
    pub(crate) talks: Arc<crate::talk::Talks>,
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
            next: Arc::new(AtomicU32::new(1)),
            macros: Arc::new(Macros::new()),
            area: Area::standard(),
            files: Arc::default(),
            drawings: Arc::default(),
            swept: Arc::new(AtomicBool::new(false)),
            viewing: false,
            talks: Arc::default(),
            assistants: Arc::default(),
            libraries: Arc::default(),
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
        let reply = match self.macro_guard(&call) {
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
    /// (macros, scripts, libraries, presentations, Typst projects, the bibliography, the master files,
    /// notations, spelling, the clipboard, drawings),
    /// in turn. `Ok` is the answer of the part that took it; `Err` gives the call back
    /// when none did, for [`Host::call_here`].
    fn call_elsewhere(&self, call: Call) -> Result<Reply, Call> {
        let call = match self.macros_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.scripting_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.follow_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.manager_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.assistants_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.talk_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.slides_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.project_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.bibliography_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.library_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.notations_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.spelling_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let call = match self.clipboard_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        self.drawing_call(call)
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
            Call::Create { path, title, locale } => {
                match Folder::create_with(Path::new(&path), &title, &decker_layout::starting_for(&locale)) {
                    Ok(_) => Reply::Done,
                    Err(error) => Reply::Failed(error.to_string()),
                }
            }
            Call::Bases => Reply::Bases(decker_layout::bases().to_vec()),
            Call::Fonts { session } => match self.folder_of(session) {
                Ok(folder) => Reply::Fonts(families_for_text(&self.engine, &Files::folder(&folder))),
                Err(refused) => refused,
            },
            Call::SetAuthor { session, author } => self.send(session, Request::SetAuthor(author)),
            Call::Save { session } => self.send(session, Request::Save),
            Call::Reload { session } => self.send(session, Request::Reload),
            Call::ShowAll { session } => self.send(session, Request::ShowAll),
            Call::Look { session, first, last } => {
                self.send(session, Request::Look { first, last });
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
            Call::Join { place, path, key } => crate::sharing::join(&place, &path, &key),
            Call::Import { source, path } => import(&source, &path),
            Call::OpenAddress { address } => {
                crate::address::open(&address).map_or_else(Reply::Failed, |()| Reply::Done)
            }
            Call::MergeWord { session, path } => self.merge_word(session, path),
            Call::CompareVersion { session, version } => {
                match self.question(session, Box::new(move |open| versions::text_at(open.folder(), &version))) {
                    Reply::Source(earlier) => self.send(session, Request::ShowChangesSince(earlier)),
                    refused => refused,
                }
            }
            other => self.ask(other),
        }
    }

    /// Closes a session and stops its thread.
    fn close(&self, session: SessionId) -> Reply {
        // Taken out of the list first, so that the lock is not held while the
        // session's thread stops.
        let closed = self.sessions().remove(&session);
        match closed {
            Some(opened) => {
                opened.session.close();
                Reply::Done
            }
            None => unknown(session),
        }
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
    pub(crate) fn projects(&self) -> MutexGuard<'_, HashMap<SessionId, ProjectSession>> {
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
        let listener = move |event| pusher(Push { session: id, event: crate::diagnosis::noted(id, event) });
        match Session::open(Path::new(path), author, Arc::clone(&self.engine), listener) {
            Ok((session, recovery)) => {
                let found = recovery.is_some();
                self.sessions().insert(id, Opened { session, recovery });
                let folder = Folder::at(Path::new(path)).path().display().to_string();
                Reply::Opened { session: id, recovery: found, source_only: false, kind: OpenedKind::Document, folder }
            }
            Err(error) => Reply::Failed(error.to_string()),
        }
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

    /// Has the person asked about unsaved work of an earlier run that has no recovery copy: this
    /// text of the document.
    pub(crate) fn offer(&self, session: SessionId, text: String) {
        if let Some(opened) = self.sessions().get_mut(&session) {
            opened.recovery = Some(text);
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
        let reply = self.question(session, Box::new(move |open| versions::restore(open.folder(), &version, &signer)));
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

    /// The numbers of everything that is open: documents, presentations, Typst projects.
    pub(crate) fn open_sessions(&self) -> Vec<SessionId> {
        let mut all: Vec<SessionId> = self.sessions().keys().copied().collect();
        all.extend(self.presentations().keys().copied());
        all.extend(self.projects().keys().copied());
        all.extend(self.library_ids());
        all.sort_by_key(|id| id.0);
        all
    }

    /// Closes everything that is open.
    pub(crate) fn close_everything(&self) {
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
        self.sessions().get(&id).and_then(|opened| opened.session.settle())
    }

    /// Runs a function that changes the open document of a session, and waits for its
    /// answer: `None` when no such session is open.
    pub(crate) fn change_for<T: Send + 'static>(
        &self,
        id: SessionId,
        change: impl FnOnce(&mut decker_session::OpenDocument) -> (T, Option<decker_session::Done>) + Send + 'static,
    ) -> Option<T> {
        self.sessions().get(&id).and_then(|opened| opened.session.change(change))
    }

    /// Answers the calls that are questions about a document.
    fn ask(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::Outline { session } => (session, Box::new(outline)),
            Call::Now { session } => (
                session,
                Box::new(|open| {
                    Reply::Now(Box::new(Now {
                        shown: Some(open.shown()),
                        slides: None,
                        modified: open.is_modified(),
                        undo: open.undo_name().map(str::to_string),
                        redo: open.redo_name().map(str::to_string),
                    }))
                }),
            ),
            Call::Block { session, block } => {
                (session, Box::new(move |open| Reply::Block(open.document().block(block).cloned().map(Box::new))))
            }
            Call::Whole { session } => (
                session,
                Box::new(|open| Reply::Whole {
                    meta: Box::new(open.document().meta.clone()),
                    layout: Box::new(open.document().layout.clone()),
                }),
            ),
            Call::Source { session } => (
                session,
                Box::new(|open| match open.source() {
                    Ok(text) => Reply::Source(text),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::Find { session, query } => {
                (session, Box::new(move |open| Reply::Found(open.document().find(&query))))
            }
            Call::Copy { session } => (session, Box::new(|open| Reply::Copied(open.copied()))),
            Call::Review { session } => {
                (session, Box::new(|open| Reply::Review(Box::new(decker_doc::review(open.document())))))
            }
            Call::AddPicture { session, path } => (
                session,
                Box::new(move |open| match open.folder().take_in(Path::new(&path)) {
                    Ok(inside) => Reply::Path(inside),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::AddPictureData { session, name, data } => {
                (session, Box::new(move |open| picture_from(open.folder(), &name, &data)))
            }
            Call::ExportPdf { session, path } => {
                // The pages shown may be an echo: what is exported is typeset whole.
                self.settle_for(session);
                (session, Box::new(move |open| export_pdf(open, &path)))
            }
            Call::Versions { session } => (session, Box::new(|open| versions::listed(open.folder()))),
            Call::Export { session, format, path } => {
                let engine = Arc::clone(&self.engine);
                (session, Box::new(move |open| export(open, &engine, format, &path)))
            }
            // The other calls are answered by `call`.
            _ => return Reply::Failed("This call is not a question.".to_string()),
        };
        self.question(id, question)
    }
}

/// The answer to a call that names a session that is not open.
pub(crate) fn unknown(session: SessionId) -> Reply {
    Reply::Failed(format!("No document is open under the number {}.", session.0))
}

/// Writes a picture sent as bytes in base64 into a folder (see
/// [`Call::AddPictureData`]), and answers with its path as the folder's file names it.
pub(crate) fn picture_from(folder: &Folder, name: &str, data: &str) -> Reply {
    // `Engine` is a trait of the `base64` crate; `decode` comes from it.
    use base64::Engine as _;
    let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
        Ok(bytes) => bytes,
        Err(error) => return Reply::Failed(format!("The picture did not arrive whole: {error}")),
    };
    match folder.take_in_bytes(name, &bytes) {
        Ok(inside) => Reply::Path(inside),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// The headings of a document.
fn outline(open: &decker_session::OpenDocument) -> Reply {
    let headings = open.document().blocks().iter().filter_map(|block| match &block.kind {
        BlockKind::Heading(heading) => {
            let title = block.kind.text(&Part::Body).map(decker_text::Text::to_plain).unwrap_or_default();
            Some(OutlineEntry { block: block.id, level: heading.level, title })
        }
        _ => None,
    });
    Reply::Outline(headings.collect())
}

/// Writes a document as PDF.
fn export_pdf(open: &decker_session::OpenDocument, path: &str) -> Reply {
    let pdf = match open.pdf() {
        Some(Ok(pdf)) => pdf,
        Some(Err(error)) => return Reply::Failed(error.to_string()),
        None => return Reply::Failed("The document has no pages to export.".to_string()),
    };
    match std::fs::write(path, pdf) {
        Ok(()) => Reply::Done,
        Err(error) => Reply::Failed(format!("{path}: {error}")),
    }
}

/// Writes a document in another format.
fn export(open: &decker_session::OpenDocument, engine: &Engine, format: ExportFormat, path: &str) -> Reply {
    let (document, companions) = (open.document(), open.companions());
    let done = match format {
        ExportFormat::TypstProject => {
            let files = companions.files(open.folder());
            let options = companions.options(&document.meta.language);
            decker_convert::typst_project::export(engine, document, &files, &options, Path::new(path))
                .map(|_| Vec::new())
        }
        ExportFormat::Latex => {
            let notations = companions.notations.as_ref();
            decker_convert::latex::export(document, notations, open.folder().path(), Path::new(path))
                .map(|(written, _)| written.diagnostics)
        }
        ExportFormat::Word => {
            let notations = companions.notations.as_ref();
            decker_convert::docx::export(document, notations, open.folder().path(), Path::new(path))
        }
        ExportFormat::Pandoc => {
            let (notations, to) =
                (companions.notations.as_ref(), Path::new(path).join(decker_convert::pandoc::MAIN_FILE));
            decker_convert::pandoc::export(document, notations, open.folder().path(), &to)
                .map(|(written, _)| written.diagnostics)
        }
        ExportFormat::PowerPoint | ExportFormat::Svg | ExportFormat::Png => {
            return Reply::Failed("A document cannot be written so: this format is for presentations.".to_string())
        }
    };
    match done {
        Ok(remarks) => Reply::Exported(remarks),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// Reads a file of another format as a new document in the folder `path`; a
/// PowerPoint file as a new presentation there.
fn import(source: &str, path: &str) -> Reply {
    let format = decker_convert::SourceFormat::of(Path::new(source));
    if format.is_some_and(decker_convert::SourceFormat::is_presentation) {
        return match decker_convert::import_presentation(Path::new(source), Path::new(path)) {
            Ok((_, remarks)) => Reply::Imported(remarks),
            Err(error) => Reply::Failed(error.to_string()),
        };
    }
    match decker_convert::import(Path::new(source), Path::new(path)) {
        Ok((_, remarks)) => Reply::Imported(remarks),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
