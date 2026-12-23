//! Working with others on an open document: what "Share", "Send" and "Receive changes"
//! do.
//!
//! The document is shared through a place every co-author reaches (see
//! [`decker_history`], `share.rs`). Work goes by turns: a person receives what the
//! others sent, sees it as tracked changes under their names, accepts or rejects, and
//! sends the result.
//!
//! Talking to the shared place can take seconds. It is done on the thread that makes
//! the call, never on the thread of the session: the person can keep typing.

use std::path::{Path, PathBuf};

use decker_history::{Access, HistoryError, Incoming, Signer, Versions};
use decker_session::{OpenDocument, Request};
use serde::Serialize;
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Reply, SessionId};
use crate::versions;

/// What receiving brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Received {
    /// The name of who saved the latest version received; `None` when the others had
    /// nothing new.
    pub from: Option<String>,
    /// How many places both sides had changed: their wording shows there as a change,
    /// and rejecting it keeps ours.
    pub conflicts: usize,
    /// The files, other than the text, that both sides changed: ours were kept.
    pub kept: Vec<String>,
}

/// What a session found when asked what the others have.
struct Found {
    /// What they have that we do not.
    incoming: Incoming,
    /// What receiving it brought, to tell the window.
    received: Received,
}

impl Host {
    /// Says where the document of a session is shared.
    pub(crate) fn share_with(&self, session: SessionId, place: String) -> Reply {
        let shared = move |open: &OpenDocument| {
            let done = Versions::start(open.folder().path()).and_then(|versions| versions.share_with(&place));
            versions::reply(done.and_then(|()| versions::list(open.folder())))
        };
        self.question(session, Box::new(shared))
    }

    /// Sends the versions of a session's document to its shared place.
    pub(crate) fn send_versions(&self, session: SessionId, key: Access, signer: Signer) -> Reply {
        let Some(folder) = self.up_to_date(session, signer, "Before sending") else { return unknown(session) };
        let sent = folder.and_then(|folder| Versions::start(&folder)?.send(&key));
        match sent {
            Ok(()) => self.question(session, Box::new(|open| versions::listed(open.folder()))),
            Err(error) => refusal(&error),
        }
    }

    /// Receives what the co-authors sent.
    pub(crate) fn receive(&self, session: SessionId, key: &Access, signer: Signer) -> Reply {
        // What we have is made a version first: their work is compared with it.
        let Some(folder) = self.up_to_date(session, signer.clone(), "Before receiving changes") else {
            return unknown(session);
        };
        if let Err(error) = folder.and_then(|folder| Versions::start(&folder)?.fetch(key)) {
            return refusal(&error);
        }
        let found = match self.ask_for(session, found) {
            Some(Ok(Some(found))) => found,
            Some(Ok(None)) => return Reply::Received(Received { from: None, conflicts: 0, kept: Vec::new() }),
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        let Incoming { version, base, theirs, .. } = found.incoming;
        // Their changes show in the document; it is saved, and the version that says
        // "received" is made of it.
        self.send(session, Request::Receive { base, theirs, author: version.author.clone() });
        self.send(session, Request::Save);
        let note = format!("Received changes from {}", version.author);
        let concluded = self.ask_for(session, move |open| {
            if open.is_modified() {
                return Err("Could not save the document after receiving the changes. Save it again.".to_string());
            }
            let versions = Versions::start(open.folder().path()).map_err(|error| error.to_string())?;
            versions.conclude(&version.id, &note, &signer).map_err(|error| error.to_string())
        });
        match concluded {
            Some(Ok(_)) => Reply::Received(found.received),
            Some(Err(why)) => Reply::Failed(why),
            None => unknown(session),
        }
    }

    /// Saves the document of a session and keeps it as a version if it changed since
    /// the last one, so that the history holds everything the person has. Gives the
    /// folder of the document; `None` when no such session is open.
    fn up_to_date(
        &self,
        session: SessionId,
        signer: Signer,
        note: &'static str,
    ) -> Option<Result<PathBuf, HistoryError>> {
        self.send(session, Request::Save);
        self.ask_for(session, move |open| {
            let folder = open.folder().path().to_path_buf();
            Versions::start(&folder)?.save(note, &signer)?;
            Ok(folder)
        })
    }
}

/// Makes a folder a copy of a shared document.
pub(crate) fn join(place: &str, path: &str, key: &Access) -> Reply {
    match Versions::join(place, Path::new(path), key) {
        Ok(_) => Reply::Done,
        Err(error) => refusal(&error),
    }
}

/// What the others have that the open document has not, with their files brought into
/// the folder. `None` when they have nothing new. Runs on the session's thread.
fn found(open: &OpenDocument) -> Result<Option<Found>, String> {
    let said = |error: HistoryError| error.to_string();
    let folder = open.folder();
    let file = folder.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let versions = Versions::start(folder.path()).map_err(said)?;
    let Some(incoming) = versions.incoming(&file).map_err(said)? else { return Ok(None) };
    // Their text is read before any file is touched: one that cannot be read is
    // refused whole.
    let merged = open.with_theirs(&incoming.base, &incoming.theirs).map_err(|error| error.to_string())?;
    let kept = versions.take_files(&incoming, &file).map_err(said)?;
    let received = Received { from: Some(incoming.version.author.clone()), conflicts: merged.conflicts, kept };
    Ok(Some(Found { incoming, received }))
}

/// Why something about sharing could not be done, as a reply: a place that asks for a
/// key is told apart, so that the window can ask the person.
fn refusal(error: &HistoryError) -> Reply {
    match error {
        HistoryError::Access => Reply::NeedsKey,
        other => Reply::Failed(other.to_string()),
    }
}
