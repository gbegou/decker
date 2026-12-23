//! A file that is open: its working folder, its lock, and the save that packs it again.
//!
//! The session works on a folder, always. Opening a `.dkw` or `.dks` file unpacks it into a
//! working folder in the person's [`Area`]; saving packs the working folder over the file
//! (atomically, see `zipped.rs`); closing removes the working folder when everything is
//! saved. Three things protect the person's work:
//!
//! - **Recovery goes through the working folder.** The session keeps its recovery copy
//!   in it, as it does in any folder. After a crash the working folder is still there; the
//!   next opening of the file finds it, keeps it (it holds unsaved work), and the session
//!   offers the recovery copy as it always has.
//! - **A lock.** While a file is open, its working folder's lock file is locked with the
//!   system's file locks, which a crash releases by itself. A second opening of the same
//!   file, from this program or another, is refused instead of making two copies that
//!   would overwrite each other.
//! - **A file changed by someone else is not overwritten.** The size and date of the file
//!   are noted when it is read and when it is written. If they are not the same at the next
//!   save, someone else wrote it (a synchronised folder, a co-author): [`Working::save`]
//!   says [`ContainerError::Changed`] and the person chooses what to do. A person who says
//!   "replace it" uses [`Working::save_over`].

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::area::{Area, LOCK_FILE};
use crate::error::ContainerError;
use crate::kind::Kind;
use crate::zipped::{content_stamp, pack, peek, quick_stamp, unpack};

/// The name of the note kept beside a working folder.
pub(crate) const NOTE_FILE: &str = "work.json";

/// The size and the date of a file: what tells that someone else wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    /// The size in bytes.
    len: u64,
    /// When it was last written, in nanoseconds since 1970; `0` when the system does not say.
    modified: u128,
}

impl Stamp {
    /// The stamp of a file; `None` when it is not there.
    fn of(path: &Path) -> Option<Stamp> {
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
    source: String,
    /// The name of the working folder inside this one.
    pub tree: String,
    /// The stamp of the file when it was last read or written here.
    opened: Option<Stamp>,
    /// The quick stamp of the working folder then (see `zipped.rs`).
    quick: u64,
    /// The content stamp of the working folder then.
    content: u64,
}

/// Reads the note of a folder of the area; `None` when there is none or it is not readable.
pub(crate) fn read_note(root: &Path) -> Option<Note> {
    serde_json::from_slice(&std::fs::read(root.join(NOTE_FILE)).ok()?).ok()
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

/// Whether the folder has a recovery copy (`.document.md.recovery`) that differs from the
/// file it is the copy of: work the last run did not save.
fn has_recovery(tree: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(tree) else { return false };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(of) = name.strip_prefix('.').and_then(|rest| rest.strip_suffix(".recovery")) else { return false };
        match (std::fs::read(entry.path()), std::fs::read(tree.join(of))) {
            (Ok(copy), Ok(saved)) => copy != saved,
            (Ok(_), Err(_)) => true,
            (Err(_), _) => false,
        }
    })
}

/// What became of a working folder when its file was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    /// Everything was saved: the working folder is gone.
    Removed,
    /// The working folder holds work that is not in the file; it stays, and the next
    /// opening of the file finds it.
    Kept,
}

/// A file that is open: see the top of this module.
#[derive(Debug)]
pub struct Working {
    /// The file, as a full path.
    source: PathBuf,
    /// What it holds.
    kind: Kind,
    /// The folder of this file in the area.
    root: PathBuf,
    /// The working folder: what the session opens.
    tree: PathBuf,
    /// The lock, held until this value is dropped.
    lock: Option<File>,
    /// What the working folder held when the file was last read or written.
    note: Note,
    /// Whether it was opened to look at only: no saving, and no trace left.
    viewing: bool,
}

impl Working {
    /// Opens a file for work: unpacks it into its working folder, or finds the working
    /// folder a crash left with unsaved work in it and keeps that. The file stays locked
    /// until the `Working` is dropped.
    ///
    /// # Errors
    ///
    /// [`ContainerError::Busy`] when the file is open already, [`ContainerError::NotDecker`] or
    /// [`ContainerError::TooNew`] when it is not a file this decker reads,
    /// [`ContainerError::Io`] when the disk refuses.
    pub fn open(area: &Area, file: &Path) -> Result<Working, ContainerError> {
        let source = file.canonicalize().map_err(|error| ContainerError::io(file, error))?;
        let kind = peek(&source)?;
        let root = area.folder_of(&source);
        std::fs::create_dir_all(&root).map_err(|error| ContainerError::io(&root, error))?;
        let lock = lock(&root, &source)?;
        let tree = root.join(tree_name(&source));
        let note = start(&root, &tree, &source)?;
        let note = Note { tree: tree_name(&source), ..note };
        log::info!("opened {} in {}", source.display(), root.display());
        Ok(Working { source, kind, root, tree, lock: Some(lock), note, viewing: false })
    }

    /// Opens a file to look at it: a private copy, for the program that typesets it or shows
    /// it, which saves nothing and leaves nothing. It does not lock, so a file open for work
    /// elsewhere can be looked at. The copy is removed when the value is dropped.
    ///
    /// # Errors
    ///
    /// As [`Working::open`], but never [`ContainerError::Busy`].
    pub fn view(area: &Area, file: &Path) -> Result<Working, ContainerError> {
        let source = file.canonicalize().map_err(|error| ContainerError::io(file, error))?;
        let kind = peek(&source)?;
        let root = area.scratch("view");
        std::fs::create_dir_all(&root).map_err(|error| ContainerError::io(&root, error))?;
        let lock = lock(&root, &source)?;
        let tree = root.join(tree_name(&source));
        let made = unpack(&source, &tree).and_then(|_| Note::of(&source, &tree));
        let note = made.inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&root);
        })?;
        Ok(Working { source, kind, root, tree, lock: Some(lock), note, viewing: true })
    }

    /// Makes a new file: `make` writes the new document or presentation into an empty folder
    /// of the area, which is then packed as `target`. The folder is removed afterwards. A
    /// file that is there already is never replaced.
    ///
    /// # Errors
    ///
    /// [`ContainerError::Taken`] when `target` exists, whatever `make` says, or the error
    /// of `make`, or [`ContainerError::Io`].
    pub fn create<E: From<ContainerError>>(
        area: &Area,
        target: &Path,
        kind: Kind,
        make: impl FnOnce(&Path) -> Result<(), E>,
    ) -> Result<(), E> {
        if target.exists() {
            return Err(ContainerError::Taken { path: target.display().to_string() }.into());
        }
        let root = area.scratch("scratch");
        let tree = root.join(tree_name(target));
        let made = std::fs::create_dir_all(&tree).map_err(|error| ContainerError::io(&tree, error).into());
        let packed = made.and_then(|()| make(&tree)).and_then(|()| {
            if let Some(parent) = target.parent().filter(|parent| !parent.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|error| ContainerError::io(parent, error))?;
            }
            Ok(pack(&tree, target, kind)?)
        });
        let _ = std::fs::remove_dir_all(&root);
        packed
    }

    /// The working folder: where the session opens the document.
    pub fn folder(&self) -> &Path {
        &self.tree
    }

    /// The file, as a full path.
    pub fn file(&self) -> &Path {
        &self.source
    }

    /// What the file holds.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// How the file stands, as a report of a problem says it: its size, its lock, whether
    /// someone else changed it, whether the working folder holds unsaved work.
    pub fn state(&self) -> String {
        let now = Stamp::of(&self.source);
        let file = match &now {
            None => "the file is gone".to_string(),
            Some(stamp) if now == self.note.opened => format!("{} bytes, as it was read or written here", stamp.len),
            Some(stamp) => format!("{} bytes, changed by someone else", stamp.len),
        };
        let lock = match (self.viewing, &self.lock) {
            (true, _) => "opened to look at",
            (false, Some(_)) => "locked by this program",
            (false, None) => "not locked",
        };
        format!("{file}; {lock}; unsaved work: {}", if self.is_unsaved() { "yes" } else { "no" })
    }

    /// Packs the working folder over the file, unless someone else changed the file since
    /// it was read or written here.
    ///
    /// # Errors
    ///
    /// [`ContainerError::Changed`] when someone else wrote the file (nothing is written),
    /// [`ContainerError::ReadOnly`] for a file opened to look at, [`ContainerError::Io`]
    /// when the disk refuses; the file is then as it was.
    pub fn save(&mut self) -> Result<(), ContainerError> {
        // A file that is gone is written again: the person moved or deleted it on purpose,
        // or the synchroniser has not brought it back yet. Neither is someone's work.
        let now = Stamp::of(&self.source);
        if now.is_some() && now != self.note.opened {
            log::warn!("not saved: someone else changed the file ({:?}, now {now:?})", self.note.opened);
            return Err(ContainerError::Changed { path: self.source.display().to_string() });
        }
        self.save_over()
    }

    /// Packs the working folder over the file whatever happened to the file.
    ///
    /// # Errors
    ///
    /// As [`Working::save`], without [`ContainerError::Changed`].
    pub fn save_over(&mut self) -> Result<(), ContainerError> {
        if self.viewing {
            return Err(ContainerError::ReadOnly { path: self.source.display().to_string() });
        }
        self.pack_with(|| ())
    }

    /// Packs the folder over the file and notes what the file holds now. `meanwhile` runs
    /// while the file is written: the tests change the folder there.
    fn pack_with(&mut self, meanwhile: impl FnOnce()) -> Result<(), ContainerError> {
        // The folder is looked at before it is packed, not after: what the session writes
        // in it meanwhile may not be in the file, and must count as unsaved. The other way
        // round, closing would remove a folder that holds the only copy of that work.
        let before = Note::of(&self.source, &self.tree)?;
        crate::zipped::pack_through(&self.tree, &self.source, self.kind, |file| {
            meanwhile();
            file
        })?;
        self.note = Note { tree: self.note.tree.clone(), opened: Stamp::of(&self.source), ..before };
        write_note(&self.root, &self.note)
    }

    /// Whether the working folder holds something the file does not: the person has
    /// work not saved in the file.
    pub fn is_unsaved(&self) -> bool {
        !self.viewing && unsaved(&self.tree, &self.note).unwrap_or(true)
    }

    /// Ends the work on the file, once its session is closed: the working folder is
    /// removed when it holds nothing the file does not, and kept when it does.
    pub fn finish(&mut self) -> Finished {
        if !self.viewing && self.is_unsaved() {
            log::info!("closed; the working folder {} is kept: it holds unsaved work", self.root.display());
            return Finished::Kept;
        }
        // A folder cannot be removed on Windows while its lock file is open.
        self.lock = None;
        let removed = std::fs::remove_dir_all(&self.root);
        log::debug!("closed; working folder removed: {removed:?}");
        // Whatever happens next to this value, saving it again would write a folder that
        // is gone: the file stays as it was.
        self.viewing = true;
        Finished::Removed
    }
}

impl Drop for Working {
    /// A private copy goes with its owner; a working folder stays unless [`Working::finish`]
    /// removed it (a crash is a drop that did not finish).
    fn drop(&mut self) {
        if self.viewing {
            self.lock = None;
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

impl Note {
    /// The note for a file and its working folder as they are now.
    fn of(source: &Path, tree: &Path) -> Result<Note, ContainerError> {
        Ok(Note {
            source: source.display().to_string(),
            tree: String::new(),
            opened: Stamp::of(source),
            quick: quick_stamp(tree)?,
            content: content_stamp(tree)?,
        })
    }
}

/// The name of the working folder inside the folder of a file: the name of the file without
/// its ending, so that what shows the person a name (a window title made from the folder)
/// shows theirs. A name that would meet the lock file or the note gets a dash.
fn tree_name(file: &Path) -> String {
    let stem = file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || stem == LOCK_FILE || stem == NOTE_FILE {
        format!("{stem}-")
    } else {
        stem
    }
}

/// Locks the file of a folder of the area.
fn lock(root: &Path, source: &Path) -> Result<File, ContainerError> {
    let path = root.join(LOCK_FILE);
    let file = File::options().create(true).write(true).truncate(false).open(&path);
    let file = file.map_err(|error| ContainerError::io(&path, error))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            log::warn!("refused: another program holds the lock {}", path.display());
            Err(ContainerError::Busy { path: source.display().to_string() })
        }
        // A file system that cannot lock (some network shares): the work goes on without.
        Err(std::fs::TryLockError::Error(error)) if error.kind() == std::io::ErrorKind::Unsupported => {
            log::warn!("the disk cannot lock {}: the file is opened without a lock", path.display());
            Ok(file)
        }
        Err(std::fs::TryLockError::Error(error)) => Err(ContainerError::io(&path, error)),
    }
}

/// Makes the working folder: keeps the one a crash left when it holds unsaved work, and
/// unpacks the file otherwise. Gives the note of the folder it ends with.
fn start(root: &Path, tree: &Path, source: &Path) -> Result<Note, ContainerError> {
    if let Some(note) = read_note(root) {
        if tree.is_dir() && unsaved(tree, &note)? {
            log::info!("the working folder {} of an earlier run holds unsaved work: kept", tree.display());
            return Ok(note);
        }
    }
    // The note goes first: a crash while unpacking leaves a folder with no note, which
    // nobody mistakes for a working folder.
    let _ = std::fs::remove_file(root.join(NOTE_FILE));
    if tree.exists() {
        std::fs::remove_dir_all(tree).map_err(|error| ContainerError::io(tree, error))?;
    }
    unpack(source, tree)?;
    let note = Note::of(source, tree)?;
    let note =
        Note { tree: tree.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(), ..note };
    write_note(root, &note)?;
    Ok(note)
}

/// Writes the note, never leaving half of it.
fn write_note(root: &Path, note: &Note) -> Result<(), ContainerError> {
    let (path, beside) = (root.join(NOTE_FILE), root.join("work.json.new"));
    let text = serde_json::to_vec_pretty(note).unwrap_or_default();
    std::fs::write(&beside, text).map_err(|error| ContainerError::io(&beside, error))?;
    std::fs::rename(&beside, &path).map_err(|error| ContainerError::io(&path, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_written_while_the_file_is_being_packed_counts_as_unsaved() {
        let home = tempfile::tempdir().expect("a folder");
        let area = Area::at(&home.path().join("open"));
        let file = home.path().join("paper.dkw");
        let text = |folder: &Path| folder.join("document.md");
        Working::create(&area, &file, Kind::Document, |folder| -> Result<(), ContainerError> {
            std::fs::write(text(folder), "One.\n").map_err(|error| ContainerError::io(folder, error))
        })
        .expect("made");
        let mut open = Working::open(&area, &file).expect("opened");
        let late = text(open.folder()).with_file_name("notations.toml");
        open.pack_with(|| std::fs::write(&late, "late = 1\n").expect("written")).expect("saved");
        // The list of files was made before: the file does not hold the late one.
        assert!(open.is_unsaved(), "what came too late for the file is not said to be saved");
        assert_eq!(open.finish(), Finished::Kept, "and closing keeps it");
        drop(open);
        let again = Working::open(&area, &file).expect("opened again");
        assert!(again.folder().join("notations.toml").exists());
    }
}
