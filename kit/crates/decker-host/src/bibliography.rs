//! The bibliography manager's calls: the list of entries and changes to them. The
//! library has its own file (`library.rs`). Also what completes a name being typed.
//!
//! What they do is in `decker-session` (`bib_entries.rs`, `open/bibliography.rs`); this file
//! only carries the calls to a session and its answers back.

use decker_session::bib_entries_with;

use crate::host::Host;
use crate::messages::{Call, Reply};

/// How many candidates of each kind a completion offers.
const OFFERS: usize = 12;

impl Host {
    /// Answers a call about the bibliography. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn bibliography_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::BibEntries { session } => self.question(
                session,
                Box::new(|open| {
                    Reply::BibEntries(Box::new(bib_entries_with(
                        open.document(),
                        open.companions(),
                        Some(open.library()),
                    )))
                }),
            ),
            Call::Complete { session, typed, formula } => self.with_names(session, move |names| {
                let offers = if formula { names.in_formula(&typed, OFFERS) } else { names.after_at(&typed, OFFERS) };
                Reply::Offers { offers, citable: names.citable() }
            }),
            Call::Summaries { session, keys } => {
                self.with_names(session, move |names| Reply::Summaries(names.summaries(&keys)))
            }
            Call::MakeKey { session, entry, old } => {
                self.question(session, Box::new(move |open| Reply::KeyMade(open.key_for(&entry, old.as_deref()))))
            }
            Call::ChangeBibEntries { session, file, change } => self.change_bib_entries(session, file, *change),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Answers from the names a document or a presentation knows: its figures, its entries,
    /// those of the person's library. Both have the same.
    fn with_names(
        &self,
        session: crate::SessionId,
        answer: impl FnOnce(&decker_session::Names) -> Reply + Send + 'static,
    ) -> Reply {
        if self.is_presentation_session(session) {
            return self.ask_slides(session, Box::new(move |open| answer(&open.names())));
        }
        self.in_library(session, move |open| answer(&open.names()))
    }

    /// Changes the entries in the session, which sends its pages again if the document
    /// changed.
    fn change_bib_entries(
        &self,
        session: crate::SessionId,
        file: Option<String>,
        change: decker_session::BibChange,
    ) -> Reply {
        if self.is_presentation_session(session) {
            return self.change_bib_entries_of_slides(session, change);
        }
        let answered = self.change_for(session, move |open| match open.change_bibliography(file.as_deref(), change) {
            Ok(changed) => {
                let done = changed.done.clone();
                (Reply::BibEntriesChanged(Box::new(changed)), Some(done))
            }
            Err(error) => (Reply::Failed(error.to_string()), None),
        });
        answered.unwrap_or_else(|| crate::host::unknown(session))
    }

    /// Adds entries to a presentation. Its entries are otherwise edited in the document or the
    /// library they come from: Stage has no manager of its own.
    fn change_bib_entries_of_slides(&self, session: crate::SessionId, change: decker_session::BibChange) -> Reply {
        let decker_session::BibChange::Import { text } = change else {
            return Reply::Failed("In a presentation, bibliography entries can only be added.".to_string());
        };
        self.change_slides(session, move |open| match open.import_bib_entries(&text) {
            Ok(changed) => (Reply::BibEntriesChanged(Box::new(changed)), true),
            Err(why) => (Reply::Failed(why), false),
        })
    }

    /// Whether a session is that of a presentation, and not of a document.
    pub(crate) fn is_presentation_session(&self, session: crate::SessionId) -> bool {
        self.presentations().contains_key(&session)
    }
}
