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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_history::{is_web, Access, HistoryError, Signer, Version, Versions};
use decker_session::{OpenDocument, Request};
use serde::Serialize;
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Reply, SessionId};
use crate::versions;

/// What receiving brought. What we had before is a version: the host saves it first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Received {
    /// The name of who saved the latest version received; `None` when the others had
    /// nothing new.
    pub from: Option<String>,
    /// How many places both sides had changed in ways that cannot be joined: their wording shows there as a
    /// change to ours. Accepting takes theirs, rejecting keeps ours.
    pub conflicts: usize,
    /// The files of the chapters those places are in, for a document that has some.
    pub conflict_files: Vec<String>,
    /// How many sentences both sides changed, each in other words: both changes are there, and
    /// the sentence is worth reading again.
    pub same_sentence: usize,
    /// What they moved, each in a sentence without its full stop: "Section 3.2 moved after Section 4.1". It is
    /// moved here too, and nothing marks it in the text.
    pub moved: Vec<String>,
    /// The files, other than the text, that both sides changed: ours were kept.
    pub kept: Vec<String>,
}

/// What a session found when asked what the others have.
struct Found {
    /// Their latest version.
    version: Version,
    /// The text both copies started from.
    base: String,
    /// Their text.
    theirs: String,
    /// What receiving it brought, to tell the window.
    received: Received,
}

impl Host {
    /// Says where the document of a session is shared.
    pub(crate) fn share_with(&self, session: SessionId, place: String) -> Reply {
        self.agreed(&place);
        let shared = move |open: &OpenDocument| {
            let done = Versions::start(open.folder().path()).and_then(|mut versions| versions.share_with(&place));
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
            Some(Ok(None)) => return Reply::Received(Received::default()),
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        let Found { version, base, theirs, received } = found;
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
            Some(Ok(_)) => Reply::Received(received),
            Some(Err(why)) => Reply::Failed(why),
            None => unknown(session),
        }
    }

    /// Makes a folder a copy of a shared document.
    pub(crate) fn join(&self, place: &str, path: &str, key: &Access) -> Reply {
        match Versions::join(place, Path::new(path), key) {
            Ok(_) => {
                self.agreed(place);
                Reply::Done
            }
            Err(error) => refusal(&error),
        }
    }

    /// Remembers an address of the web that the person typed or agreed to, for the next times too. A folder of
    /// this computer is asked about again.
    pub(crate) fn agreed(&self, place: &str) {
        // An address with a password in it is not copied to one more file.
        if !is_web(place) || place.contains('@') {
            return;
        }
        if let Err(error) = self.macros.settings().agree_to_share(place.trim()) {
            log::warn!("the shared place is not remembered: {error}");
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

/// What the others have that the open document has not, with their files brought into
/// the folder. `None` when they have nothing new. Runs on the session's thread.
fn found(open: &OpenDocument) -> Result<Option<Found>, String> {
    let said = |error: HistoryError| error.to_string();
    let folder = open.folder();
    let file = versions::name_of(folder);
    let versions = Versions::start(folder.path()).map_err(said)?;
    let Some(incoming) = versions.incoming().map_err(said)? else { return Ok(None) };
    let text = |id| versions::text_in(&versions, id, &file).map(Option::unwrap_or_default).map_err(said);
    let (base, theirs) = (text(&incoming.common)?, text(&incoming.version.id)?);
    if let Some(missing) = theirs.missing.difference(&base.missing).next() {
        // Merged, the chapter would seem to have been emptied by them.
        return Err(format!(
            "Could not receive the changes: the version of {} has no readable {missing}. Ask them to put it \
             right and to send it again.",
            incoming.version.author
        ));
    }
    // Their text is read before any file is touched: one that cannot be read is
    // refused whole.
    let merged =
        open.with_theirs(&base.text, &theirs.text, &incoming.version.author).map_err(|error| error.to_string())?;
    // The files of the text, on either side: what is in them is in the texts just merged.
    let ours = open.texts().map_err(|error| error.to_string())?.chapters.into_iter().map(|(name, _)| name);
    let mut texts: BTreeSet<String> = ours.chain(open.chapters_gone()).chain([file]).collect();
    texts.extend(base.chapters);
    texts.extend(theirs.chapters);
    let kept = versions.take_files(&incoming, &texts).map_err(said)?;
    let (from, conflicts) = (Some(incoming.version.author.clone()), merged.conflicts);
    let decker_doc::Merged { conflict_files, same_sentence, moved, .. } = merged;
    let received = Received { from, conflicts, conflict_files, same_sentence, moved, kept };
    Ok(Some(Found { version: incoming.version, base: base.text, theirs: theirs.text, received }))
}

/// Why something about sharing could not be done, as a reply: a place that asks for a
/// key is told apart, so that the window can ask the person.
fn refusal(error: &HistoryError) -> Reply {
    match error {
        HistoryError::Access => Reply::NeedsKey,
        other => Reply::Failed(other.to_string()),
    }
}
