//! The versions of an open document or presentation: what the Versions panel of a window asks.
//!
//! A version is the folder of the document as it was when the person chose "Save a
//! version" (see [`decker_history`]). The functions here run on the thread of the
//! session (through [`Session::ask`](decker_session::Session::ask)), after the document
//! was saved: the files they read are the document as the person sees it.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::format::{join, ChapterFault};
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
    /// Whether the person knows that place: they typed it, or agreed to it. An address that came with
    /// the document is shown to them first, and [`Call::ShareWith`](crate::Call::ShareWith) says that
    /// they agree.
    pub agreed: bool,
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

/// The text of a document or a presentation as it was in a version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextIn {
    /// The text, with the chapters that were in files of their own.
    pub text: String,
    /// The files of those chapters.
    pub chapters: BTreeSet<String>,
    /// Those that the version does not have, or that cannot be read.
    pub missing: BTreeSet<String>,
}

/// The text of a document or a presentation as it was in a version, whole; `None` when the version
/// has no file of the name `file`.
///
/// # Errors
///
/// [`HistoryError`] when the version cannot be read.
pub fn text_in(versions: &Versions, version: &VersionId, file: &str) -> Result<Option<TextIn>, HistoryError> {
    let read = |name: &str| -> Result<Option<String>, HistoryError> {
        let bytes = versions.file_at(version, name)?;
        Ok(bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    };
    let Some(main) = read(file)? else { return Ok(None) };
    let (mut chapters, mut missing) = (BTreeSet::new(), BTreeSet::new());
    if is_presentation(Path::new(file)) {
        return Ok(Some(TextIn { text: main, chapters, missing }));
    }
    let joined = join(&main, |name| {
        chapters.insert(name.to_string());
        read(name).ok().flatten().ok_or(ChapterFault::NotFound)
    });
    let unread = joined.faults.into_iter().filter(|(_, fault)| *fault != ChapterFault::InPlace);
    missing.extend(unread.map(|(name, _)| name));
    Ok(Some(TextIn { text: joined.text, chapters, missing }))
}

/// The name of the file of the text in its folder: `document.md`.
pub(crate) fn name_of(folder: &Folder) -> String {
    folder.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The text of the document as it was in a version, as [`Reply::Source`].
pub fn text_at(folder: &Folder, version: &VersionId) -> Reply {
    let text = Versions::start(folder.path()).and_then(|versions| text_in(&versions, version, &name_of(folder)));
    match text {
        Ok(Some(found)) => Reply::Source(found.text),
        Ok(None) => Reply::Failed("This version has no document.".to_string()),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// The list of versions of the open document.
pub(crate) fn list(folder: &Folder) -> Result<VersionList, HistoryError> {
    match Versions::open(folder.path())? {
        Some(versions) => {
            let (list, changed) = (versions.list()?, versions.changed()?);
            Ok(VersionList {
                versions: list,
                changed,
                elsewhere: None,
                shared: versions.shared_with(),
                agreed: versions.is_agreed(),
            })
        }
        // No version was saved yet. Whether one can be is said now, so that the panel
        // need not offer what would be refused.
        None => {
            let elsewhere = decker_history::kept_elsewhere(folder.path());
            Ok(VersionList { versions: Vec::new(), changed: true, elsewhere, shared: None, agreed: false })
        }
    }
}

/// Does the work of [`restore`].
fn restored(folder: &Folder, version: &VersionId, signer: &Signer) -> Result<(), HistoryError> {
    let versions = Versions::start(folder.path())?;
    let wanted = wanted(&versions, version)?;
    let day = day_of(&wanted);
    versions.save(&format!("Before restoring the version of {day}"), signer)?;
    versions.restore(version)?;
    let note = if wanted.note.is_empty() { String::new() } else { format!(": {}", wanted.note) };
    versions.save(&format!("Restored the version of {day}{note}"), signer)?;
    Ok(())
}

/// What is known of a version.
pub(crate) fn wanted(versions: &Versions, version: &VersionId) -> Result<Version, HistoryError> {
    let found = versions.list()?.into_iter().find(|known| known.id == *version);
    found.ok_or_else(|| HistoryError::NoVersion(version.0.clone()))
}

/// The day of a version: the first ten letters of `2026-12-07T14:30:00Z`.
pub(crate) fn day_of(version: &Version) -> &str {
    version.date.get(..10).unwrap_or(&version.date)
}

/// A list of versions, or why there is none, as a reply.
pub(crate) fn reply(list: Result<VersionList, HistoryError>) -> Reply {
    match list {
        Ok(list) => Reply::Versions(Box::new(list)),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
