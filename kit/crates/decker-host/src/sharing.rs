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

use decker_doc::Document;
use decker_history::{is_web, Access, HistoryError, Signer, Version, VersionId, Versions};
use decker_science::bib::safe_name;
use decker_science::notations::NOTATIONS_FILE;
use decker_session::{Done, Keep, OpenDocument, Request, TheirCopy, TheirFile, Told};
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
    /// How many tracked changes and proposals for the layout the document has now from others. None when all
    /// that came is in the text already: they had been accepted before.
    pub to_review: usize,
    /// How many places both sides had changed in ways that cannot be joined: their wording shows there as a
    /// change to ours. Accepting takes theirs, rejecting keeps ours.
    pub conflicts: usize,
    /// The files of the chapters those places are in, for a document that has some.
    pub conflict_files: Vec<String>,
    /// How many sentences both sides changed, each in other words: both changes are there, and
    /// the sentence is worth reading again.
    pub same_sentence: usize,
    /// What they did that nothing marks in the text, each in a sentence without its full stop: "Section 3.2 moved
    /// after Section 4.1", "The layout has changed". It is done here too.
    pub moved: Vec<String>,
    /// How many things outside the text both sides changed differently: entries of the bibliography, notations,
    /// files, lines of the title block, options of the layout. Ours stay, and the Review panel asks.
    pub differences: usize,
    /// What they added under a name we gave to something else, with the name it has here: entries and pictures.
    pub told_apart: Vec<(String, String)>,
}

/// What a session found when asked what the others have.
struct Found {
    /// Their latest version.
    version: Version,
    /// Their copy, and what both started from.
    copy: TheirCopy,
}

impl Host {
    /// Says where the document of a session is shared.
    pub(crate) fn share_with(&self, session: SessionId, place: String) -> Reply {
        if let Some(document) = self.consent_key(session) {
            self.agreed(&place, &document);
        }
        let shared = move |open: &OpenDocument| {
            let done = Versions::start(open.folder().path()).and_then(|mut versions| versions.share_with(&place));
            versions::reply(done.and_then(|()| versions::list(open.folder())))
        };
        self.question(session, Box::new(shared))
    }

    /// Sends the versions of a session's document to its shared place.
    pub(crate) fn send_versions(&self, session: SessionId, key: Access, signer: Signer) -> Reply {
        self.recall_places(session);
        let Some(folder) = self.up_to_date(session, signer, "Before sending") else { return unknown(session) };
        let sent = match self.ask_for(session, waiting) {
            Some(Ok(0)) => folder.and_then(|folder| Versions::start(&folder)?.send(&key)),
            Some(Ok(count)) => return Reply::Failed(still_waits(count)),
            // Whether something waits is not known: nothing is sent. Why there is no version says more.
            Some(Err(error)) => folder.and(Err(error)),
            None => return unknown(session),
        };
        match sent {
            Ok(()) => self.question(session, Box::new(|open| versions::listed(open.folder()))),
            Err(error) => refusal(&error),
        }
    }

    /// Receives what the co-authors sent.
    pub(crate) fn receive(&self, session: SessionId, key: &Access, signer: Signer) -> Reply {
        self.recall_places(session);
        // What we have is made a version first: their work is compared with it.
        let Some(folder) = self.up_to_date(session, signer.clone(), "Before receiving changes") else {
            return unknown(session);
        };
        if let Err(error) = folder.and_then(|folder| Versions::start(&folder)?.fetch(key)) {
            return refusal(&error);
        }
        let found = match self.ask_for(session, found) {
            Some(Ok(Some(found))) => found,
            Some(Ok(None)) => return Reply::Received(Box::default()),
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        let Found { version, copy } = found;
        // Their changes show in the document; it is saved, and the version that says
        // "received" is made of it.
        let told = match self.change_for(session, move |open| received(open, &copy)) {
            Some(Ok(told)) => told,
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        self.send(session, Request::Save);
        let note = format!("Received changes from {}", version.author);
        let concluded = self.ask_for(session, move |open| {
            if open.is_modified() {
                return Err("Could not save the document after receiving the changes. Save it again.".to_string());
            }
            let versions = versions::started(open.folder()).map_err(|error| error.to_string())?;
            versions.conclude(&version.id, &note, &signer).map_err(|error| error.to_string())?;
            Ok(version.author)
        });
        match concluded {
            Some(Ok(from)) => {
                let Told { to_review, conflicts, conflict_files, same_sentence, moved, differences, told_apart } = told;
                let from = Some(from);
                let received = Received {
                    from,
                    to_review,
                    conflicts,
                    conflict_files,
                    same_sentence,
                    moved,
                    differences,
                    told_apart,
                };
                Reply::Received(Box::new(received))
            }
            Some(Err(why)) => Reply::Failed(why),
            None => unknown(session),
        }
    }

    /// Chooses between ours and theirs, for something both changed outside the text.
    pub(crate) fn choose(&self, session: SessionId, difference: u64, keep: Keep) -> Reply {
        let chosen = self.change_for(session, move |open| match open.choose(difference, keep) {
            Ok(done) => (Reply::Done, done),
            Err(error) => (Reply::Failed(error.to_string()), None),
        });
        chosen.unwrap_or_else(|| unknown(session))
    }

    /// Makes a folder a copy of a shared document.
    pub(crate) fn join(&self, place: &str, path: &str, key: &Access) -> Reply {
        match Versions::join(place, Path::new(path), key) {
            Ok(_) => {
                self.agreed(place, Path::new(path));
                Reply::Done
            }
            Err(error) => refusal(&error),
        }
    }

    /// Remembers a place that the person typed or agreed to, for the next times too: an address of the web for every
    /// document, a folder of this computer for this one, which is a file or a folder.
    pub(crate) fn agreed(&self, place: &str, document: &Path) {
        // An address with a password in it is not copied to one more file.
        if place.contains("://") && place.contains('@') {
            return;
        }
        let settings = self.macros.settings();
        let noted = if is_web(place) {
            settings.agree_to_share(place.trim())
        } else {
            settings.agree_to_share_through(document, place.trim())
        };
        if let Err(error) = noted {
            log::warn!("the shared place is not remembered: {error}");
        }
    }

    /// Finds again the folders the person agreed to share the document of a session through, in an earlier run.
    pub(crate) fn recall_places(&self, session: SessionId) {
        let Some(document) = self.consent_key(session) else { return };
        self.macros.settings().shared_folders(&document).iter().for_each(|place| decker_history::agree(place));
    }

    /// Saves the document of a session and keeps it as a version if it changed since
    /// the last one, so that the history holds everything the person has. Gives the
    /// folder of the document; `None` when no such session is open.
    pub(crate) fn up_to_date(
        &self,
        session: SessionId,
        signer: Signer,
        note: &'static str,
    ) -> Option<Result<PathBuf, HistoryError>> {
        self.send(session, Request::Save);
        self.ask_for(session, move |open| {
            versions::started(open.folder())?.save(note, &signer)?;
            Ok(open.folder().path().to_path_buf())
        })
    }
}

/// What the others have that the open document has not. `None` when they have nothing new. Runs on the session's thread.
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
    // The files of the text, on either side: what is in them is in the texts just merged.
    let ours = open.texts().map_err(|error| error.to_string())?.chapters.into_iter().map(|(name, _)| name);
    let mut texts: BTreeSet<String> = ours.chain(open.chapters_gone()).chain([file]).collect();
    texts.extend(base.chapters);
    texts.extend(theirs.chapters);
    let files = versions.their_files(&incoming, &texts).map_err(said)?;
    let files = files.into_iter().map(|file| {
        let decker_history::TheirFile { name, base, theirs, joined } = file;
        TheirFile { name, base, theirs, joined }
    });
    let author = incoming.version.author.clone();
    let notations = versions.file_at(&incoming.common, NOTATIONS_FILE).map_err(said)?;
    let copy = TheirCopy {
        base: base.text,
        theirs: theirs.text,
        author,
        files: files.collect(),
        notations,
        signed: Vec::new(),
    };
    Ok(Some(Found { version: incoming.version, copy }))
}

/// Merges a copy into the open document, as [`Host::change_for`] asks it.
pub(crate) fn received(open: &mut OpenDocument, copy: &TheirCopy) -> (Result<Told, String>, Option<Done>) {
    match open.receive(copy) {
        Ok((told, done)) => (Ok(told), done),
        Err(error) => (Err(error.to_string()), None),
    }
}

/// Why nothing is sent while changes received wait.
fn still_waits(count: usize) -> String {
    let changes =
        if count == 1 { "1 received change waits".to_string() } else { format!("{count} received changes wait") };
    format!("Could not send: {changes} for your decision. Decide in Review ▸ Changes and comments, then send again.")
}

/// The signatures of the changes that wait in a document.
fn signatures(document: &Document) -> BTreeSet<(String, String)> {
    let review = decker_doc::review(document);
    let words = review.changes.into_iter().map(|change| (change.revision.author, change.revision.date));
    let layouts = review.layouts.into_iter().map(|one| (one.proposal.author, one.proposal.date));
    words.chain(layouts).collect()
}

/// How many of the changes that receiving put in the document still wait for a decision. Sent like that, the words of
/// a co-author would come back to them as a proposal. What somebody else proposed and sent as such may go on: it was
/// not receiving that marked it.
fn waiting(open: &OpenDocument) -> Result<usize, HistoryError> {
    let differences = open.document().differences.iter().filter(|one| !one.proposed).count();
    match waiting_words(open) {
        // The choices are in the document itself: they wait even where its versions cannot be read.
        Err(_) if differences > 0 => Ok(differences),
        words => Ok(words? + differences),
    }
}

/// The part of [`waiting`] that is in the text and the layout: what receiving marked, by the versions it made.
fn waiting_words(open: &OpenDocument) -> Result<usize, HistoryError> {
    let document = open.document();
    let versions = Versions::start(open.folder().path())?;
    let file = versions::name_of(open.folder());
    let acronyms = open.companions().acronyms();
    let signed = |version: &VersionId| -> Result<BTreeSet<(String, String)>, HistoryError> {
        let text = versions::text_in(&versions, version, &file)?.unwrap_or_default().text;
        Ok(decker_doc::format::read(&text, &acronyms).map(|one| signatures(&one)).unwrap_or_default())
    };
    let mut made = BTreeSet::new();
    for received in versions.received_since_sent()? {
        let (ours, theirs) = (signed(&received.ours)?, signed(&received.theirs)?);
        made.extend(signed(&received.version)?.into_iter().filter(|one| !ours.contains(one) && !theirs.contains(one)));
    }
    let review = decker_doc::review(document);
    let is_made = |author: &String, date: &String| made.contains(&(author.clone(), date.clone()));
    let words = review.changes.iter().filter(|one| is_made(&one.revision.author, &one.revision.date)).count();
    let layouts = review.layouts.iter().filter(|one| is_made(&one.proposal.author, &one.proposal.date)).count();
    Ok(words + layouts)
}

/// Why something about sharing could not be done, as a reply: a place that asks for a
/// key is told apart, so that the window can ask the person.
fn refusal(error: &HistoryError) -> Reply {
    match error {
        HistoryError::Access => Reply::NeedsKey,
        other => Reply::Failed(other.to_string()),
    }
}

/// The name to propose for a copy of a shared document: its title, else what the place is called. A place that cannot
/// be read for another reason than a missing key or document gives its own name: joining it says what is wrong.
pub(crate) fn shared_name(place: &str, key: &Access) -> Reply {
    let title = match Versions::peek(place, decker_session::DOCUMENT_FILE, key) {
        Ok(text) => text.and_then(|text| title_of(&text)),
        Err(error @ (HistoryError::Access | HistoryError::NothingSent | HistoryError::Address(_))) => {
            return refusal(&error)
        }
        Err(_) => None,
    };
    let named = title.unwrap_or_else(|| safe_name(name_of_place(place)));
    Reply::SharedName(named)
}

/// The title of a document as the name of a file; `None` when it has none.
fn title_of(text: &str) -> Option<String> {
    let document = decker_doc::format::read(text, &BTreeSet::new()).ok()?;
    let name = safe_name(&document.meta.title.to_plain());
    (!name.is_empty()).then_some(name)
}

/// The last part of the address of a shared place: `beam` for `https://host/ana/beam.git`.
fn name_of_place(place: &str) -> &str {
    let last = place.trim().trim_end_matches(['/', '\\']).rsplit(['/', '\\', ':']).next().unwrap_or_default();
    last.strip_suffix(".git").unwrap_or(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_document_is_proposed_under_its_title_or_the_name_of_its_place() {
        assert_eq!(
            title_of("+++\ntitle = \"Waves: *what* now?\"\n+++\n\nText.\n").as_deref(),
            Some("Waves - what now")
        );
        assert_eq!(title_of("Text.\n"), None);
        assert_eq!(name_of_place("https://host.org/ana/beam.git"), "beam");
        assert_eq!(name_of_place(r"C:\Shared\beam\"), "beam");
    }
}
