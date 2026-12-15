//! The bibliography manager's calls: the list of works and changes to them. The master
//! library has its own file (`library.rs`).
//!
//! What they do is in `decker-session` (`works.rs`, `open/bibliography.rs`); this file
//! only carries the calls to a session and its answers back.

use decker_session::works_with;

use crate::host::Host;
use crate::messages::{Call, Reply};

impl Host {
    /// Answers a call about the bibliography. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn bibliography_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Works { session } => self.question(
                session,
                Box::new(|open| {
                    Reply::Works(Box::new(works_with(open.document(), open.companions(), Some(open.library()))))
                }),
            ),
            Call::ChangeWorks { session, file, change } => self.change_works(session, file, *change),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Changes the works in the session, which sends its pages again if the document
    /// changed.
    fn change_works(
        &self,
        session: crate::SessionId,
        file: Option<String>,
        change: decker_session::BibChange,
    ) -> Reply {
        let answered = self.change_for(session, move |open| match open.change_bibliography(file.as_deref(), change) {
            Ok(changed) => {
                let done = changed.done.clone();
                (Reply::WorksChanged(Box::new(changed)), Some(done))
            }
            Err(error) => (Reply::Failed(error.to_string()), None),
        });
        answered.unwrap_or_else(|| crate::host::unknown(session))
    }
}
