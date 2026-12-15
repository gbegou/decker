//! Changing the notations of the open document: the entries of `notations.toml`.
//!
//! Like a change to a `.bib` file, a change to the notations is a step of undo. The file
//! is written at once, and the step remembers what it held before and after. A rename
//! also changes the formulas and the text that use the name, in the same step.

use serde::Serialize;
use ts_rs::TS;

use decker_doc::edit::{Command, EditError};
use decker_doc::Transaction;
use decker_science::notations::{Entry, Group, Notation, NotationSet, NotationSource};
use decker_science::notations::{NotationError, NOTATIONS_FILE};

use super::{Done, OpenDocument};
use crate::folder::FolderError;
use crate::history::FileEdit;
use crate::notations::{ImportItem, NotationChange};

/// What a change of the notations did.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct NotationsChanged {
    /// The revision of the document after it, as for a command.
    pub done: Done,
    /// The name of the entry added or changed, when the change was about one.
    pub name: Option<String>,
    /// The names an import added or replaced.
    pub imported: Vec<String>,
}

/// Why the notations could not be changed. Nothing is changed then.
#[derive(Debug, thiserror::Error)]
pub enum NotationsError {
    /// The change is not acceptable to the notations.
    #[error(transparent)]
    Notation(#[from] NotationError),
    /// The file cannot be read or written.
    #[error(transparent)]
    File(#[from] FolderError),
    /// The text could not be changed along with the file.
    #[error(transparent)]
    Edit(#[from] EditError),
}

/// What a change leaves to do besides writing the file.
struct Applied {
    /// The undo menu's name for the step.
    name: &'static str,
    /// The entry concerned.
    entry: Option<String>,
    /// An entry that was renamed: the formulas and text follow.
    renamed: Option<(String, String)>,
    /// What an import added or replaced.
    imported: Vec<String>,
}

/// The entry named `name` of the set.
fn find(set: &NotationSet, name: &str) -> Result<Entry, NotationError> {
    let notation = set.notations.iter().find(|one| one.name == name).cloned().map(Entry::Notation);
    let acronym = set.acronyms.iter().find(|one| one.name == name).cloned().map(Entry::Acronym);
    notation.or(acronym).ok_or_else(|| NotationError::NoEntry(name.to_string()))
}

/// `entry` with another group.
fn grouped(entry: Entry, group: &str) -> Entry {
    match entry {
        Entry::Notation(notation) => Entry::Notation(Notation { group: group.to_string(), ..notation }),
        Entry::Acronym(mut acronym) => {
            acronym.group = group.to_string();
            Entry::Acronym(acronym)
        }
        style => style,
    }
}

/// `entry` under another name.
fn named(entry: Entry, name: &str) -> Entry {
    match entry {
        Entry::Notation(notation) => Entry::Notation(Notation { name: name.to_string(), ..notation }),
        Entry::Acronym(mut acronym) => {
            acronym.name = name.to_string();
            Entry::Acronym(acronym)
        }
        Entry::Style(mut style) => {
            style.name = name.to_string();
            Entry::Style(style)
        }
    }
}

/// Makes the change in the text of the file.
fn apply(source: &mut NotationSource, change: NotationChange) -> Result<Applied, NotationError> {
    let set = source.set()?;
    let mut applied = Applied { name: "Change a notation", entry: None, renamed: None, imported: vec![] };
    match change {
        NotationChange::Put { old, entry } => {
            let existing = old.as_deref().map(|name| find(&set, name)).transpose()?;
            let entry = entry.entry(existing.as_ref());
            applied.name = if old.is_some() { "Change a notation" } else { "Add a notation" };
            applied.entry = Some(entry.name().to_string());
            if let Some(from) = old.as_deref().filter(|from| *from != entry.name()) {
                applied.renamed = Some((from.to_string(), entry.name().to_string()));
            }
            source.put(old.as_deref(), entry)?;
        }
        NotationChange::Remove { name } => {
            applied.name = "Delete a notation";
            source.remove(&name)?;
        }
        NotationChange::Duplicate { name } => {
            applied.name = "Duplicate a notation";
            let copy = named(find(&set, &name)?, &set.free_name(&name));
            applied.entry = Some(copy.name().to_string());
            source.put(None, copy)?;
        }
        NotationChange::Move { name, before } => {
            applied.name = "Move a notation";
            applied.entry = Some(name.clone());
            source.move_entry(&name, before.as_deref())?;
        }
        NotationChange::SetGroup { name, group } => {
            applied.name = "Put a notation in a group";
            applied.entry = Some(name.clone());
            source.put(Some(&name), grouped(find(&set, &name)?, &group))?;
        }
        NotationChange::PutGroup { old, key, title } => {
            applied.name = "Change a group";
            let existing = set.groups.iter().find(|group| Some(&group.key) == old.as_ref());
            let kept = existing.map(|group| group.title.clone()).unwrap_or_default();
            source.put_group(old.as_deref(), Group { key, title: crate::notations::say(&kept, &title) })?;
        }
        NotationChange::SetLanguages { languages } => {
            applied.name = "Change the languages";
            source.set_languages(languages)?;
        }
        NotationChange::RemoveGroup { key } => {
            applied.name = "Delete a group";
            source.remove_group(&key)?;
        }
        NotationChange::Import { items } => {
            applied.name = "Import notations";
            applied.imported = import(source, items)?;
        }
    }
    Ok(applied)
}

/// Adds or replaces each item, one after the other; the names done.
fn import(source: &mut NotationSource, items: Vec<ImportItem>) -> Result<Vec<String>, NotationError> {
    let mut names = Vec::new();
    for item in items {
        let set = source.set()?;
        let old = item.replace.then(|| item.entry.name.clone());
        let existing = old.as_deref().map(|name| find(&set, name)).transpose()?;
        let entry = item.entry.entry(existing.as_ref());
        names.push(entry.name().to_string());
        source.put(old.as_deref(), entry)?;
    }
    Ok(names)
}

impl OpenDocument {
    /// Changes the notations: the file is written, the uses of a renamed entry follow, and
    /// all of it is one step of undo.
    ///
    /// # Errors
    ///
    /// [`NotationsError`]: the change is not acceptable, or the file cannot be read or
    /// written. The file and the document are then unchanged.
    pub fn change_notations(&mut self, change: NotationChange) -> Result<NotationsChanged, NotationsError> {
        let before = self.folder.read_beside(NOTATIONS_FILE)?;
        let mut source = NotationSource::parse(before.as_deref().unwrap_or(""));
        let applied = apply(&mut source, change)?;
        let after = source.text().to_string();
        let kept = before.as_deref().unwrap_or("") == after;
        if kept && applied.renamed.is_none() {
            let done = Done { revision: self.revision, caret: None };
            return Ok(NotationsChanged { done, name: applied.entry, imported: applied.imported });
        }
        self.folder.write_beside(NOTATIONS_FILE, Some(&after))?;
        let depth = self.history.depth();
        if let Some((from, to)) = &applied.renamed {
            if let Err(error) = self.run(Command::RenameNotation { from: from.clone(), to: to.clone() }, None) {
                // The file goes back as it was: the step did not happen.
                self.folder.write_beside(NOTATIONS_FILE, before.as_deref())?;
                self.history.join_since(depth, applied.name);
                return Err(error.into());
            }
        }
        let file_edit = FileEdit { name: NOTATIONS_FILE.to_string(), before, after: Some(after) };
        self.history.did_file(Transaction { name: applied.name.to_string(), operations: vec![] }, None, file_edit);
        self.history.join_since(depth, applied.name);
        self.companions.read_notations(&self.folder);
        self.seen = self.stamps();
        let done = self.changed(None);
        Ok(NotationsChanged { done, name: applied.entry, imported: applied.imported })
    }
}
