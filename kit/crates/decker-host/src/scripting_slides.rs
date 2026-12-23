//! The calls of scripts for presentations: steps of undo, commands that are checked, the
//! selection, pictures that are written again.
//!
//! `scripting.rs` answers the calls of scripts for documents (the Python package, macros). A
//! presentation has the same needs, with its own session: a step groups what a script does
//! into one "Undo", a command inside a batch is made on the spot so that a script hears when
//! it does not apply, and a picture a script draws again replaces the file of its name.
//! They are here so that each file is read in one go.

use std::sync::Arc;

use decker_slides::edit::Command as SlideCommand;

use crate::host::{unknown, Host};
use crate::messages::{Call, Reply, SessionId};

impl Host {
    /// Whether a session is a presentation.
    pub(crate) fn is_presentation(&self, session: SessionId) -> bool {
        self.presentations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&session)
    }

    /// Answers the calls of a script that name a presentation. Any other call is given back
    /// (`Err`), for the answer of documents.
    pub(crate) fn slides_script_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::BeginStep { session, name } if self.is_presentation(session) => {
                self.slides_change(session, move |open| match open.begin_step(&name) {
                    Ok(()) => (Reply::Done, false),
                    Err(why) => (Reply::Failed(why), false),
                })
            }
            Call::EndStep { session, keep } if self.is_presentation(session) => {
                self.slides_change(session, move |open| match open.end_step(keep) {
                    Ok(changed) => (Reply::Done, changed),
                    Err(why) => (Reply::Failed(why), false),
                })
            }
            Call::SlidesSelection { session } => {
                self.ask_slides(session, Box::new(|open| Reply::SlidesSelection(open.selection().clone())))
            }
            Call::PutPicture { session, name, data } if self.is_presentation(session) => {
                self.put_slides_picture(session, name, &data)
            }
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Runs a function that may change a presentation, on its thread, and gives its reply.
    pub(crate) fn slides_change(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut decker_session::OpenPresentation) -> (Reply, bool) + Send + 'static,
    ) -> Reply {
        let opened = self.presentations.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match opened.get(&session) {
            Some(opened) => opened.session().change(change).unwrap_or_else(|| unknown(session)),
            None => unknown(session),
        }
    }

    /// Runs a command on a presentation on the spot, so that a command that does not apply is
    /// a failure of the call (a window hears of it by a push, as it does not wait).
    pub(crate) fn slides_run_checked(&self, session: SessionId, command: SlideCommand) -> Reply {
        let engine = Arc::clone(&self.engine);
        self.slides_change(session, move |open| {
            let command = open.measured(&engine, command);
            match open.run(command) {
                Ok(()) => (Reply::Done, true),
                Err(error) => (Reply::Failed(error.to_string()), false),
            }
        })
    }

    /// Writes a picture over the one of its name in a presentation's `figures/`, and draws
    /// the slides again.
    fn put_slides_picture(&self, session: SessionId, name: String, data: &str) -> Reply {
        use base64::Engine as _;
        let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) => bytes,
            Err(error) => return Reply::Failed(format!("The picture did not arrive whole: {error}")),
        };
        self.slides_change(session, move |open| match open.folder().put_in_bytes(&name, &bytes) {
            // The slides that show a file that changed are typeset again.
            Ok(inside) => {
                open.forget_reported();
                (Reply::Path(inside), true)
            }
            Err(error) => (Reply::Failed(error.to_string()), false),
        })
    }
}
