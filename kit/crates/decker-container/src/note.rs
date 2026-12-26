//! What is remembered of a file that is unpacked, in `work.json` beside its working folder; and, from
//! it, whether the folder holds work that the file does not.
//!
//! A crash leaves the working folder. The next opening has only this note to tell a folder that can go
//! from one with work in it (`earlier.rs`, `area.rs`), and [`Working`](crate::Working) to tell its own
//! version of the file from someone else's.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::error::ContainerError;
use crate::mark::Mark;
use crate::stamp::{content_stamp, quick_stamp};
use crate::zipped::members_stamp;

/// The name of the note kept beside a working folder.
pub(crate) const NOTE_FILE: &str = "work.json";

/// The size and the date of a file: what tells that someone else wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    /// The size in bytes.
    pub len: u64,
    /// When it was last written, in nanoseconds since 1970; `0` when the system does not say.
    modified: u128,
}

impl Stamp {
    /// The stamp of a file; `None` when it is not there.
    pub(crate) fn of(path: &Path) -> Option<Stamp> {
        let data = std::fs::metadata(path).ok()?;
        let modified = data.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        Some(Stamp { len: data.len(), modified: modified.map_or(0, |duration| duration.as_nanos()) })
    }
}

/// What is kept in `work.json`, beside the working folder: what it held when the file was
/// last read or written.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Note {
    /// The file, as a text for the person who finds the folder.
    pub source: String,
    /// The name of the working folder inside this one.
    pub tree: String,
    /// The stamp of the file when it was last read or written here.
    pub opened: Option<Stamp>,
    /// The number of the list of what was in the file then (see `members_stamp` in `zipped.rs`).
    /// Not in the notes of older versions of decker.
    #[serde(default)]
    pub members: Option<u64>,
    /// What tells the file from a copy of it, as it was when it was last read or written here.
    /// Empty in the notes of older versions of decker.
    #[serde(default)]
    pub mark: Mark,
    /// The quick stamp of the working folder then (see `stamp.rs`).
    pub quick: u64,
    /// The content stamp of the working folder then.
    pub content: u64,
}

impl Note {
    /// The note for a file and its working folder as they are now.
    pub(crate) fn of(source: &Path, tree: &Path) -> Result<Note, ContainerError> {
        Ok(Note {
            source: source.display().to_string(),
            tree: String::new(),
            opened: Stamp::of(source),
            members: members_stamp(source),
            mark: Mark::of(source),
            quick: quick_stamp(tree)?,
            content: content_stamp(tree)?,
        })
    }
}

/// Reads the note of a folder of the area; `None` when there is none or it is not readable.
pub(crate) fn read_note(root: &Path) -> Option<Note> {
    serde_json::from_slice(&std::fs::read(root.join(NOTE_FILE)).ok()?).ok()
}

/// Writes the note, never leaving half of it.
pub(crate) fn write_note(root: &Path, note: &Note) -> Result<(), ContainerError> {
    let (path, beside) = (root.join(NOTE_FILE), root.join("work.json.new"));
    let text = serde_json::to_vec_pretty(note).unwrap_or_default();
    std::fs::write(&beside, text).map_err(|error| ContainerError::io(&beside, error))?;
    std::fs::rename(&beside, &path).map_err(|error| ContainerError::io(&path, error))
}

/// Whether the working folder holds something the file does not: a recovery copy that
/// differs from the text it belongs to, or a change since the file was last read or written.
pub(crate) fn unsaved(tree: &Path, note: &Note) -> Result<bool, ContainerError> {
    if has_recovery(tree) {
        return Ok(true);
    }
    // The quick stamp says "nothing changed" for sure; only when it does not is the
    // content read, which tells a file written again with the same bytes from a change.
    if quick_stamp(tree)? == note.quick {
        return Ok(false);
    }
    Ok(content_stamp(tree)? != note.content)
}

/// The recovery copies of a folder and of those in it (a chapter open alone has its own beside it),
/// each with the file it is the copy of, both named from the folder: `.document.md.recovery`, and
/// `.document.md.2.recovery` for one that was found by an earlier opening and not answered for (see
/// `recovery.rs` of decker-session).
pub(crate) fn recovery_copies(tree: &Path) -> Vec<(PathBuf, PathBuf)> {
    let (mut found, mut folders) = (Vec::new(), vec![PathBuf::new()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(tree.join(&folder)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // The history has thousands of files, and none of them is ours. A link is not followed.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && name != ".git" {
                folders.push(folder.join(&name));
                continue;
            }
            let Some(of) = name.strip_prefix('.').and_then(|name| name.strip_suffix(".recovery")) else { continue };
            let numbered = of.rsplit_once('.').filter(|(_, end)| end.bytes().all(|byte| byte.is_ascii_digit()));
            let of = numbered.map_or(of, |(of, _)| of);
            found.push((folder.join(&name), folder.join(of)));
        }
    }
    found
}

/// Whether the folder has a recovery copy that differs from the file it is the copy of: work
/// the last run did not save. The copy of a document with chapters in files of their own has the
/// chapters in it, and always differs: the folder is then kept once too often, and never lost,
/// and the session, which knows such files, tells whether there is work to offer.
pub(crate) fn has_recovery(tree: &Path) -> bool {
    recovery_copies(tree).into_iter().any(|(copy, of)| {
        match (std::fs::read(tree.join(copy)), std::fs::read(tree.join(of))) {
            (Ok(copy), Ok(saved)) => copy != saved,
            (Ok(_), Err(_)) => true,
            (Err(_), _) => false,
        }
    })
}
