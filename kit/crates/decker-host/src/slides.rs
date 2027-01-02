//! Presentations among the open sessions.
//!
//! A path that names a presentation (a folder with a `presentation.toml`, or that
//! file) opens a presentation's session (`decker_session::SlideSession`) instead of a
//! document's. The host keeps presentations beside documents and projects, as
//! `project.rs` does projects; the three kinds share the numbers of the sessions.
//!
//! The calls that start with `Slides` are a presentation's own. Of the calls of
//! documents, those that mean the same for a presentation are answered here when they
//! name one: closing, saving, reading again, the recovery copy, every page again, the
//! source, adding a picture, the name that signs, the versions, writing it in another format
//! (PowerPoint). The others are answered as for a document, which says that no document is
//! open under that number.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

use decker_doc::edit::Query;
use decker_doc::{Audience, Diagnostic, Printed, EVERYTHING};
use decker_history::{Signer, VersionId};
use decker_session::{check_slides_pdf, CopyOf, PdfChoices, PictureFormat, SlidesPages};
use decker_session::{create_presentation_with, is_presentation, OpenPresentation, SlideRequest, SlideSession};
use decker_slides::Presentation;
use decker_typeset::Engine;

use crate::exchange;
use crate::host::Host;
use crate::messages::{Call, ExportFormat, Now, OpenedKind, Push, Reply, SessionId, SlidesModel};

/// A presentation's session and what is kept beside it.
pub(crate) struct OpenedSlides {
    /// The thread that holds the presentation and answers about it.
    session: SlideSession,
    /// The text of the recovery copy found when it was opened, until the person has
    /// said what to do with it.
    pub(crate) recovery: Option<String>,
}

/// A question about an open presentation: a function that reads it and gives the reply.
pub(crate) type Question = Box<dyn FnOnce(&mut OpenPresentation) -> Reply + Send>;

impl OpenedSlides {
    /// The session, for the calls of scripts (see `scripting.rs`).
    pub(crate) fn session(&self) -> &SlideSession {
        &self.session
    }
}

impl Host {
    /// The list of open presentations, locked for the caller.
    pub(crate) fn presentations(&self) -> MutexGuard<'_, HashMap<SessionId, OpenedSlides>> {
        self.presentations.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Answers a call about a presentation. A call about something else is given back
    /// (`Err`), for the rest of the host to answer.
    pub(crate) fn slides_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Open { path, author } if is_presentation(Path::new(&path)) => self.open_presentation(&path, &author),
            Call::CreatePresentation { path, title, theme, locale } => {
                let starting = decker_layout::starting_for(&locale);
                match create_presentation_with(Path::new(&path), &title, &theme, &starting) {
                    Ok(_) => Reply::Done,
                    Err(error) => Reply::Failed(error.to_string()),
                }
            }
            Call::SlidesRun { session, command } => self.send_slides(session, SlideRequest::Run(*command)),
            Call::SlidesSelect { session, selection } => self.send_slides(session, SlideRequest::Select(selection)),
            Call::SlidesInput { session, input } => self.send_slides(session, SlideRequest::Input(input)),
            Call::SlidesUndo { session } => self.send_slides(session, SlideRequest::Undo),
            Call::SlidesRedo { session } => self.send_slides(session, SlideRequest::Redo),
            other => return self.slides_question(other),
        };
        Ok(reply)
    }

    /// Answers the calls that are questions about a presentation, the second part of
    /// [`Host::slides_call`].
    fn slides_question(&self, call: Call) -> Result<Reply, Call> {
        let engine = Arc::clone(&self.engine);
        let (session, question): (SessionId, Question) = match call {
            Call::SlidesModel { session } => {
                (session, Box::new(|open| Reply::SlidesModel(Box::new(SlidesModel::of(open.presentation())))))
            }
            Call::SlidesCopy { session, edition } => (
                session,
                Box::new(move |open| match open.copy(edition.as_deref()) {
                    Ok((clipboard, left)) => Reply::SlidesCopied { plain: clipboard.to_plain(), clipboard, left },
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::SlidesPresent { session, slide, click, width } => {
                let question =
                    Box::new(move |open: &mut OpenPresentation| match open.presented(&engine, slide, click) {
                        Ok(page) => Reply::SlidesPage(page.map(Box::new)),
                        Err(why) => Reply::Failed(why),
                    });
                return Ok(self.for_width(self.ask_slides(session, question), width));
            }
            Call::SlidesFitted { session, slide, width } => return Ok(self.slides_fitted(session, slide, width)),
            Call::SlidesProposed { session, slide, width } => {
                let question = Box::new(move |open: &mut OpenPresentation| match open.proposed_page(&engine, slide) {
                    Ok(page) => Reply::SlidesPage(Some(Box::new(page))),
                    Err(why) => Reply::Failed(why),
                });
                return Ok(self.for_width(self.ask_slides(session, question), width));
            }
            Call::SlidesLayers { session, slide, width } => return Ok(self.slides_layers(session, slide, width)),
            Call::SlidesExportPdf { session, path, pages, choices } => {
                (session, Box::new(move |open| export_pdf(open, &engine, pages, &choices, &path)))
            }
            Call::SlidesPresentEdition { session, edition } => return Ok(self.present_edition(session, edition)),
            other => return self.shared_call(other),
        };
        Ok(self.ask_slides(session, question))
    }

    /// Brings a version of a presentation back.
    fn restore_slides(&self, session: SessionId, version: VersionId, signer: Signer) -> Reply {
        // As for a document: what is not saved yet goes into the version kept before.
        self.send_slides(session, SlideRequest::Save);
        let restore = move |open: &mut OpenPresentation| crate::versions::restore(open.folder(), &version, &signer);
        let reply = self.ask_slides(session, Box::new(restore));
        if matches!(reply, Reply::Versions(_)) {
            self.send_slides(session, SlideRequest::Reload);
        }
        reply
    }

    /// Answers a call of documents that names a presentation and means the same for
    /// it. Any other is given back.
    fn shared_call(&self, call: Call) -> Result<Reply, Call> {
        if !shared_session(&call).is_some_and(|session| self.presentations().contains_key(&session)) {
            return Err(call);
        }
        let reply = match call {
            Call::Close { session } => {
                // Taken out of the list first, so that the lock is not held while the
                // thread stops (dropping the session stops it).
                let closed = self.presentations().remove(&session);
                drop(closed);
                Reply::Done
            }
            Call::Save { session } => self.send_slides(session, SlideRequest::Save),
            Call::Reload { session } => self.send_slides(session, SlideRequest::Reload),
            Call::ShowAll { session } => self.send_slides(session, SlideRequest::ShowAll),
            Call::SetSource { session, text } => self.send_slides(session, SlideRequest::SetSource(text)),
            Call::SetAuthor { session, author } => self.send_slides(session, SlideRequest::SetAuthor(author)),
            Call::Recover { session, take } => self.recover_slides(session, take),
            Call::Source { session } => {
                let text = |open: &mut OpenPresentation| open.source().map_err(|error| error.to_string());
                self.ask_slides(session, Box::new(move |open| text(open).map_or_else(Reply::Failed, Reply::Source)))
            }
            Call::SourceView { session, form, edition } => self.slides_source(session, form, edition),
            Call::Now { session } => self.ask_slides(session, Box::new(now)),
            // Any file: a video comes in by this call too.
            Call::AddPicture { session, path } => self
                .ask_slides(session, Box::new(move |open| exchange::taken_in(open.folder().take_in(Path::new(&path))))),
            about @ (Call::AddPictureData { session, .. } | Call::PictureSays { session, .. }) => {
                self.ask_slides(session, Box::new(move |open| exchange::about_picture(open.folder(), &about)))
            }
            Call::Export { session, format, path, edition, .. } => {
                let engine = Arc::clone(&self.engine);
                let to = move |open: &mut OpenPresentation| exported(open, &engine, format, &path, edition.as_deref());
                self.ask_slides(session, Box::new(to))
            }
            Call::SayFormula { session, formula } => self.say_formula(session, formula),
            Call::PdfCheck { session, choices } => {
                self.ask_slides(session, Box::new(move |open| pdf_check(open, &choices)))
            }
            Call::Editions { session } => {
                let editions = |open: &mut OpenPresentation| open.presentation().editions();
                let reply = move |open: &mut _| Reply::Editions { editions: editions(open), points: BTreeMap::new() };
                self.ask_slides(session, Box::new(reply))
            }
            Call::Find { session, query } => self.find_in_slides(session, query),
            Call::FoundBoxes { session, query, first, last } => self.found_on_slides(session, query, first, last),
            // The versions of a folder are the same whatever the folder holds.
            Call::Versions { session } => {
                self.ask_slides(session, Box::new(|open| crate::versions::listed(open.folder())))
            }
            Call::SaveVersion { session, note, signer } => {
                self.send_slides(session, SlideRequest::Save);
                let save = move |open: &mut OpenPresentation| {
                    crate::versions::save(open.folder(), open.is_modified(), &note, &signer)
                };
                self.ask_slides(session, Box::new(save))
            }
            Call::RestoreVersion { session, version, signer } => self.restore_slides(session, version, signer),
            // `shared_session` names only the calls above.
            other => return Err(other),
        };
        Ok(reply)
    }

    /// The words a PDF would give to a formula of a presentation.
    fn say_formula(&self, session: SessionId, formula: String) -> Reply {
        let engine = Arc::clone(&self.engine);
        self.ask_slides(session, Box::new(move |open| Reply::FormulaSaid(open.say_formula(&engine, &formula))))
    }

    /// Opens a presentation.
    pub(crate) fn open_presentation(&self, path: &str, author: &str) -> Reply {
        let id = self.next_id();
        let own = decker_session::Folder::of_presentation(Path::new(path));
        if let Err(busy) = self.hold(id, own.file(), own.path()) {
            return busy;
        }
        let pusher = Arc::clone(&self.pusher);
        let listener = move |event| pusher(Push { session: id, event: crate::diagnosis::noted(id, event) });
        match SlideSession::open_keeping(Path::new(path), author, self.kept_work(), Arc::clone(&self.engine), listener)
        {
            Ok((session, recovery)) => {
                let found = recovery.is_some();
                self.presentations().insert(id, OpenedSlides { session, recovery });
                let folder = own.path().display().to_string();
                Reply::Opened {
                    session: id,
                    recovery: found,
                    source_only: false,
                    kind: OpenedKind::Presentation,
                    folder,
                    chapter: None,
                }
            }
            Err(error) => {
                self.let_other_windows(id);
                Reply::Failed(error.to_string())
            }
        }
    }

    /// Passes a request to a presentation's session.
    pub(crate) fn send_slides(&self, session: SessionId, request: SlideRequest) -> Reply {
        match self.presentations().get(&session) {
            Some(opened) => {
                opened.session.send(request);
                Reply::Done
            }
            None => unknown(session),
        }
    }

    /// Asks a presentation's session a question, and waits for its answer.
    pub(crate) fn ask_slides(&self, session: SessionId, question: Question) -> Reply {
        // Not under the lock of the list: a call to another presentation, or a key sent to this
        // one, does not wait for the answer.
        let asked = self.ask_slides_later(session, question);
        asked.and_then(|answered| answered.recv().ok()).unwrap_or_else(|| unknown(session))
    }

    /// Asks a presentation's session a question without waiting: the answer comes in the
    /// channel. `None` when no such presentation is open.
    pub(crate) fn ask_slides_later<T: Send + 'static>(
        &self,
        session: SessionId,
        question: impl FnOnce(&mut OpenPresentation) -> T + Send + 'static,
    ) -> Option<std::sync::mpsc::Receiver<T>> {
        self.presentations().get(&session).and_then(|opened| opened.session.ask_later(question))
    }

    /// Waits until a presentation is typeset as it is now.
    pub(crate) fn settle_slides(&self, session: SessionId) {
        // The list of the presentations is free again before the wait.
        let settled = self.presentations().get(&session).and_then(|opened| opened.session.settle_later());
        let _ = settled.map(|settled| settled.recv());
    }

    /// A file of an open presentation's folder, named by its path inside the folder as
    /// the presentation writes it (`clips/tide.mp4`): what a page shows as a video. `None`
    /// when no presentation is open under that number, when there is no such file, or
    /// when the path leads out of the folder (`../`, an absolute path, a link that points
    /// elsewhere): only the files of the folder are given.
    pub fn presentation_file(&self, session: SessionId, inside: &str) -> Option<PathBuf> {
        let folder = |open: &mut OpenPresentation| Reply::Path(open.folder().path().display().to_string());
        let Reply::Path(folder) = self.ask_slides(session, Box::new(folder)) else { return None };
        // `canonicalize` follows every link and `..`: what is left is where the file
        // really is, which must still be inside the folder, itself followed the same way.
        let folder = Path::new(&folder).canonicalize().ok()?;
        let file = folder.join(inside).canonicalize().ok()?;
        (file.starts_with(&folder) && file.is_file()).then_some(file)
    }

    /// Has the person asked about unsaved work of an earlier run that has no recovery copy: this
    /// text of the presentation.
    pub(crate) fn offer_slides(&self, session: SessionId, text: String) {
        if let Some(opened) = self.presentations().get_mut(&session) {
            opened.recovery = Some(text);
        }
    }

    /// Takes or drops the recovery copy of a presentation.
    fn recover_slides(&self, session: SessionId, take: bool) -> Reply {
        let mut presentations = self.presentations();
        let Some(opened) = presentations.get_mut(&session) else { return unknown(session) };
        // `take()` leaves `None` in the place of the text: the question is settled.
        match (opened.recovery.take(), take) {
            (Some(text), true) => opened.session.send(SlideRequest::UseRecovery(text)),
            (Some(_), false) => opened.session.send(SlideRequest::ForgetRecovery),
            (None, _) => {}
        }
        Reply::Done
    }
}

/// What is selected in a presentation now, and what can be undone.
fn now(open: &mut OpenPresentation) -> Reply {
    Reply::Now(Box::new(Now {
        shown: None,
        slides: Some(open.shown()),
        modified: open.is_modified(),
        undo: open.undo_name().map(str::to_string),
        redo: open.redo_name().map(str::to_string),
    }))
}

/// The session a call of documents names, for the calls that mean the same for a
/// presentation; `None` for the others.
fn shared_session(call: &Call) -> Option<SessionId> {
    match call {
        Call::Close { session }
        | Call::Save { session }
        | Call::Reload { session }
        | Call::ShowAll { session }
        | Call::SetSource { session, .. }
        | Call::SetAuthor { session, .. }
        | Call::Recover { session, .. }
        | Call::Source { session }
        | Call::SourceView { session, .. }
        | Call::Now { session }
        | Call::Find { session, .. }
        | Call::FoundBoxes { session, .. }
        | Call::SayFormula { session, .. }
        | Call::PdfCheck { session, .. }
        | Call::Editions { session }
        | Call::AddPicture { session, .. }
        | Call::AddPictureData { session, .. }
        | Call::PictureSays { session, .. }
        | Call::Versions { session }
        | Call::SaveVersion { session, .. }
        | Call::RestoreVersion { session, .. }
        | Call::Export { session, .. } => Some(*session),
        _ => None,
    }
}

/// The answer to a call that names a presentation that is not open.
pub(crate) fn unknown(session: SessionId) -> Reply {
    Reply::Failed(format!("Presentation {} is no longer open.", session.0))
}

/// Writes a presentation in another format. Gives what could not be written as the
/// presentation has it. The pictures and the Typst project are those of the handout: a page a
/// slide, unless an edition is asked for.
fn exported(
    open: &mut OpenPresentation,
    engine: &Engine,
    format: ExportFormat,
    path: &str,
    edition: Option<&str>,
) -> Reply {
    let to = Path::new(path);
    let done = match format {
        ExportFormat::PowerPoint => {
            let folder = open.folder().path();
            open.for_powerpoint(edition.into()).and_then(|printed| {
                let problems = decker_convert::pptx::export(&printed, folder, to);
                problems.map(|problems| with_left_out(problems, &printed)).map_err(|error| error.to_string())
            })
        }
        ExportFormat::Svg => pictures(open, engine, edition, (PictureFormat::Svg, to)),
        ExportFormat::Png => pictures(open, engine, edition, (PictureFormat::Png, to)),
        ExportFormat::TypstProject => open.for_file(Audience::Reads, edition.into()).and_then(|printed| {
            let (files, options) = open.export_options(&printed, SlidesPages::Slides);
            decker_convert::typst_project::export_presentation(engine, &printed, &files, &options, to)
                .map(|(_, problems)| with_left_out(problems, &printed))
                .map_err(|error| error.to_string())
        }),
        ExportFormat::Latex | ExportFormat::Pandoc | ExportFormat::Word => {
            Err("This format is only for documents.".to_string())
        }
    };
    match done {
        Ok(problems) => Reply::Exported(problems),
        Err(why) => Reply::Failed(why),
    }
}

/// The problems of an export, with what its edition leaves out.
fn with_left_out(mut problems: Vec<Diagnostic>, printed: &Printed<'_, Presentation>) -> Vec<Diagnostic> {
    problems.extend_from_slice(printed.left_out());
    problems
}

/// Writes a picture of each slide in a folder, cleaned when the presentation is to name nobody.
fn pictures(
    open: &mut OpenPresentation,
    engine: &Engine,
    edition: Option<&str>,
    (format, to): (PictureFormat, &Path),
) -> Result<Vec<Diagnostic>, String> {
    let printed = open.for_file(Audience::Reads, edition.into())?;
    let mut cleaner = decker_convert::Cleaner::of(&printed);
    let left_out = printed.left_out().to_vec();
    open.pictures(engine, (SlidesPages::Slides, edition.into()), format, to, &mut |name, content| {
        cleaner.file(name, content)
    })?;
    Ok(cleaner.finish().into_iter().chain(left_out).collect())
}

/// What keeps a presentation from being the PDF chosen, and the metadata it would have.
fn pdf_check(open: &OpenPresentation, choices: &PdfChoices) -> Reply {
    let presentation = open.presentation();
    // One that is not there, or has no slide, is said by the export itself.
    let all = CopyOf { edition: Some(EVERYTHING), values: None };
    let printed = open.for_file(Audience::Reads, choices.copied()).or_else(|_| open.for_file(Audience::Reads, all));
    let mut edition_names = decker_layout::words(&presentation.meta.language).editions.clone();
    if let Some(every_slide) = edition_names.remove("slides") {
        edition_names.insert(EVERYTHING.to_string(), every_slide);
    }
    Reply::PdfCheck {
        problems: printed.map(|printed| check_slides_pdf(&printed, choices)).unwrap_or_default(),
        written: Box::new(choices.written(&presentation.meta)),
        editions: presentation.editions(),
        value_files: open.folder().value_files(),
        edition_names,
    }
}

/// Writes a PDF at a path, and says which slides its edition leaves out.
fn export_pdf(
    open: &mut OpenPresentation,
    engine: &Engine,
    pages: SlidesPages,
    choices: &PdfChoices,
    path: &str,
) -> Reply {
    let made = match open.pdf(engine, pages, choices) {
        Ok(made) => made,
        Err(why) => return Reply::Failed(why),
    };
    match std::fs::write(path, made.pdf) {
        Ok(()) => {
            let printed = open.for_file(pages.audience(), choices.copied());
            Reply::Exported(printed.map(|printed| printed.left_out().to_vec()).unwrap_or_default())
        }
        Err(error) => Reply::Failed(decker_disk::not_saved(path, &error)),
    }
}

impl Host {
    /// The places of the words looked for in a presentation.
    fn find_in_slides(&self, session: SessionId, query: Query) -> Reply {
        self.ask_slides(session, Box::new(move |open| Reply::FoundInSlides(open.presentation().find(&query))))
    }

    /// Those on the slides of rank `first` to `last`, with where they are drawn.
    fn found_on_slides(&self, session: SessionId, query: Query, first: usize, last: usize) -> Reply {
        self.ask_slides(session, Box::new(move |open| Reply::FoundOnSlides(open.found_on_slides(&query, first, last))))
    }

    /// A source of a presentation, with where everything is in it.
    fn slides_source(&self, session: SessionId, form: decker_session::SourceForm, viewed: Option<String>) -> Reply {
        let engine = Arc::clone(&self.engine);
        let view = move |open: &mut OpenPresentation| open.source_view(&engine, form, viewed.as_deref());
        self.ask_slides(session, Box::new(move |open| view(open).map_or_else(Reply::Failed, Reply::SourceView)))
    }

    /// Runs a function that may change the open presentation of a session, and waits for its
    /// answer; the function says whether it changed something, which sends the pages again.
    pub(crate) fn change_slides(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut OpenPresentation) -> (Reply, bool) + Send + 'static,
    ) -> Reply {
        self.on_presentation(session, change).unwrap_or_else(|| unknown(session))
    }
}
