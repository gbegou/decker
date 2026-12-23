//! The versions of an open document or presentation: what the Versions panel of a window asks.
//!
//! A version is the folder of the document as it was when the person chose "Save a
//! version" (see [`decker_history`]). The functions here run on the thread of the
//! session (through [`Session::ask`](decker_session::Session::ask)), after the document
//! was saved: the files they read are the document as the person sees it.

use decker_history::{HistoryError, Signer, Version, VersionId, Versions};
use decker_session::{is_presentation, Folder};
use serde::Serialize;
use ts_rs::TS;

use crate::messages::Reply;

/// The versions of a document, for the panel that lists them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct VersionList {
    /// The versions, the latest first. Empty until the first one is saved.
    pub versions: Vec<Version>,
    /// Whether the files of the document differ from the latest version: there is
    /// something a new version would keep.
    pub changed: bool,
    /// Why the versions of this folder are not kept by decker, when they are not: the
    /// folder is part of a larger git repository. Saving a version is then refused.
    pub elsewhere: Option<String>,
    /// The place the document is shared with (an address on a git host, or a folder);
    /// `None` when it is not shared.
    pub shared: Option<String>,
}

/// The versions of the open document.
pub fn listed(folder: &Folder) -> Reply {
    reply(list(folder))
}

/// Saves the document as it is in its files as a version.
pub fn save(folder: &Folder, modified: bool, note: &str, signer: &Signer) -> Reply {
    if modified {
        // Saving the document was asked just before; it did not work, and the window
        // was told why.
        let what = if is_presentation(folder.file()) { "presentation" } else { "document" };
        return Reply::Failed(format!("Could not save the {what}, so no version was saved."));
    }
    let saved = Versions::start(folder.path()).and_then(|versions| versions.save(note, signer));
    match saved {
        Ok(Some(_)) => listed(folder),
        Ok(None) => Reply::Failed("No changes since the last version.".to_string()),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// Brings a version back as the document. Nothing is lost: the document as it is now
/// is saved as a version first, and the version brought back becomes a new version at
/// the top of the list.
pub fn restore(folder: &Folder, version: &VersionId, signer: &Signer) -> Reply {
    reply(restored(folder, version, signer).and_then(|()| list(folder)))
}

/// The text of the document as it was in a version, as [`Reply::Source`].
pub fn text_at(folder: &Folder, version: &VersionId) -> Reply {
    // The name of the document's file inside its folder: `document.md`.
    let name = folder.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let text = Versions::start(folder.path()).and_then(|versions| versions.file_at(version, &name));
    match text {
        Ok(Some(bytes)) => Reply::Source(String::from_utf8_lossy(&bytes).into_owned()),
        Ok(None) => Reply::Failed("This version has no document.".to_string()),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// The list of versions of the open document.
pub(crate) fn list(folder: &Folder) -> Result<VersionList, HistoryError> {
    match Versions::open(folder.path())? {
        Some(versions) => {
            let (list, changed) = (versions.list()?, versions.changed()?);
            Ok(VersionList { versions: list, changed, elsewhere: None, shared: versions.shared_with() })
        }
        // No version was saved yet. Whether one can be is said now, so that the panel
        // need not offer what would be refused.
        None => {
            let elsewhere = decker_history::kept_elsewhere(folder.path());
            Ok(VersionList { versions: Vec::new(), changed: true, elsewhere, shared: None })
        }
    }
}

/// Does the work of [`restore`].
fn restored(folder: &Folder, version: &VersionId, signer: &Signer) -> Result<(), HistoryError> {
    let versions = Versions::start(folder.path())?;
    let all = versions.list()?;
    let wanted = all.iter().find(|known| known.id == *version);
    let wanted = wanted.ok_or_else(|| HistoryError::NoVersion(version.0.clone()))?;
    // The day of the version: the first ten letters of `2026-12-07T14:30:00Z`.
    let day = wanted.date.get(..10).unwrap_or(&wanted.date);
    versions.save(&format!("Before restoring the version of {day}"), signer)?;
    versions.restore(version)?;
    let note = if wanted.note.is_empty() { String::new() } else { format!(": {}", wanted.note) };
    versions.save(&format!("Restored the version of {day}{note}"), signer)?;
    Ok(())
}

/// A list of versions, or why there is none, as a reply.
pub(crate) fn reply(list: Result<VersionList, HistoryError>) -> Reply {
    match list {
        Ok(list) => Reply::Versions(Box::new(list)),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
