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
//!   offers the recovery copy as it always has. A file that was renamed or moved meanwhile
//!   is known by what it holds (`earlier.rs`).
//! - **A lock.** While a file is open, its working folder's lock file is locked with the
//!   system's file locks, which a crash releases by itself. A second opening of the same
//!   file, from this program or another, is refused instead of making two copies that
//!   would overwrite each other.
//! - **A file changed by someone else is not overwritten.** The size and date of the file
//!   are noted when it is read and when it is written, and the list of what is in it, with the
//!   checksum of each file: a clock goes by steps, and two versions may have the same size. If they
//!   are not the same at the next save, someone else wrote it (a synchronized folder, a co-author): [`Working::save`]
//!   says [`ContainerError::Changed`] and the person chooses what to do. A person who says
//!   "replace it" uses [`Working::save_over`]; one who wants theirs, [`Working::reread`].
//!
//! What is promised to a person of all this is in `docs/dev/architecture/files.md`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::area::{Area, LOCK_FILE};
use crate::copy::make_folder_of;
use crate::earlier::{start, Started, FRESH, OLD};
use crate::error::ContainerError;
use crate::full_path::existing_path;
use crate::kind::Kind;
use crate::mark::Mark;
use crate::settled::Settling;
use crate::stamp::{content_stamp, quick_stamp};
use crate::zipped::{members_stamp, pack, peek, unpack};

/// The name of the note kept beside a working folder.
pub(crate) const NOTE_FILE: &str = "work.json";

/// The size and the date of a file: what tells that someone else wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    /// The size in bytes.
    len: u64,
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
    /// The quick stamp of the working folder then (see `zipped.rs`).
    pub quick: u64,
    /// The content stamp of the working folder then.
    pub content: u64,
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

/// The recovery copies of a folder and of those in it (a chapter open alone has its own beside it),
/// each with the file it is the copy of, from the folder: `.document.md.recovery`, and `.document.md.2.recovery` for one that was found by an earlier
/// opening and not answered for (see `folder.rs` of decker-session).
fn recovery_copies(tree: &Path) -> Vec<(PathBuf, PathBuf)> {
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

/// What became of a working folder when its file was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    /// Everything was saved: the working folder is gone.
    Removed,
    /// The working folder holds work that is not in the file; it stays, and the next
    /// opening of the file finds it.
    Kept,
}

/// What a save did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// The file holds the work.
    Written,
    /// The same, but there was no file under that name any more, so it was made again: the
    /// person who renamed or moved it has to know that there are two.
    MadeAgain,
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
    lock: Option<Lock>,
    /// What the working folder held when the file was last read or written.
    note: Note,
    /// Whether it was opened to look at only: no saving, and no trace left.
    viewing: bool,
    /// Whether the working folder held work of an earlier run when the file was opened.
    earlier: bool,
    /// What the working folder held when a copy of it was made elsewhere ("Save as"): that much
    /// is not lost when the folder goes.
    copied: Option<u64>,
    /// Whether the date of the file is enough to know that nobody wrote it.
    settling: Settling,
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
        let source = existing_path(file).map_err(|error| ContainerError::io(file, error))?;
        let kind = peek(&source)?;
        let root = area.folder_of(&source);
        std::fs::create_dir_all(&root).map_err(|error| ContainerError::io(&root, error))?;
        let lock = lock(&root, &source)?;
        let tree = root.join(tree_name(&source));
        let Started { note, earlier } = start(area, &root, &tree, &source)?;
        log::info!("opened {} in {}", source.display(), root.display());
        Ok(Working {
            source,
            kind,
            root,
            tree,
            lock: Some(lock),
            note,
            viewing: false,
            earlier,
            copied: None,
            settling: Settling::from(Instant::now()),
        })
    }

    /// Opens a file to look at it: a private copy, for the program that typesets it or shows
    /// it, which saves nothing and leaves nothing. It does not lock, so a file open for work
    /// elsewhere can be looked at. The copy is removed when the value is dropped.
    ///
    /// # Errors
    ///
    /// As [`Working::open`], but never [`ContainerError::Busy`].
    pub fn view(area: &Area, file: &Path) -> Result<Working, ContainerError> {
        let source = existing_path(file).map_err(|error| ContainerError::io(file, error))?;
        let kind = peek(&source)?;
        let root = area.scratch("view");
        std::fs::create_dir_all(&root).map_err(|error| ContainerError::io(&root, error))?;
        let lock = lock(&root, &source)?;
        let tree = root.join(tree_name(&source));
        let made = unpack(&source, &tree).and_then(|_| Note::of(&source, &tree));
        let note = made.inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&root);
        })?;
        Ok(Working {
            source,
            kind,
            root,
            tree,
            lock: Some(lock),
            note,
            viewing: true,
            earlier: false,
            copied: None,
            settling: Settling::from(Instant::now()),
        })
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
            make_folder_of(target)?;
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

    /// Whether the working folder held work of an earlier run, not saved in the file, when the
    /// file was opened: the person is to be asked about it.
    pub fn has_earlier_work(&self) -> bool {
        self.earlier
    }

    /// Whether the files of the working folder differ from what the file holds, recovery copies aside.
    pub fn has_changed_files(&self) -> bool {
        content_stamp(&self.tree).map_or(true, |now| now != self.note.content)
    }

    /// Whether someone else wrote the file since it was read or written here. This is asked at every
    /// look: its size and its date tell, and as long as its date is new, the list of what is in it too
    /// (`settled.rs`). A file that is gone is not a file someone wrote.
    pub fn is_changed_outside(&mut self) -> bool {
        let now = Stamp::of(&self.source);
        if now.is_none() || now != self.note.opened {
            return now.is_some();
        }
        let (source, members) = (&self.source, self.note.members);
        self.settling.is_other(Instant::now(), || holds_other(source, members))
    }

    /// What the working folder holds, as a number to give back to [`Working::kept_elsewhere`]
    /// once a copy is made. `None` when it cannot be read.
    pub fn contents(&self) -> Option<u64> {
        content_stamp(&self.tree).ok()
    }

    /// Notes that a copy of the work was made elsewhere when the folder held `contents`: closing
    /// the file then leaves it as it was last saved, and does not offer again work that has a
    /// file of its own. What is done after the copy counts as unsaved, as ever.
    pub fn kept_elsewhere(&mut self, contents: Option<u64>) {
        self.copied = contents;
    }

    /// Reads the file again in the place of what the working folder holds: the person wants the
    /// version of someone else, or drops the work of an earlier run. Recovery copies stay, for
    /// the session to offer or to remove.
    ///
    /// # Errors
    ///
    /// As [`Working::open`]: the file may be on its way (a synchronizer writes it), or gone. The
    /// working folder is then as it was.
    pub fn reread(&mut self) -> Result<(), ContainerError> {
        let (fresh, old) = (self.root.join(FRESH), self.root.join(OLD));
        let gone = |path: &Path| match std::fs::remove_dir_all(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(ContainerError::io(path, error)),
            _ => Ok(()),
        };
        gone(&fresh)?;
        gone(&old)?;
        // Before the file is read: what comes later is someone else's again.
        let (opened, members) = (Stamp::of(&self.source), members_stamp(&self.source));
        unpack(&self.source, &fresh)?;
        for (copy, _) in recovery_copies(&self.tree) {
            let to = fresh.join(&copy);
            // The chapter may be in no folder of what someone else wrote.
            to.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|error| ContainerError::io(&to, error))?;
            std::fs::copy(self.tree.join(&copy), &to).map_err(|error| ContainerError::io(&to, error))?;
        }
        let note = Note { opened, members, ..Note::of(&self.source, &fresh)? };
        let moved = |from: &Path, to: &Path| std::fs::rename(from, to).map_err(|error| ContainerError::io(from, error));
        moved(&self.tree, &old)?;
        moved(&fresh, &self.tree).inspect_err(|_| {
            let _ = std::fs::rename(&old, &self.tree);
        })?;
        self.note = Note { tree: self.note.tree.clone(), ..note };
        self.earlier = false;
        self.settling = Settling::from(Instant::now());
        let _ = std::fs::remove_dir_all(&old);
        write_note(&self.root, &self.note)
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
    pub fn save(&mut self) -> Result<Saved, ContainerError> {
        if self.is_changed_outside() || holds_other(&self.source, self.note.members) {
            let now = Stamp::of(&self.source);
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
    pub fn save_over(&mut self) -> Result<Saved, ContainerError> {
        if self.viewing {
            return Err(ContainerError::ReadOnly { path: self.source.display().to_string() });
        }
        // A file that is gone is written again: the person moved or deleted it, or the
        // synchronizer has not brought it back yet. The work is not kept waiting for it.
        let there = self.source.exists();
        self.pack_while(|| ())?;
        Ok(if there { Saved::Written } else { Saved::MadeAgain })
    }

    /// Packs the folder over the file and notes what the file holds now. `meanwhile` runs
    /// while the file is written: the tests change the folder there.
    fn pack_while(&mut self, meanwhile: impl FnOnce()) -> Result<(), ContainerError> {
        // The folder is looked at before it is packed, not after: what the session writes
        // in it meanwhile may not be in the file, and must count as unsaved. The other way
        // round, closing would remove a folder that holds the only copy of that work.
        let before = Note::of(&self.source, &self.tree)?;
        let members = crate::zipped::pack_through(&self.tree, &self.source, self.kind, &[], |file| {
            meanwhile();
            file
        })?;
        self.note = Note {
            tree: self.note.tree.clone(),
            opened: Stamp::of(&self.source),
            members,
            mark: Mark::of(&self.source),
            ..before
        };
        self.earlier = false;
        self.settling = Settling::from(Instant::now());
        write_note(&self.root, &self.note)
    }

    /// Whether the working folder holds something the file does not: the person has
    /// work not saved in the file.
    pub fn is_unsaved(&self) -> bool {
        !self.viewing && unsaved(&self.tree, &self.note).unwrap_or(true)
    }

    /// Ends the work on the file, once its session is closed: the working folder is
    /// removed when it holds nothing the file (or a copy made of it: see
    /// [`Working::kept_elsewhere`]) does not, and kept when it does.
    pub fn finish(&mut self) -> Finished {
        let elsewhere = || self.copied.is_some() && !has_recovery(&self.tree) && self.contents() == self.copied;
        if !self.viewing && self.is_unsaved() && !elsewhere() {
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

/// Whether what is in a file is not what was read or written here, whatever its size and its date say:
/// `then` is the number of its list then. The list at its end is read, not the pictures.
fn holds_other(file: &Path, then: Option<u64>) -> bool {
    matches!((members_stamp(file), then), (Some(now), Some(then)) if now != then)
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

/// The name of the working folder inside the folder of a file: the name of the file without
/// its ending, so that what shows the person a name (a window title made from the folder)
/// shows theirs. A name that would meet the lock file or the note gets a dash.
fn tree_name(file: &Path) -> String {
    let stem = file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || [LOCK_FILE, NOTE_FILE, FRESH, OLD].contains(&stem.as_str()) {
        format!("{stem}-")
    } else {
        stem
    }
}

/// The lock of a working folder, held until this value is dropped.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Lock {
    /// Dates the lock file of today, for who removes those nobody used for long.
    pub(crate) fn touch(&self) {
        // Without the date, the file goes sooner, and is made again.
        let _ = self.0.set_modified(std::time::SystemTime::now());
    }
}

impl Drop for Lock {
    /// The lock is given back, not left to the closing of the file: a program that decker is starting at
    /// this very moment (a macro) has the file open too for an instant, and the lock with it.
    fn drop(&mut self) {
        // A disk without locks refuses, and has nothing to give back.
        let _ = self.0.unlock();
    }
}

/// Locks the file of a folder of the area.
pub(crate) fn lock(root: &Path, source: &Path) -> Result<Lock, ContainerError> {
    lock_file(&root.join(LOCK_FILE), source)
}

/// Locks a file, which is made when it is not there. `source` is what is open meanwhile.
pub(crate) fn lock_file(path: &Path, source: &Path) -> Result<Lock, ContainerError> {
    let file = File::options().create(true).write(true).truncate(false).open(path);
    let file = file.map_err(|error| ContainerError::io(path, error))?;
    match file.try_lock() {
        Ok(()) => Ok(Lock(file)),
        Err(std::fs::TryLockError::WouldBlock) => {
            log::warn!("refused: another program holds the lock {}", path.display());
            Err(ContainerError::Busy { path: source.display().to_string() })
        }
        // A file system that cannot lock (some network shares): the work goes on without.
        Err(std::fs::TryLockError::Error(error)) if error.kind() == std::io::ErrorKind::Unsupported => {
            log::warn!("the disk cannot lock {}: the file is opened without a lock", path.display());
            Ok(Lock(file))
        }
        Err(std::fs::TryLockError::Error(error)) => Err(ContainerError::io(path, error)),
    }
}

/// Writes the note, never leaving half of it.
pub(crate) fn write_note(root: &Path, note: &Note) -> Result<(), ContainerError> {
    let (path, beside) = (root.join(NOTE_FILE), root.join("work.json.new"));
    let text = serde_json::to_vec_pretty(note).unwrap_or_default();
    std::fs::write(&beside, text).map_err(|error| ContainerError::io(&beside, error))?;
    std::fs::rename(&beside, &path).map_err(|error| ContainerError::io(&path, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_closed_can_be_opened_at_once_also_while_a_program_is_started() {
        let home = tempfile::tempdir().expect("a folder");
        let source = home.path().join("paper.dkw");
        let held = lock(home.path(), &source).expect("locked");
        assert!(lock(home.path(), &source).is_err());
        // What a program that is being started has until it runs: the same open file.
        let started = held.0.try_clone().expect("the same file");
        drop(held);
        assert!(lock(home.path(), &source).is_ok());
        drop(started);
    }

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
        open.pack_while(|| std::fs::write(&late, "late = 1\n").expect("written")).expect("saved");
        // The list of files was made before: the file does not hold the late one.
        assert!(open.is_unsaved(), "what came too late for the file is not said to be saved");
        assert_eq!(open.finish(), Finished::Kept, "and closing keeps it");
        drop(open);
        let again = Working::open(&area, &file).expect("opened again");
        assert!(again.folder().join("notations.toml").exists());
    }
}
