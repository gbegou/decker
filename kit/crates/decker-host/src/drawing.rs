//! The drawings of a document: made, opened to be edited, shown again.
//!
//! A drawing is a presentation of one slide in a folder of the document
//! (`decker_session::create_drawing`). Opening one opens a presentation's session on
//! that folder, kept with the other presentations (`slides.rs`): the window edits it
//! with the calls that start with `Slides`, saves and closes it with `Save` and
//! `Close`, then sends `Refresh` so that the document's pages show it again.
//!
//! The host does not tie the two sessions together: each stays what it is, and the
//! window, which knows it opened one for the other, says when the pages are to follow.

use decker_session::{create_drawing, drawing_folder, Request};

use crate::host::Host;
use crate::messages::{Call, Reply, SessionId};

impl Host {
    /// Answers a call about the drawings of a document. Any other call is given back
    /// (`Err`), for the rest of the host to answer.
    pub(crate) fn drawing_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::AddDrawing { session } => self.question(
                session,
                Box::new(|open| match create_drawing(open.folder()) {
                    Ok(source) => Reply::Path(source),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::OpenDrawing { session, source, author } => self.open_drawing(session, &source, &author),
            Call::Refresh { session } => self.send(session, Request::Refresh),
            Call::UpdateNumbers { session } => self.send(session, Request::UpdateNumbers),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Opens a drawing of a document in a session of its own.
    fn open_drawing(&self, session: SessionId, source: &str, author: &str) -> Reply {
        let source = source.to_string();
        let found = self.question(
            session,
            Box::new(move |open| match drawing_folder(open.folder(), &source) {
                Some(path) => Reply::Path(path.display().to_string()),
                None => Reply::Failed(format!("{source} is not a drawing of the document.")),
            }),
        );
        match found {
            Reply::Path(path) => {
                let opened = self.open_presentation(&path, author);
                if let Reply::Opened { session: drawing, .. } = &opened {
                    // Saving the drawing saves the file of its document (see `files.rs`).
                    self.drawings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(*drawing, session);
                }
                opened
            }
            refused => refused,
        }
    }
}
