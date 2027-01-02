//! decker Talk's side of the host: what is presented, the ink drawn over it, and the PDFs
//! opened to be presented.
//!
//! A talk is given from a presentation or from a PDF made elsewhere. Either way it is a
//! session: the presenter's window opens it, the audience's window follows it (see
//! `follow.rs`), and the host keeps, beside it, what the audience is to see now
//! ([`Presenting`]) and the strokes drawn so far ([`Ink`]), so that a window that comes
//! late shows the same. Nothing of this is written to a file: it lasts as long as the
//! session.
//!
//! A PDF has no session thread: it does not change. The host reads it once
//! ([`PdfPages`]), draws a page as SVG when a window asks, and reads the speaker's notes from
//! the file beside it (`talk.notes.md` for `talk.pdf`, see `decker_session::pdf_notes`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use decker_session::{Event, Ink, InkChange, PageView, PlaceInk, Presenting};
use decker_typeset::pdf_pages::{PagePart, PdfLayout, PdfPages};
use serde::Serialize;
use ts_rs::TS;

use crate::host::Host;
use crate::messages::{Call, OpenedKind, Push, Reply, SessionId};
use decker_session::pdf_notes;

/// What the host keeps for decker Talk, for all sessions.
#[derive(Default)]
pub(crate) struct Talks {
    /// What is presented and drawn, by session: a presentation's or a PDF's.
    states: Mutex<HashMap<SessionId, TalkState>>,
    /// The PDFs opened to be presented, under numbers of the same row as the sessions.
    pdfs: Mutex<HashMap<SessionId, OpenedPdf>>,
}

/// What is presented of one session and drawn over it.
#[derive(Default)]
struct TalkState {
    /// What the presenter's window shows the audience, once it has shown something.
    presenting: Option<Presenting>,
    /// The strokes drawn over its slides or pages.
    ink: Ink,
}

/// A PDF opened to be presented.
struct OpenedPdf {
    /// Where the file is.
    path: PathBuf,
    /// Its pages, read.
    pages: PdfPages,
}

/// What a window learns of a PDF to present it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PdfTalk {
    /// The pages: their sizes and links.
    pub layout: PdfLayout,
    /// The speaker's notes of each page, in order, from the file beside the PDF; `None` for a
    /// page that has none. As long as the pages.
    pub notes: Vec<Option<String>>,
    /// The file the notes are read from and written to, whether it exists yet or not.
    pub notes_file: String,
}

/// Locks a list, whatever a thread that panicked while holding it left there: the lists here
/// stay sound between two lines.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a path names a PDF, by its extension.
pub(crate) fn is_pdf(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

impl Host {
    /// Answers the calls of decker Talk, and opening and closing a PDF. Any other call is
    /// given back (`Err`).
    pub(crate) fn talk_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Open { path, .. } if is_pdf(&path) => self.open_pdf(&path),
            Call::Close { session } if locked(&self.talks.pdfs).contains_key(&session) => {
                locked(&self.talks.pdfs).remove(&session);
                Reply::Done
            }
            Call::TalkShow { session, presenting } => self.show(session, presenting),
            Call::TalkInk { session, change } => self.ink(session, change),
            Call::PdfTalk { session } => self.pdf_talk(session),
            Call::PdfPage { session, page, part, width } => self.for_width(self.pdf_page(session, page, part), width),
            Call::PdfSetNote { session, page, text } => self.pdf_set_note(session, page, &text),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Forgets what was presented of a session: it is closed.
    pub(crate) fn forget_talk(&self, session: SessionId) {
        locked(&self.talks.states).remove(&session);
    }

    /// Whether a session is open that can be presented: a presentation or a PDF.
    pub(crate) fn presentable(&self, session: SessionId) -> bool {
        locked(&self.talks.pdfs).contains_key(&session) || self.presentations().contains_key(&session)
    }

    /// What is presented of a session and the ink drawn on it, for a window that follows it;
    /// `None` before anything was shown.
    pub(crate) fn talk_of(&self, session: SessionId) -> (Option<Presenting>, Vec<PlaceInk>) {
        locked(&self.talks.states).get(&session).map_or((None, Vec::new()), |state| (state.presenting, state.ink.all()))
    }

    /// The file of a PDF opened to be presented, if `session` is one.
    pub(crate) fn pdf_path(&self, session: SessionId) -> Option<PathBuf> {
        locked(&self.talks.pdfs).get(&session).map(|opened| opened.path.clone())
    }

    /// Opens a PDF to present it.
    fn open_pdf(&self, path: &str) -> Reply {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return Reply::Failed(decker_disk::refused(path, &error)),
        };
        let pages = match PdfPages::read(bytes) {
            Ok(pages) => pages,
            Err(error) => return Reply::Failed(error.to_string()),
        };
        // The file is named as it is, wherever the window found it: a relative path would
        // mean another file once the working folder changes.
        let path = std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path));
        let folder = path.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
        let session = self.next_id();
        locked(&self.talks.pdfs).insert(session, OpenedPdf { path, pages });
        Reply::Opened { session, recovery: false, source_only: false, kind: OpenedKind::Pdf, folder, chapter: None }
    }

    /// Keeps what the presenter shows and tells every window of it.
    fn show(&self, session: SessionId, presenting: Presenting) -> Reply {
        if !self.presentable(session) {
            return unknown(session);
        }
        locked(&self.talks.states).entry(session).or_default().presenting = Some(presenting);
        // Pushed once the list is no longer locked: the pusher may take its time.
        (self.pusher)(Push { session, event: Event::Presenting(presenting) });
        Reply::Done
    }

    /// Keeps a change of the ink and tells every window of it.
    fn ink(&self, session: SessionId, change: InkChange) -> Reply {
        if !self.presentable(session) {
            return unknown(session);
        }
        locked(&self.talks.states).entry(session).or_default().ink.apply(change.clone());
        (self.pusher)(Push { session, event: Event::Ink(change) });
        Reply::Done
    }

    /// The pages and notes of a PDF.
    fn pdf_talk(&self, session: SessionId) -> Reply {
        let Some((path, pages)) = self.pdf(session) else { return unknown(session) };
        let layout = pages.layout();
        let notes_file = pdf_notes::file_of(&path);
        let text = std::fs::read_to_string(&notes_file).unwrap_or_default();
        let notes = pdf_notes::read(&text, layout.pages.len());
        Reply::PdfTalk(Box::new(PdfTalk { layout, notes, notes_file: notes_file.display().to_string() }))
    }

    /// A page of a PDF, drawn.
    fn pdf_page(&self, session: SessionId, page: u32, part: PagePart) -> Reply {
        let Some((_, pages)) = self.pdf(session) else { return unknown(session) };
        let Ok(index) = usize::try_from(page) else { return Reply::PdfPage(None) };
        // Drawn outside the lock: a page can take a while, and other windows ask too.
        let Some(svg) = pages.svg(index, part) else { return Reply::PdfPage(None) };
        let Some((width, height)) = pages.size(index) else { return Reply::PdfPage(None) };
        let width = if part == PagePart::Whole { width } else { width / 2.0 };
        let label = Some((index + 1).to_string());
        Reply::PdfPage(Some(Box::new(PageView { index, width, height, label, svg })))
    }

    /// Writes the speaker's note of a page into the file of notes beside the PDF.
    fn pdf_set_note(&self, session: SessionId, page: u32, text: &str) -> Reply {
        let Some((path, pages)) = self.pdf(session) else { return unknown(session) };
        let file = pdf_notes::file_of(&path);
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let mut notes = pdf_notes::read(&before, pages.len());
        let Some(note) = usize::try_from(page).ok().and_then(|index| notes.get_mut(index)) else {
            return Reply::Failed(format!("The PDF has no page {}.", u64::from(page) + 1));
        };
        *note = Some(text.to_string()).filter(|text| !text.trim().is_empty());
        match std::fs::write(&file, pdf_notes::write(&notes)) {
            Ok(()) => Reply::Done,
            Err(error) => Reply::Failed(decker_disk::not_saved(&file, &error)),
        }
    }

    /// The path and pages of an open PDF, taken out of the list (cheap: the pages are shared).
    fn pdf(&self, session: SessionId) -> Option<(PathBuf, PdfPages)> {
        locked(&self.talks.pdfs).get(&session).map(|opened| (opened.path.clone(), opened.pages.clone()))
    }
}

/// The answer to a call that names nothing that can be presented.
fn unknown(session: SessionId) -> Reply {
    Reply::Failed(format!("Presentation {} is no longer open.", session.0))
}
