//! The calls about the library files: the person's `.bib` library and notations file.
//!
//! They are the person's, not the document's, so none is a step of undo. Both files are
//! chosen, read and changed the same way, which is why one file carries the calls of both;
//! what each does is in `decker-session` (`library.rs`, `notation_library.rs`, `library_file.rs`).

use decker_session::{LibraryChange, LibraryChanged, LibraryKind, NotationLibraryChange};

use crate::host::Host;
use crate::messages::{Call, Reply};
use crate::SessionId;

impl Host {
    /// Answers a call about a library file. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn library_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Library { session, reload } => {
                self.in_library(session, move |open| Reply::Library(Box::new(open.library_view(reload))))
            }
            Call::NotationLibrary { session, reload } if self.is_presentation_session(session) => self.ask_slides(
                session,
                Box::new(move |open| Reply::NotationLibrary(Box::new(open.notation_library_view(reload)))),
            ),
            Call::NotationLibrary { session, reload } => self
                .in_library(session, move |open| Reply::NotationLibrary(Box::new(open.notation_library_view(reload)))),
            Call::ChooseLibrary { session, kind, path } => self.choose_library(session, kind, path),
            Call::ChangeLibrary { session, change } => self.change_library(session, *change),
            Call::ChangeNotationLibrary { session, change } => self.change_notation_library(session, *change),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Runs `ask` on the open document of a session, outside undo; the answer, or the reply
    /// that says the session is not known.
    pub(crate) fn in_library(
        &self,
        session: SessionId,
        ask: impl FnOnce(&mut decker_session::OpenDocument) -> Reply + Send + 'static,
    ) -> Reply {
        let answered = self.change_for(session, move |open| (ask(open), None));
        answered.unwrap_or_else(|| crate::host::unknown(session))
    }

    /// Chooses a library file, or clears it.
    fn choose_library(&self, session: SessionId, kind: LibraryKind, path: Option<String>) -> Reply {
        if self.is_presentation_session(session) {
            let choose = move |open: &mut decker_session::OpenPresentation| {
                changed_reply(open.choose_library(kind, path.as_deref()))
            };
            return self.ask_slides(session, Box::new(choose));
        }
        self.in_library(session, move |open| changed_reply(open.choose_library(kind, path.as_deref())))
    }

    /// Changes the library of entries (outside undo): the answer says how many entries were
    /// written.
    fn change_library(&self, session: SessionId, change: LibraryChange) -> Reply {
        self.in_library(session, move |open| changed_reply(open.change_library(change)))
    }

    /// Sends entries of the document to the notation library (outside undo): the answer
    /// says how many entries were written.
    fn change_notation_library(&self, session: SessionId, change: NotationLibraryChange) -> Reply {
        if self.is_presentation_session(session) {
            let send =
                move |open: &mut decker_session::OpenPresentation| changed_reply(open.change_notation_library(change));
            return self.ask_slides(session, Box::new(send));
        }
        self.in_library(session, move |open| changed_reply(open.change_notation_library(change)))
    }
}

/// The answer to a change of a library file.
fn changed_reply(done: Result<LibraryChanged, String>) -> Reply {
    match done {
        Ok(changed) => Reply::LibraryChanged(Box::new(changed)),
        Err(error) => Reply::Failed(error),
    }
}
