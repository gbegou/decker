//! What the others changed beside the text, and what of theirs was received here and not sent back yet.
//!
//! This only reads the history. Whoever holds the document decides what becomes of each file, and writes it.

use std::collections::BTreeSet;
use std::path::Path;

use git2::{IndexEntry, IndexTime, MergeFileOptions, Oid, Tree};

use crate::{HistoryError, Incoming, VersionId, Versions};

/// A file the others added, changed or deleted since the version both sides have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheirFile {
    /// Its name in the folder, with `/` between the names of folders.
    pub name: String,
    /// What it held in the version both sides have; `None` when it was not there.
    pub base: Option<Vec<u8>>,
    /// What it holds in theirs; `None` when they deleted it.
    pub theirs: Option<Vec<u8>>,
    /// For a text both sides changed: the lines of both, as git joins them. `None` when we did not change it, or
    /// when both changed the same lines.
    pub joined: Option<Vec<u8>>,
}

/// A version made by receiving, and the two it was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedVersion {
    /// The version that has the work of both.
    pub version: VersionId,
    /// What we had before.
    pub ours: VersionId,
    /// What they had sent.
    pub theirs: VersionId,
}

/// The id of the content of a file in a tree; `None` when the tree has no such file.
fn id_in(tree: &Tree, path: &Path) -> Option<Oid> {
    tree.get_path(path).ok().map(|entry| entry.id())
}

/// Whether a file is a text whose lines can be merged, by its content.
fn is_text(content: &[u8]) -> bool {
    !content.contains(&0) && std::str::from_utf8(content).is_ok()
}

impl Versions {
    /// The files the others changed, added or deleted since the version both sides have, except those in `texts`:
    /// the document and its chapters, which are merged as one text. Nothing is written.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when a version cannot be read.
    pub fn their_files(&self, incoming: &Incoming, texts: &BTreeSet<String>) -> Result<Vec<TheirFile>, HistoryError> {
        let base = self.commit(&incoming.common)?.tree()?;
        let theirs = self.commit(&incoming.version.id)?.tree()?;
        let ours = self.repository.find_commit(self.latest()?)?.tree()?;
        let mut files = Vec::new();
        // What changed between the common version and theirs, file by file.
        let changes = self.repository.diff_tree_to_tree(Some(&base), Some(&theirs), None)?;
        for change in changes.deltas() {
            let Some(path) = change.new_file().path().or(change.old_file().path()) else { continue };
            let name = path.to_string_lossy().replace('\\', "/");
            if texts.contains(&name) {
                continue;
            }
            // A co-author's program may name anything: `../notes`, or the settings of git itself.
            if self.place_of(path).is_none() {
                log::warn!("a file of the co-authors has a name that leads out of the folder: left out");
                continue;
            }
            let content = |tree: &Tree| -> Result<Option<Vec<u8>>, HistoryError> {
                let Some(id) = id_in(tree, path) else { return Ok(None) };
                Ok(self.repository.find_blob(id).ok().map(|blob| blob.content().to_vec()))
            };
            let ids = (id_in(&base, path), id_in(&ours, path), id_in(&theirs, path));
            let joined = match ids {
                (Some(base), Some(ours), Some(theirs)) if ours != base => self.joined(base, ours, theirs)?,
                _ => None,
            };
            files.push(TheirFile { name, base: content(&base)?, theirs: content(&theirs)?, joined });
        }
        Ok(files)
    }

    /// The lines of two changed copies of a text, as git joins them; `None` for a file that is no text, or where
    /// both changed the same lines.
    fn joined(&self, base: Oid, ours: Oid, theirs: Oid) -> Result<Option<Vec<u8>>, HistoryError> {
        for id in [base, ours, theirs] {
            if !self.repository.find_blob(id).is_ok_and(|blob| is_text(blob.content())) {
                return Ok(None);
            }
        }
        // Only the content counts here: the rest of an entry of git's index says where a file is on the disk.
        let entry = |id: Oid| IndexEntry {
            ctime: IndexTime::new(0, 0),
            mtime: IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o100_644,
            uid: 0,
            gid: 0,
            file_size: 0,
            id,
            flags: 0,
            flags_extended: 0,
            path: b"file".to_vec(),
        };
        let mut options = MergeFileOptions::new();
        let merged =
            self.repository.merge_file_from_index(&entry(base), &entry(ours), &entry(theirs), Some(&mut options))?;
        Ok(merged.is_automergeable().then(|| merged.content().to_vec()))
    }

    /// The versions made by receiving that the shared place does not have, the latest first.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NothingYet`] before our first version; [`HistoryError::Git`] when the history cannot be read.
    pub fn received_since_sent(&self) -> Result<Vec<ReceivedVersion>, HistoryError> {
        let mut walk = self.repository.revwalk()?;
        walk.push(self.latest()?)?;
        if let Some(theirs) = self.their_latest()? {
            walk.hide(theirs)?;
        }
        let mut found = Vec::new();
        for id in walk {
            let commit = self.repository.find_commit(id?)?;
            if let (Ok(ours), Ok(theirs)) = (commit.parent_id(0), commit.parent_id(1)) {
                let of = |id: Oid| VersionId(id.to_string());
                found.push(ReceivedVersion { version: of(commit.id()), ours: of(ours), theirs: of(theirs) });
            }
        }
        Ok(found)
    }
}
