//! A second window on a session another window opened.
//!
//! An app can show one open document in several windows: the pages in the main window,
//! the notation manager in a window of its own, the audience's window of decker Talk next
//! to the presenter's. The session is opened once, by the window that has the pages, and
//! every other window *follows* it: it names the session's number (given to it in its
//! address) and from then on makes the same calls the main window makes and hears the
//! same pushes. Nothing else is shared: what one window changes, the session changes, and
//! every window is told.
//!
//! Inside an app (Tauri) every window already hears every push, so following only asks
//! what the session holds. Behind `decker serve` a page hears the pushes of the sessions
//! it opened or follows ([`crate::frame::Heard`]), so following is also how a second page
//! starts to hear.

use std::path::PathBuf;

use decker_session::{Event, PlaceInk, Presenting, Request, WindowRequest};
use serde::Serialize;
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Call, OpenedKind, Push, Reply, SessionId};

/// What a window learns when it attaches to a session.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Followed {
    /// What the session holds: the window shows the panels that suit it.
    pub kind: OpenedKind,
    /// Where it is: its folder, or the file of a PDF. Gives a second window the name of the
    /// document for its title.
    pub path: String,
    /// The moment a presentation or a PDF is presented at, `None` before the presenter has
    /// shown one and for a document (decker Talk's audience reads it).
    pub presenting: Option<Presenting>,
    /// The ink drawn over the slides or pages so far (decker Talk); empty for a document.
    pub ink: Vec<PlaceInk>,
    /// The edition a presentation is presented in, by its id; `None` for the talk, and for a document or a PDF.
    pub edition: Option<String>,
}

impl Host {
    /// Answers the calls of a window that follows a session and the requests windows make of
    /// one another. Any other call is given back (`Err`), for the rest of the host.
    pub(crate) fn follow_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Follow { session } => self.follow(session),
            Call::Tell { session, request } => self.tell(session, request),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Says what a session holds, for a window that attaches to it.
    fn follow(&self, session: SessionId) -> Reply {
        if let Some(path) = self.ask_for(session, |open| open.folder().path().display().to_string()) {
            return Reply::Followed(Followed {
                kind: OpenedKind::Document,
                path,
                presenting: None,
                ink: Vec::new(),
                edition: None,
            });
        }
        let (presenting, ink) = self.talk_of(session);
        if let Some(pdf) = self.pdf_path(session) {
            let path = pdf.display().to_string();
            return Reply::Followed(Followed { kind: OpenedKind::Pdf, path, presenting, ink, edition: None });
        }
        if !self.presentations().contains_key(&session) {
            return unknown(session);
        }
        let followed = move |open: &mut decker_session::OpenPresentation| {
            let path = open.folder().path().display().to_string();
            let edition = open.edition_presented().map(str::to_string);
            Reply::Followed(Followed { kind: OpenedKind::Presentation, path, presenting, ink, edition })
        };
        self.ask_slides(session, Box::new(followed))
    }

    /// Presents an edition of a presentation from now on, and says so to every window that shows it.
    pub(crate) fn present_edition(&self, session: SessionId, edition: Option<String>) -> Reply {
        let asked = edition.clone();
        let present = move |open: &mut decker_session::OpenPresentation| match open.present_edition(asked) {
            Ok(()) => Reply::Done,
            Err(why) => Reply::Failed(why),
        };
        let reply = self.ask_slides(session, Box::new(present));
        if reply == Reply::Done {
            (self.pusher)(Push { session, event: Event::Window(WindowRequest::PresentsEdition { edition }) });
        }
        reply
    }

    /// The folder of a document or a presentation that is open, or the answer that refuses.
    pub(crate) fn folder_of(&self, session: SessionId) -> Result<PathBuf, Reply> {
        match self.follow(session) {
            Reply::Followed(followed) => Ok(PathBuf::from(followed.path)),
            refused => Err(refused),
        }
    }

    /// Passes a request of one window to the others, as a push. A document's session says
    /// it after the edits sent before, so that "show the selection" comes after the
    /// selection moved.
    fn tell(&self, session: SessionId, request: WindowRequest) -> Reply {
        let event = Event::Window(request);
        match self.send(session, Request::Say(Box::new(event.clone()))) {
            Reply::Done => Reply::Done,
            // Not a document: a presentation has nothing to wait for.
            _ if self.presentations().contains_key(&session) => {
                (self.pusher)(Push { session, event });
                Reply::Done
            }
            other => other,
        }
    }
}
