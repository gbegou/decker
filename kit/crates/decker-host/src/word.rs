//! A Word file that comes back from a co-author, merged into the open document.
//!
//! The person exported their document as a Word file and sent it; the co-author changed
//! it in Word and sent it back. "Merge a Word file…" shows what the co-author changed as
//! tracked changes signed with their name, to accept or reject, exactly as "Receive
//! changes" does for a co-author who works in decker (`sharing.rs`).
//!
//! What a Word file cannot hold (notations, the layout…) is not lost in the way: the
//! file carries the document it was made from, and only what differs from it is taken
//! (see `decker_convert::from_docx`, `back.rs`).

use std::path::Path;

use decker_doc::Diagnostic;
use decker_history::{HistoryError, Signer};
use decker_session::{OpenDocument, TheirCopy, TheirFile, Told};
use serde::Serialize;
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Reply, SessionId};
use crate::sharing::received;

/// What a session found in a Word file that comes back.
struct Found {
    /// The copy of who saved the file last.
    copy: TheirCopy,
    /// What was not understood in the file.
    problems: Vec<Diagnostic>,
}

/// What merging a Word file brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct MergedWord {
    /// Who saved the file last: their name signs the changes.
    pub from: String,
    /// How many tracked changes and proposals for the layout the document has now, ours among them. None when all
    /// that came is in the text already: they had been accepted before.
    pub to_review: usize,
    /// How many places both sides had changed in ways that cannot be joined: their wording shows there as a
    /// change to ours. Accepting takes theirs, rejecting keeps ours.
    pub conflicts: usize,
    /// How many sentences both sides changed, each in other words.
    pub same_sentence: usize,
    /// What they did that nothing marks in the text, each in a sentence without its full stop.
    pub moved: Vec<String>,
    /// How many things outside the text both sides changed differently, which wait for a choice.
    pub differences: usize,
    /// What they added under a name we gave to something else, with the name it has here.
    pub told_apart: Vec<(String, String)>,
    /// What was not understood in the file, and what was done instead.
    pub problems: Vec<Diagnostic>,
}

impl Host {
    /// Merges a Word file into the document of a session: what its author changed shows
    /// as tracked changes under their name. What we have is saved as a version first. Answered by [`Reply::Merged`].
    pub(crate) fn merge_word(&self, session: SessionId, path: String, signer: Signer) -> Reply {
        // The file is read first: one that cannot be merged leaves no version behind.
        let found = match self.ask_for(session, move |open| read(open, Path::new(&path))) {
            Some(Ok(found)) => found,
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        match self.up_to_date(session, signer, "Before merging a Word file") {
            // A folder whose versions are kept elsewhere, by git, is merged into all the same.
            Some(Ok(_) | Err(HistoryError::Inside(_))) => {}
            Some(Err(error)) => return Reply::Failed(error.to_string()),
            None => return unknown(session),
        }
        let Found { copy, problems } = found;
        let from = copy.author.clone();
        match self.change_for(session, move |open| received(open, &copy)) {
            Some(Ok(told)) => {
                let Told { to_review, conflicts, same_sentence, moved, differences, told_apart, .. } = told;
                Reply::Merged(Box::new(MergedWord {
                    from,
                    to_review,
                    conflicts,
                    same_sentence,
                    moved,
                    differences,
                    told_apart,
                    problems,
                }))
            }
            Some(Err(why)) => Reply::Failed(why),
            None => unknown(session),
        }
    }
}

/// Reads the Word file for a merge with the open document. Runs on the session's thread.
fn read(open: &OpenDocument, path: &Path) -> Result<Found, String> {
    let bytes = std::fs::read(path).map_err(|error| decker_disk::not_opened(path, &error))?;
    let folder = open.folder().path();
    let back = decker_convert::from_docx::back(&bytes, open.companions().notations.as_ref(), folder)
        .map_err(|error| error.to_string())?;
    // A file decker did not write holds no document to start from: it is compared with
    // the document as it is.
    let base = match back.base {
        Some(base) => base,
        None => open.source().map_err(|error| error.to_string())?,
    };
    // A file that is there is ours, and stays: Word may have written the same picture in another way.
    let new = back.files.into_iter().filter(|file| !folder.join(&file.name).exists());
    let files = new.map(|file| TheirFile { name: file.name, theirs: Some(file.content), ..TheirFile::default() });
    let copy = TheirCopy {
        base,
        theirs: back.theirs,
        author: back.from,
        files: files.collect(),
        notations: None,
        signed: back.signed,
    };
    Ok(Found { copy, problems: back.diagnostics })
}
