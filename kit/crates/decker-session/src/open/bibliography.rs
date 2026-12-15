//! Changing the bibliography of the open document: the works of a `.bib` file.
//!
//! A change to a `.bib` file is a step of undo like any other. The file is written at
//! once (a reference manager open beside decker would show it), and the step remembers
//! what the file held before and after, so that undo and redo write it back. A change that
//! also concerns the text (the key of a work renamed, a first file added to the title
//! block) is part of the same step.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use decker_doc::edit::{Command, EditError};
use decker_doc::Transaction;
use decker_science::bib::{BibSource, ImportReport};
use decker_science::BibError;

use super::{Done, OpenDocument};
use crate::folder::FolderError;
use crate::history::{FileEdit, Stepped};
use crate::works::WorkEdit;

/// The file a first work goes to when the document names no bibliography.
const NEW_FILE: &str = "references.bib";

/// What a window asks to be done to the works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "value")]
pub enum BibChange {
    /// Adds a work (`old` is `None`), or replaces the work of key `old`. A new key in
    /// `work` renames it, and the citations follow.
    Put {
        /// The key the work has now, when it is changed.
        old: Option<String>,
        /// What it becomes.
        work: WorkEdit,
    },
    /// Deletes a work. Citations of it stay and are reported as unknown.
    Remove {
        /// Its key.
        key: String,
    },
    /// Adds a copy of a work under a free key.
    Duplicate {
        /// The key of the work to copy.
        key: String,
    },
    /// Gives a work another key; every citation of it, and every `crossref` to it, follows.
    Rename {
        /// The key it has.
        key: String,
        /// The key it takes.
        new_key: String,
    },
    /// Adds the works of a text, BibTeX or CSL-JSON, skipping those already there.
    Import {
        /// The text of the file, or what was pasted.
        text: String,
    },
}

/// What a change of the works did.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct WorkChanged {
    /// The revision of the document after it, as for a command.
    pub done: Done,
    /// The file that was changed.
    pub file: String,
    /// The key of the work added or changed, when the change was about one.
    pub key: Option<String>,
    /// What an import did.
    pub import: Option<ImportReport>,
}

/// Why the works could not be changed. Nothing is changed then.
#[derive(Debug, thiserror::Error)]
pub enum BibliographyError {
    /// The work or the key is not acceptable.
    #[error(transparent)]
    Bib(#[from] BibError),
    /// The file cannot be read or written.
    #[error(transparent)]
    File(#[from] FolderError),
    /// The text could not be changed along with the file.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// The file is not BibTeX (a Hayagriva `.yml` file): edit it by hand.
    #[error("{0} is not a BibTeX file: decker edits only .bib files")]
    NotBibtex(String),
    /// The file is not one of the bibliography files of the document.
    #[error("{0} is not a bibliography file of this document")]
    NotListed(String),
}

/// What changing a file's text left to do besides writing it.
struct Applied {
    /// The undo menu's name for the step.
    name: &'static str,
    /// The key of the work concerned.
    key: Option<String>,
    /// A key that was renamed, and what it became: the citations follow.
    renamed: Option<(String, String)>,
    /// The report of an import.
    import: Option<ImportReport>,
}

/// Makes `change` in the text of a file.
fn apply(source: &mut BibSource, change: BibChange) -> Result<Applied, BibError> {
    let mut applied = Applied { name: "Change a work", key: None, renamed: None, import: None };
    match change {
        BibChange::Put { old, work } => {
            let entry = work.entry();
            applied.key = Some(entry.key.trim().to_string());
            applied.name = if old.is_some() { "Change a work" } else { "Add a work" };
            let mut old = old;
            // A new key is a rename: citations and crossrefs follow.
            if let Some(from) = old.as_deref().filter(|from| *from != entry.key.trim()) {
                source.rename(from, entry.key.trim())?;
                applied.renamed = Some((from.to_string(), entry.key.trim().to_string()));
                old = Some(entry.key.trim().to_string());
            }
            source.put(old.as_deref(), entry)?;
        }
        BibChange::Remove { key } => {
            applied.name = "Delete a work";
            if !source.remove(&key) {
                return Err(BibError::NoSuchKey(key));
            }
        }
        BibChange::Duplicate { key } => {
            applied.name = "Duplicate a work";
            applied.key = Some(source.duplicate(&key)?);
        }
        BibChange::Rename { key, new_key } => {
            applied.name = "Rename a work";
            if key != new_key {
                source.rename(&key, &new_key)?;
                applied.renamed = Some((key, new_key.clone()));
            }
            applied.key = Some(new_key);
        }
        BibChange::Import { text } => {
            applied.name = "Import works";
            let report = source.import(&text)?;
            applied.key = report.added.first().cloned();
            applied.import = Some(report);
        }
    }
    Ok(applied)
}

impl OpenDocument {
    /// The file a change goes to, and whether it must first be named in the title block.
    fn bibliography_target(&self, file: Option<&str>, change: &BibChange) -> Result<(String, bool), BibliographyError> {
        let listed = &self.document.meta.bibliography;
        if let Some(name) = file {
            return match listed.iter().any(|one| one == name) {
                true => Self::bibtex(name),
                false => Err(BibliographyError::NotListed(name.to_string())),
            };
        }
        // The file that holds the work a change is about.
        let key = match change {
            BibChange::Put { old, .. } => old.as_deref(),
            BibChange::Remove { key } | BibChange::Duplicate { key } | BibChange::Rename { key, .. } => {
                Some(key.as_str())
            }
            BibChange::Import { .. } => None,
        };
        let holding = key.and_then(|key| {
            let has = |bibliography: &&crate::companions::Bibliography| bibliography.file.entry(key).is_some();
            self.companions.bibliography.iter().find(has).map(|bibliography| bibliography.name.clone())
        });
        let first = || listed.iter().find(|name| !name.ends_with(".yml") && !name.ends_with(".yaml")).cloned();
        match holding.or_else(first) {
            Some(name) => Self::bibtex(&name),
            None => Ok((NEW_FILE.to_string(), true)),
        }
    }

    /// A file name that is BibTeX, with no need to name it.
    fn bibtex(name: &str) -> Result<(String, bool), BibliographyError> {
        if name.ends_with(".yml") || name.ends_with(".yaml") {
            return Err(BibliographyError::NotBibtex(name.to_string()));
        }
        Ok((name.to_string(), false))
    }

    /// Changes the works of a bibliography file (`file`, or the one the change is about,
    /// or the first, or a new `references.bib`). The file is written, the citations are
    /// renamed when a key is, and all of it is one step of undo.
    ///
    /// # Errors
    ///
    /// [`BibliographyError`]: the work is not acceptable, the file cannot be read or
    /// written. The file and the document are then unchanged.
    pub fn change_bibliography(
        &mut self,
        file: Option<&str>,
        change: BibChange,
    ) -> Result<WorkChanged, BibliographyError> {
        let (name, naming) = self.bibliography_target(file, &change)?;
        let before = self.folder.read_beside(&name)?;
        let mut source = BibSource::parse(before.as_deref().unwrap_or(""));
        let applied = apply(&mut source, change)?;
        let after = source.text();
        if before.as_deref().unwrap_or("") == after && applied.renamed.is_none() && !naming {
            let done = Done { revision: self.revision, caret: None };
            return Ok(WorkChanged { done, file: name, key: applied.key, import: applied.import });
        }
        self.folder.write_beside(&name, Some(&after))?;
        let depth = self.history.depth();
        let text = self.commands_for(&name, naming, &applied);
        if let Err(error) = text {
            // The file goes back as it was: the step did not happen.
            self.folder.write_beside(&name, before.as_deref())?;
            self.history.join_since(depth, applied.name);
            return Err(error.into());
        }
        let file_edit = FileEdit { name: name.clone(), before, after: Some(after) };
        self.history.did_file(Transaction { name: applied.name.to_string(), operations: vec![] }, None, file_edit);
        self.history.join_since(depth, applied.name);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.seen = self.stamps();
        let done = self.changed(None);
        Ok(WorkChanged { done, file: name, key: applied.key, import: applied.import })
    }

    /// The changes of the text that go with the file: the file named in the title block,
    /// the citations of a renamed key.
    fn commands_for(&mut self, name: &str, naming: bool, applied: &Applied) -> Result<(), EditError> {
        if naming {
            let mut meta = self.document.meta.clone();
            meta.bibliography.push(name.to_string());
            self.run(Command::SetMetadata(Box::new(meta)), None)?;
        }
        if let Some((from, to)) = &applied.renamed {
            self.run(Command::RenameCitations { from: from.clone(), to: to.clone() }, None)?;
        }
        Ok(())
    }

    /// After an undo or a redo: the file the step changed is written as it was, and read
    /// again.
    pub(super) fn after_step(&mut self, stepped: &Stepped) -> Result<(), EditError> {
        let Some((name, text)) = &stepped.file else { return Ok(()) };
        self.folder.write_beside(name, text.as_deref()).map_err(|error| EditError::File(error.to_string()))?;
        if name == decker_science::notations::NOTATIONS_FILE {
            self.companions.read_notations(&self.folder);
        }
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.seen = self.stamps();
        Ok(())
    }
}
