//! What a program that holds the host in the same process may do beside the calls: run a
//! function on an open document or presentation.
//!
//! The calls (`messages.rs`) are made for windows and scripts, which are elsewhere and can
//! only send data. The tools for assistants (`decker-mcp`) are Rust code beside the host, and
//! what they do does not fit in one call: read a document piece by piece, work out many
//! changes and make them as one step with nothing in between. They are given the open
//! document itself, on the thread of its session.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use decker_session::{Done, OpenDocument, OpenPresentation, Settled};
use decker_typeset::Engine;

use crate::host::Host;
use crate::messages::{OpenedKind, SessionId};

/// A document or a presentation that is open, and where the person keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedPlace {
    /// The number the calls about it name it by.
    pub session: SessionId,
    /// Its `.dkw` or `.dks` file, or its folder, as a full path; for a chapter open alone, the path
    /// that opens it, `thesis/chapters/tank.md` or `thesis.dkw/chapters/tank.md`.
    pub place: PathBuf,
    /// What it is.
    pub kind: OpenedKind,
}

impl Host {
    /// The documents and presentations that are open, in the order they were opened.
    /// Drawings and Typst projects are left out: they belong to something else.
    pub fn opened_places(&self) -> Vec<OpenedPlace> {
        let documents = self.document_ids().into_iter().map(|id| (id, OpenedKind::Document));
        let presentations: Vec<SessionId> = self.presentations().keys().copied().collect();
        let mut found: Vec<OpenedPlace> = documents
            .chain(presentations.into_iter().map(|id| (id, OpenedKind::Presentation)))
            .filter(|(id, _)| !self.is_drawing(*id))
            .filter_map(|(session, kind)| Some(OpenedPlace { session, place: self.place_of(session)?, kind }))
            .collect();
        found.sort_by_key(|opened| opened.session.0);
        found
    }

    /// Where the person keeps what a session has open: the file, or the folder.
    fn place_of(&self, session: SessionId) -> Option<PathBuf> {
        let place = match self.file_of(session) {
            Some(file) => file,
            None => self
                .on_document(session, |open| (open.folder().path().to_path_buf(), None))
                .or_else(|| self.on_presentation(session, |open| (open.folder().path().to_path_buf(), false)))?,
        };
        // The full path, so that it can be compared however each was written.
        let place = decker_session::full_path(&place);
        // A chapter open alone is not the document it is of: its file, which may be in a `.dkw`.
        let chapter = self.chapter_of(session).unwrap_or_default();
        Some(chapter.split('/').filter(|name| !name.is_empty()).fold(place, |path, name| path.join(name)))
    }

    /// Runs a function on the open document of a session, and waits for its answer. It gives
    /// beside the answer what it did, when it changed something. `None` when no such document
    /// is open.
    pub fn on_document<T: Send + 'static>(
        &self,
        session: SessionId,
        work: impl FnOnce(&mut OpenDocument) -> (T, Option<Done>) + Send + 'static,
    ) -> Option<T> {
        self.change_for(session, work)
    }

    /// Runs a function on the open presentation of a session, and waits for its answer. It
    /// says beside the answer whether it changed something. `None` when no such presentation
    /// is open.
    pub fn on_presentation<T: Send + 'static>(
        &self,
        session: SessionId,
        work: impl FnOnce(&mut OpenPresentation) -> (T, bool) + Send + 'static,
    ) -> Option<T> {
        // The list of the presentations is free again before the wait.
        let changed = self.presentations().get(&session).and_then(|opened| opened.session().change_later(work));
        changed?.recv().ok()
    }

    /// Waits until a document or a presentation is typeset as it is now, and says how it came
    /// out. `None` when no such session is open.
    pub fn typeset_now(&self, session: SessionId) -> Option<Settled> {
        self.typeset_later(session)?.recv().ok()
    }

    /// Has a document or a presentation typeset as [`Host::typeset_now`] does, without waiting: how
    /// it came out is said in the channel, for a caller that may lose interest meanwhile. `None`
    /// when no such session is open.
    pub fn typeset_later(&self, session: SessionId) -> Option<Receiver<Settled>> {
        self.settle_document_later(session)
            .or_else(|| self.presentations().get(&session).and_then(|opened| opened.session().settle_later()))
    }

    /// The typesetter the sessions share.
    pub fn typesetter(&self) -> Arc<Engine> {
        Arc::clone(&self.engine)
    }
}
