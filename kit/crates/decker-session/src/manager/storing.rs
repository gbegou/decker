//! Keeping the attached files in one folder, under names made by a pattern: the option "Keep attached
//! files in a folder".
//!
//! Without the option decker leaves every file where it is. With it, a file that is dropped or attached
//! is copied in the folder (or moved there, for who prefers one copy) under the name the pattern gives
//! ([`FileRule`]). Three rules hold always:
//!
//! - a file is never written over, and never deleted: a name that is taken by another file gets `-2`;
//! - the same bytes are not stored twice under one name;
//! - the library is written after the files. When it cannot be, the files go back.
//!
//! A file that was moved is moved back by Undo. One that was copied stays: it harms nobody, and the
//! original is still where it was.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use decker_science::bib::{file_name_by, folders_by, AttachedFile, BibEntry, FILE_PATTERNS};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::files::same_bytes;
use super::{OpenLibrary, Taking};
use crate::BibChange;

/// How a person keeps the files of their entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FileRule {
    /// Whether attached files are stored in the folder. Without it they stay where they are.
    pub kept: bool,
    /// The folder: a full path, or one from the folder of the library.
    pub folder: String,
    /// The pattern of the names, without the ending: `[key]`.
    pub name: String,
    /// The pattern of the folders inside the folder, such as `[year]`; empty for none.
    pub subfolder: String,
    /// Whether a file is moved there; else it is copied, and the original stays.
    pub moves: bool,
}

impl Default for FileRule {
    fn default() -> FileRule {
        FileRule {
            kept: false,
            folder: "papers".to_string(),
            name: FILE_PATTERNS[0].to_string(),
            subfolder: String::new(),
            moves: false,
        }
    }
}

/// What is done with the files entries have already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Filing {
    /// Those that are elsewhere are stored in the folder.
    Store,
    /// Those in the folder get the name the pattern gives now.
    Rename,
}

/// What would be done with the files of some entries, before it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FilePlan {
    /// The path of each file as it is written now, and as it would be.
    pub moves: Vec<(String, String)>,
    /// How many files are not where their entry says, and would be left.
    pub missing: usize,
}

/// What was done with the files of some entries.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FilesFiled {
    /// How many files have another place now.
    pub count: usize,
    /// Why some have not, a sentence each.
    pub failed: Vec<String>,
}

/// A file that has another place now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Moved {
    /// Where it was.
    pub from: PathBuf,
    /// Where it is.
    pub to: PathBuf,
    /// Whether it left the first place; else both have it.
    pub left: bool,
}

/// A file on its way to its place in the folder.
struct Going {
    /// Where it is.
    from: PathBuf,
    /// Where it goes.
    to: PathBuf,
    /// Whether the folder has these bytes there already.
    there: bool,
}

/// Puts a file in a place that must be free. With `leaves` it is not in the first place any more; when
/// that cannot be done nothing changes.
pub(super) fn put(from: &Path, to: &Path, leaves: bool) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let gone = || {
        std::fs::remove_file(from).inspect_err(|_| {
            // The file cannot leave its place: the new one goes, so that there is one file still.
            let _ = std::fs::remove_file(to);
        })
    };
    // A second name for the same file, on the same disk: at once, and refused when the name is taken.
    // A renaming would write over a file that came in the meantime.
    let is_link = std::fs::symlink_metadata(from)?.file_type().is_symlink();
    if leaves && !is_link && std::fs::hard_link(from, to).is_ok() {
        return gone();
    }
    let mut source = std::fs::File::open(from)?;
    let mut target = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let copied = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    drop((source, target));
    if let Err(error) = copied {
        // Half a file is worse than none.
        let _ = std::fs::remove_file(to);
        return Err(error);
    }
    if leaves {
        gone()
    } else {
        Ok(())
    }
}

/// Puts files back where they were, the last one first: what they were moved for could not be done.
pub(super) fn put_back(moved: &[Moved]) {
    for one in moved.iter().rev() {
        if !one.left {
            // The copy was made a moment ago, by decker, and nothing names it.
            let _ = std::fs::remove_file(&one.to);
        } else if let Err(error) = put(&one.to, &one.from, true) {
            log::warn!("a file could not go back to its place: {error}");
        }
    }
}

impl OpenLibrary {
    /// The folder of the attached files.
    pub(super) fn kept_in(&self) -> PathBuf {
        let folder = self.settings.file_rule().folder;
        self.folder().join(folder.trim())
    }

    /// The place the pattern gives a file of an entry. `claimed` are places other files go to.
    /// `alike` says whether a file there with the same bytes will do.
    fn going(&self, rule: &FileRule, entry: &BibEntry, from: &Path, claimed: &BTreeSet<PathBuf>, alike: bool) -> Going {
        let mut folder = self.kept_in();
        folder.extend(folders_by(&rule.subfolder, entry));
        let stem = file_name_by(&rule.name, entry);
        let ending = from.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
        let full = crate::full_path(from);
        let mut rank = 1;
        loop {
            let to = match rank {
                1 => folder.join(format!("{stem}{ending}")),
                _ => folder.join(format!("{stem}-{rank}{ending}")),
            };
            let there = crate::full_path(&to) == full || (alike && same_bytes(&to, from));
            // `symlink_metadata`: a broken link has the name too.
            if there || (!claimed.contains(&to) && std::fs::symlink_metadata(&to).is_err()) {
                return Going { from: from.to_path_buf(), to, there };
            }
            rank += 1;
        }
    }

    /// Whether a file is in the folder of the attached files.
    fn is_kept(&self, file: &Path) -> bool {
        crate::full_path(file).starts_with(crate::full_path(&self.kept_in()))
    }

    /// Stores a file of an entry when the person keeps their files so: gives its path, and what was
    /// done for it.
    pub(super) fn stored(&self, entry: &BibEntry, file: &Path) -> Result<(PathBuf, Option<Moved>), String> {
        let rule = self.settings.file_rule();
        // One that is in the folder already was put there by the person: its name is theirs until they
        // choose "Rename files".
        if !rule.kept || self.is_kept(file) {
            return Ok((file.to_path_buf(), None));
        }
        let going = self.going(&rule, &self.spelled_out(entry), file, &BTreeSet::new(), true);
        if going.there {
            return Ok((going.to, None));
        }
        put(&going.from, &going.to, rule.moves).map_err(|error| decker_disk::not_saved(&going.to, &error))?;
        let moved = Moved { from: crate::full_path(file), to: going.to.clone(), left: rule.moves };
        Ok((going.to, Some(moved)))
    }

    /// Stores the files an entry has and `had` has not, as [`OpenLibrary::stored`] does, and has the entry
    /// name their new places. Gives what was done, to be undone with the change.
    pub(super) fn store_new(&self, entry: &mut BibEntry, had: &BibEntry) -> Result<Vec<Moved>, String> {
        let mut moved = Vec::new();
        for file in entry.files() {
            if had.has_file(&file.path) {
                continue;
            }
            let place = self.place_of(&file.path);
            // A path of another computer, or an address: it stays as it is written.
            if !place.is_file() {
                continue;
            }
            let (to, done) = self.stored(entry, &place).inspect_err(|_| put_back(&moved))?;
            moved.extend(done);
            let path = self.written(&to);
            if path == file.path {
                continue;
            }
            if entry.has_file(&path) {
                entry.detach(&file.path);
            } else {
                entry.change_file(&file.path, &AttachedFile { path, ..file.clone() });
            }
        }
        Ok(moved)
    }

    /// An entry with the abbreviations of the library written out: `jfm` is no name for a folder.
    fn spelled_out(&self, entry: &BibEntry) -> BibEntry {
        self.bibliography().map_or_else(|| entry.clone(), |source| source.written_out(entry))
    }

    /// Attaches a file to an entry, any file. Says whether the entry had it already: the same bytes are
    /// not attached twice.
    ///
    /// # Errors
    ///
    /// A sentence when the file is not there or cannot be stored, or the library cannot be written. The
    /// entry is then as it was.
    pub fn attach(&mut self, key: &str, file: &Path) -> Result<Taking, String> {
        if !file.is_file() {
            return Err(format!("There is no file {}.", file.display()));
        }
        self.look();
        let entry = self.entry_of(key)?.clone();
        if entry.files().iter().any(|one| same_bytes(&self.place_of(&one.path), file)) {
            return Ok(Taking::Same);
        }
        let (place, moved) = self.stored(&entry, file)?;
        let file = AttachedFile::at(&self.written(&place));
        self.change_with(BibChange::Attach { key: key.to_string(), file }, moved.into_iter().collect())?;
        Ok(Taking::Joined)
    }

    /// The files of some entries that would have another place, each once: where it is, how the library
    /// writes it, where it would go. And how many are missing.
    fn filed(&self, keys: &[String], what: Filing) -> Result<(Vec<(String, Going)>, usize), String> {
        let rule = self.settings.file_rule();
        let source = self.bibliography().ok_or("This library holds notations, not entries.")?;
        let (mut found, mut seen, mut claimed) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
        let mut missing = 0;
        for entry in source.entries().filter(|entry| keys.contains(&entry.key)) {
            for file in entry.files() {
                let place = self.place_of(&file.path);
                if !place.is_file() {
                    // An address is no file, and is not missing.
                    missing += usize::from(!file.path.contains("://"));
                    continue;
                }
                let wanted = self.is_kept(&place) == (what == Filing::Rename);
                // Two entries may have the same file: the first one names it.
                if !wanted || !seen.insert(place.clone()) {
                    continue;
                }
                let going = self.going(&rule, &source.written_out(entry), &place, &claimed, what == Filing::Store);
                if crate::full_path(&going.to) != crate::full_path(&place) {
                    claimed.insert(going.to.clone());
                    found.push((file.path, going));
                }
            }
        }
        Ok((found, missing))
    }

    /// What storing or renaming the files of some entries would do.
    ///
    /// # Errors
    ///
    /// A sentence when the library holds no entries.
    pub fn file_plan(&self, keys: &[String], what: Filing) -> Result<FilePlan, String> {
        let (going, missing) = self.filed(keys, what)?;
        Ok(FilePlan { moves: going.iter().map(|(from, one)| (from.clone(), self.written(&one.to))).collect(), missing })
    }

    /// Stores the files of some entries in the folder, or gives those in it the name of the pattern, as
    /// one step of undo. A file that cannot be moved stays, and the others go on.
    ///
    /// # Errors
    ///
    /// A sentence when the library cannot be written. The files are then where they were.
    pub fn file_away(&mut self, keys: &[String], what: Filing) -> Result<FilesFiled, String> {
        self.look();
        // Under a new name in the folder there is one file, whatever the option says of new ones.
        let leaves = what == Filing::Rename || self.settings.file_rule().moves;
        let mut filed = FilesFiled::default();
        let (mut done, mut moved) = (Vec::new(), Vec::new());
        for (_, going) in self.filed(keys, what)?.0 {
            if !going.there {
                if let Err(error) = put(&going.from, &going.to, leaves) {
                    filed.failed.push(decker_disk::not_saved(&going.to, &error));
                    continue;
                }
                moved.push(Moved { from: going.from.clone(), to: going.to.clone(), left: leaves });
            }
            done.push((going.from, self.written(&going.to)));
        }
        filed.count = done.len();
        if done.is_empty() {
            return Ok(filed);
        }
        // Every entry that has the file, chosen or not: a moved file is nowhere else.
        let source = self.bibliography().ok_or("This library holds notations, not entries.")?;
        let mut files = Vec::new();
        for entry in source.entries() {
            for file in entry.files() {
                let place = self.place_before(&file.path, &moved);
                if let Some((_, to)) = done.iter().find(|(from, _)| *from == place) {
                    files.push((entry.key.clone(), file.path, to.clone()));
                }
            }
        }
        self.change_with(BibChange::MoveFiles { files, stored: what == Filing::Store }, moved)?;
        Ok(filed)
    }

    /// Where a file named in an entry was before some files were moved: [`OpenLibrary::place_of`] looks
    /// at the disk, which they have left.
    fn place_before(&self, written: &str, moved: &[Moved]) -> PathBuf {
        let kept = self.kept_in().join(written);
        let was = moved.iter().find(|one| one.from == kept);
        was.map_or_else(|| self.place_of(written), |one| one.from.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_never_put_over_another() {
        let place = tempfile::tempdir().expect("a folder");
        let at = |name: &str| place.path().join(name);
        std::fs::write(at("a"), "one").expect("written");
        std::fs::write(at("b"), "two").expect("written");
        for leaves in [false, true] {
            assert!(put(&at("a"), &at("b"), leaves).is_err());
            assert_eq!(std::fs::read_to_string(at("b")).expect("read"), "two");
            assert!(at("a").is_file());
        }
        put(&at("a"), &at("in").join("c"), false).expect("copied");
        assert!(at("a").is_file() && same_bytes(&at("a"), &at("in").join("c")));
        put(&at("a"), &at("in").join("d"), true).expect("moved");
        assert!(!at("a").exists() && at("in").join("d").is_file());
    }
}
