//! What an assistant proposes for a library, until the person says.
//!
//! An assistant never writes in a library. It proposes an entry, values of fields, a summary, a
//! notation; the person sees each beside what is there now and takes what they want. Between
//! the two the proposals are in a file of the person's configuration, one for each library: the
//! assistant can leave them while the library is closed, and they are found when it opens.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use decker_science::bib::is_private;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Added, OpenLibrary, Taking};
use crate::bib_entries::BibEntryEdit;
use crate::notations::{EntryEdit, NotationChange};
use crate::settings::{write_atomic, Settings};
use crate::{BibChange, BibEntryField};

/// The folder of the proposals, in that of the settings.
const FOLDER: &str = "proposals";

/// How many proposals a library can have waiting: an assistant that goes on without an answer
/// is told to stop.
const MOST: usize = 200;

/// A value proposed for a field, and what the field holds now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct FieldProposal {
    /// The name of the field.
    pub name: String,
    /// What it holds now; empty for a field the entry does not have. Filled in when the
    /// proposal is shown, since the entry may have changed.
    #[serde(default)]
    pub now: String,
    /// What is proposed.
    pub value: String,
}

/// What is proposed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ProposalKind {
    /// A new entry, or values for one there is.
    Entry {
        /// The key of the entry there is, `None` for a new one.
        key: Option<String>,
        /// The key a new entry would have, or a better one.
        new_key: Option<String>,
        /// The type of a new entry, or a better one.
        kind: Option<String>,
        /// The values, field by field.
        fields: Vec<FieldProposal>,
    },
    /// A new notation, or a change of one there is.
    Notation {
        /// The name of the notation there is, `None` for a new one.
        old: Option<String>,
        /// What it becomes.
        entry: Box<EntryEdit>,
    },
}

/// One proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryProposal {
    /// Its number, by which it is answered.
    pub id: u64,
    /// The name of the assistant's program.
    pub by: String,
    /// Why, in a sentence of the assistant's.
    pub why: String,
    /// What it is.
    pub what: ProposalKind,
}

/// The person's answer to a proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ProposalAnswer {
    /// Nothing of it.
    Dismiss,
    /// These fields of an entry, as the person left them; the type and the key when wanted.
    Fields {
        /// The type, when it is taken.
        kind: Option<String>,
        /// The key, when it is taken.
        key: Option<String>,
        /// The fields that are taken, with the values as the person left them.
        fields: Vec<BibEntryField>,
    },
    /// A notation, as the person left it.
    Notation(Box<EntryEdit>),
}

/// The proposals for one library.
#[derive(Debug, Clone)]
pub struct Proposals {
    /// The file they are in; `None` on a computer without a settings folder.
    file: Option<PathBuf>,
}

/// The name of the file for a library: a number made from its path (FNV-1a), the same for every
/// program and every version.
fn name_for(library: &Path) -> String {
    let text = library.to_string_lossy();
    let hash = text
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{hash:016x}.json")
}

impl Proposals {
    /// The proposals for the library at a path.
    #[must_use]
    pub fn of(settings: &Settings, library: &Path) -> Proposals {
        let full = crate::full_path(library);
        Proposals { file: settings.folder().map(|folder| folder.join(FOLDER).join(name_for(&full))) }
    }

    /// When the file was last written, and its length.
    pub fn stamp(&self) -> Option<(SystemTime, u64)> {
        let metadata = std::fs::metadata(self.file.as_deref()?).ok()?;
        Some((metadata.modified().ok()?, metadata.len()))
    }

    /// The proposals that wait.
    #[must_use]
    pub fn list(&self) -> Vec<LibraryProposal> {
        let text = self.file.as_ref().and_then(|file| std::fs::read_to_string(file).ok());
        text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    /// Writes the list; an empty one removes the file.
    fn write(&self, list: &[LibraryProposal]) -> Result<(), String> {
        let file = self.file.as_ref().ok_or(
            "Could not save the proposal: decker has no settings folder on this \
         computer.",
        )?;
        if list.is_empty() {
            return match std::fs::remove_file(file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(decker_disk::not_saved(file, &error)),
                _ => Ok(()),
            };
        }
        let text = serde_json::to_string_pretty(list).map_err(|error| error.to_string())?;
        write_atomic(file, &text).map_err(|error| error.to_string())
    }

    /// Adds a proposal and gives its number. One about the same entry by the same assistant is
    /// joined with it: the later value of a field wins.
    ///
    /// # Errors
    ///
    /// A sentence when too many wait, or the file cannot be written.
    pub fn add(&self, by: &str, why: &str, what: ProposalKind) -> Result<u64, String> {
        let mut list = self.list();
        if let Some(same) = list.iter_mut().find(|one| one.by == by && joins(&one.what, &what)) {
            join(&mut same.what, what);
            if !why.trim().is_empty() {
                same.why = why.trim().to_string();
            }
            let id = same.id;
            self.write(&list)?;
            return Ok(id);
        }
        if list.len() >= MOST {
            return Err(format!("{MOST} proposals wait for an answer already. Ask the person to look at them first."));
        }
        let id = list.iter().map(|one| one.id).max().unwrap_or(0) + 1;
        list.push(LibraryProposal { id, by: by.to_string(), why: why.trim().to_string(), what });
        self.write(&list)?;
        Ok(id)
    }

    /// Takes a proposal out of the list.
    fn remove(&self, id: u64) -> Result<(), String> {
        let mut list = self.list();
        list.retain(|one| one.id != id);
        self.write(&list)
    }
}

/// Whether two proposals are about the same entry there is.
fn joins(one: &ProposalKind, other: &ProposalKind) -> bool {
    match (one, other) {
        (ProposalKind::Entry { key: Some(a), .. }, ProposalKind::Entry { key: Some(b), .. }) => a == b,
        (ProposalKind::Notation { old: Some(a), .. }, ProposalKind::Notation { old: Some(b), .. }) => a == b,
        _ => false,
    }
}

/// Adds what a later proposal says to an earlier one.
fn join(earlier: &mut ProposalKind, later: ProposalKind) {
    match (earlier, later) {
        (
            ProposalKind::Entry { new_key, kind, fields, .. },
            ProposalKind::Entry { new_key: later_key, kind: later_kind, fields: later_fields, .. },
        ) => {
            *new_key = later_key.or(new_key.take());
            *kind = later_kind.or(kind.take());
            for field in later_fields {
                match fields.iter_mut().find(|one| one.name == field.name) {
                    Some(same) => *same = field,
                    None => fields.push(field),
                }
            }
        }
        (earlier, later) => *earlier = later,
    }
}

impl OpenLibrary {
    /// The proposals that wait, with what each field holds now. A proposal for an entry that is
    /// gone is left out.
    #[must_use]
    pub fn proposals(&self, settings: &Settings) -> Vec<LibraryProposal> {
        let mut list = Proposals::of(settings, &self.path).list();
        list.retain_mut(|proposal| match &mut proposal.what {
            ProposalKind::Entry { key: Some(key), fields, .. } => {
                let Some(entry) = self.bibliography().and_then(|source| source.entry(key)) else { return false };
                for field in fields.iter_mut() {
                    field.now = entry.get(&field.name).unwrap_or("").to_string();
                }
                true
            }
            ProposalKind::Entry { key: None, .. } => self.bibliography().is_some(),
            ProposalKind::Notation { .. } => self.notation_source().is_some(),
        });
        list
    }

    /// Does what the person said about a proposal, which is then gone. Gives the
    /// entry changed.
    ///
    /// # Errors
    ///
    /// A sentence when there is no such proposal or the library cannot be changed; the proposal
    /// then stays.
    pub fn answer(&mut self, settings: &Settings, id: u64, answer: ProposalAnswer) -> Result<Option<Added>, String> {
        let proposals = Proposals::of(settings, &self.path);
        let proposal = proposals.list().into_iter().find(|one| one.id == id).ok_or(
            "This proposal no longer \
         exists.",
        )?;
        let done = match (proposal.what, answer) {
            (_, ProposalAnswer::Dismiss) => None,
            (ProposalKind::Entry { key: old, .. }, ProposalAnswer::Fields { kind, key, fields }) => {
                Some(self.take_fields(old.as_deref(), kind, key, fields)?)
            }
            (ProposalKind::Notation { old, .. }, ProposalAnswer::Notation(entry)) => {
                let name = self.change_notations(NotationChange::Put { old, entry, was: None })?.name;
                name.map(|key| Added { key, how: Taking::Joined, taken: None, identified: true })
            }
            _ => return Err("This answer does not match the proposal.".to_string()),
        };
        proposals.remove(id)?;
        Ok(done)
    }

    /// Writes some fields of an entry, or a new entry with them: what is taken of a proposal or
    /// of a record looked up. The other fields stay. A file among them is stored in the person's folder,
    /// when they keep one.
    ///
    /// # Errors
    ///
    /// A sentence when there is no such entry or the library cannot be changed.
    pub fn take_fields(
        &mut self,
        old: Option<&str>,
        kind: Option<String>,
        key: Option<String>,
        fields: Vec<BibEntryField>,
    ) -> Result<Added, String> {
        self.look();
        let rule = self.keys();
        let source = self.bibliography().ok_or("This library holds notations, not entries.")?;
        let had = match old {
            Some(old) => source.entry(old).cloned().ok_or_else(|| format!("There is no entry with the key {old}."))?,
            None => decker_science::bib::BibEntry { kind: "misc".to_string(), ..Default::default() },
        };
        let mut entry = had.clone();
        if let Some(kind) = kind {
            entry.kind = kind;
        }
        for field in fields {
            // A summary goes where the entry has its summary.
            let name = if field.name == "comment" { entry.summary_field() } else { field.name.as_str() };
            debug_assert!(field.name != "comment" || is_private(name));
            entry.set(name, &field.value);
            if let Some(set) = entry.fields.iter_mut().find(|one| one.name == name) {
                set.raw = field.raw;
            }
        }
        let mut taken = None;
        match (key, old) {
            (Some(key), Some(_)) => entry.key = key,
            (None, Some(_)) => {}
            // A key somebody proposed may be another entry's by now, like one the pattern gives.
            (wanted, None) => {
                let base = wanted.unwrap_or_else(|| rule.key_of(&entry));
                entry.key = source.free_key(&rule, &base, &entry);
                taken = (entry.key != base).then_some(base);
            }
        }
        // After the key is known: the name of a file may be made of it.
        let moved = self.store_new(&mut entry, &had)?;
        let key = entry.key.clone();
        let entry = BibEntryEdit::of(&entry);
        self.change_with(BibChange::Put { old: old.map(str::to_string), entry }, moved)?;
        let how = if old.is_none() { Taking::New } else { Taking::Joined };
        Ok(Added { key, how, taken, identified: true })
    }
}
