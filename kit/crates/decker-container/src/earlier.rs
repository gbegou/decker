//! The working folder a file starts with: a fresh one, or the one an earlier run left with work
//! that never reached the file.
//!
//! A working folder is found by the path of its file. A person who renames `paper.dkw` after a
//! crash, or moves it to another folder, would then find the file without the work: so when
//! nothing waits under the path of a file, the folders that hold unsaved work are looked at for
//! one whose file held exactly what this file holds and is not where it was. It is the same file
//! under another name, and the work goes with it.
//!
//! A file that is where it was, but changed, was not moved: a co-author or a synchronizer wrote
//! it, and a file with its earlier content is a copy. Only when another file was put in the old
//! place of one that was renamed does the work go to the renamed one, which is known by its mark
//! (`mark.rs`).

use std::path::{Path, PathBuf};

use crate::area::Area;
use crate::error::ContainerError;
use crate::lock::lock;
use crate::note::{has_recovery, read_note, unsaved, write_note, Note, Stamp, NOTE_FILE};
use crate::stamp::content_stamp;
use crate::zipped::{members_stamp, unpack};

/// The folder, beside the working folder, where a file is unpacked before it takes its place.
pub(crate) const FRESH: &str = ".fresh";

/// The folder where the working folder goes while another takes its place.
pub(crate) const OLD: &str = ".old";

/// What an opening starts with.
pub(crate) struct Started {
    /// The note of the working folder.
    pub note: Note,
    /// Whether the folder holds work of an earlier run.
    pub earlier: bool,
}

/// Makes the working folder `tree` of the file `source`, in its place `root` of the area.
pub(crate) fn start(area: &Area, root: &Path, tree: &Path, source: &Path) -> Result<Started, ContainerError> {
    if !tree.exists() && root.join(OLD).is_dir() {
        // The last run stopped between the two steps of reading the file again.
        std::fs::rename(root.join(OLD), tree).map_err(|error| ContainerError::io(tree, error))?;
    }
    if let Some(note) = read_note(root) {
        let held = root.join(&note.tree);
        if held.is_dir() && unsaved(&held, &note)? && !is_in_file(root, &held, source, &note) {
            log::info!("the working folder {} of an earlier run holds unsaved work: kept", held.display());
            if held != tree {
                // On Windows and macOS `Paper.dkw` and `paper.dkw` are one path.
                std::fs::rename(&held, tree).map_err(|error| ContainerError::io(&held, error))?;
            }
            return Ok(Started { note: Note { tree: name_of(tree), ..note }, earlier: true });
        }
    }
    let note = fresh(root, tree, source)?;
    let Some(orphan) = moved(area, root, &note) else {
        write_note(root, &note)?;
        return Ok(Started { note, earlier: false });
    };
    log::info!("{} was elsewhere when it was last open: its unsaved work is taken from there", source.display());
    let Note { source, tree: name, opened, members, mark, .. } = note;
    let note = Note { source, tree: name, opened, members, mark, ..orphan.note };
    adopt(root, tree, &orphan.root, &orphan.tree, &note)?;
    Ok(Started { note, earlier: true })
}

/// Unpacks the file as the working folder, in the place of whatever is there. The note is not
/// written yet: a crash meanwhile leaves a folder without one, which nobody takes for work.
fn fresh(root: &Path, tree: &Path, source: &Path) -> Result<Note, ContainerError> {
    let _ = std::fs::remove_file(root.join(NOTE_FILE));
    if tree.exists() {
        std::fs::remove_dir_all(tree).map_err(|error| ContainerError::io(tree, error))?;
    }
    // Before the file is read: what someone writes from now on is not what is shown.
    let (opened, members) = (Stamp::of(source), members_stamp(source));
    unpack(source, tree)?;
    Ok(Note { tree: name_of(tree), opened, members, ..Note::of(source, tree)? })
}

/// Whether the file holds what the folder holds although the note says otherwise: the last run
/// stopped after the file was written and before that was noted. There is no work to ask about.
fn is_in_file(root: &Path, held: &Path, source: &Path, note: &Note) -> bool {
    if has_recovery(held) || Stamp::of(source) == note.opened {
        return false;
    }
    let look = root.join(FRESH);
    let _ = std::fs::remove_dir_all(&look);
    let same = unpack(source, &look).is_ok()
        && matches!((content_stamp(&look), content_stamp(held)), (Ok(file), Ok(folder)) if file == folder);
    let _ = std::fs::remove_dir_all(&look);
    same
}

/// A working folder with unsaved work whose file has another path now.
struct Orphan {
    /// Its place in the area.
    root: PathBuf,
    /// The working folder.
    tree: PathBuf,
    /// Its note.
    note: Note,
}

/// The folder of the area that holds the unsaved work of the file that `note` describes, from
/// when it had another path; the latest, if there are several.
fn moved(area: &Area, root: &Path, note: &Note) -> Option<Orphan> {
    let entries = std::fs::read_dir(area.root()).ok()?;
    let others = entries.flatten().map(|entry| entry.path()).filter(|other| other != root);
    let found = others.filter_map(|other| {
        let theirs = read_note(&other).filter(|theirs| theirs.content == note.content)?;
        // A file is still there: this one is a copy, and the work is the other's, unless this
        // one is the very file that was there.
        let there = Stamp::of(Path::new(&theirs.source));
        let same = theirs.mark.is_same_file(note.mark) && there != theirs.opened;
        if there.is_some() && !same {
            return None;
        }
        // Open now, in this window or another: its file was moved under it.
        drop(lock(&other, Path::new(&theirs.source)).ok()?);
        let tree = other.join(&theirs.tree);
        let holds = tree.is_dir() && unsaved(&tree, &theirs).unwrap_or(false);
        holds.then_some(Orphan { root: other, tree, note: theirs })
    });
    let when = |orphan: &Orphan| std::fs::metadata(&orphan.tree).and_then(|data| data.modified()).ok();
    found.max_by_key(when)
}

/// Puts the working folder of an orphan in the place of the one just unpacked. A crash at any
/// step leaves the work in one of the two places, with a note that says so.
fn adopt(root: &Path, tree: &Path, from_root: &Path, from: &Path, note: &Note) -> Result<(), ContainerError> {
    std::fs::remove_dir_all(tree).map_err(|error| ContainerError::io(tree, error))?;
    write_note(root, note)?;
    std::fs::rename(from, tree).map_err(|error| ContainerError::io(from, error))?;
    let _ = std::fs::remove_dir_all(from_root);
    Ok(())
}

/// The last name of a path.
fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}
