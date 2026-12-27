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
use decker_session::{OpenDocument, Request};

use crate::host::{unknown, Host};
use crate::messages::{Reply, SessionId};

/// What a session found in a Word file that comes back.
struct Found {
    /// The text both started from.
    base: String,
    /// The text the co-author has now.
    theirs: String,
    /// Who saved the file last.
    from: String,
    /// What the merge says of itself: the places to choose, the sentences to read again, what moved.
    merged: decker_doc::Merged,
    /// What was not understood in the file.
    problems: Vec<Diagnostic>,
}

impl Host {
    /// Merges a Word file into the document of a session: what its author changed shows
    /// as tracked changes under their name. Answered by [`Reply::Merged`].
    pub(crate) fn merge_word(&self, session: SessionId, path: String) -> Reply {
        let found = match self.ask_for(session, move |open| read(open, Path::new(&path))) {
            Some(Ok(found)) => found,
            Some(Err(why)) => return Reply::Failed(why),
            None => return unknown(session),
        };
        self.send(session, Request::Receive { base: found.base, theirs: found.theirs, author: found.from.clone() });
        let decker_doc::Merged { conflicts, same_sentence, moved, .. } = found.merged;
        Reply::Merged { from: found.from, conflicts, same_sentence, moved, problems: found.problems }
    }
}

/// Reads the Word file for a merge with the open document, and brings the pictures its
/// author added into the folder. Runs on the session's thread.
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
    let merged = open.with_theirs(&base, &back.theirs, &back.from).map_err(|error| error.to_string())?;
    for file in &back.files {
        // A file that is there is ours, and stays: only what is new is written.
        let target = folder.join(&file.name);
        if target.exists() {
            continue;
        }
        let written = target
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&target, &file.content));
        written.map_err(|error| decker_disk::not_saved(&target, &error))?;
    }
    Ok(Found { base, theirs: back.theirs, from: back.from, merged, problems: back.diagnostics })
}
