//! Changing the bibliography of the open document: the entries of a `.bib` file.
//!
//! A change to a `.bib` file is a step of undo like any other. The file is written at
//! once (a reference manager open beside decker would show it), and the step remembers
//! what the file held before and after, so that undo and redo write it back. A change that
//! also concerns the text (the key of an entry renamed, a first file added to the title
//! block) is part of the same step.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use decker_doc::edit::{Command, EditError};
use decker_doc::Transaction;
use decker_science::bib::{BibSource, ImportReport};
use decker_science::BibError;
use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind, Text};

use super::apply::{apply, Applied, Context};
use super::{Done, Input, OpenDocument};
use crate::bib_entries::BibEntryEdit;
use crate::folder::FolderError;
use crate::history::{FileEdit, Stepped};

/// The file a first entry goes to when the document names no bibliography.
const NEW_FILE: &str = "references.bib";

/// What a window asks to be done to the entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum BibChange {
    /// Adds an entry (`old` is `None`), or replaces the work of key `old`. A new key in
    /// `entry` renames it, and the citations follow.
    Put {
        /// The key the entry has now, when it is changed.
        old: Option<String>,
        /// What it becomes.
        entry: BibEntryEdit,
    },
    /// Deletes an entry. Citations of it stay and are reported as unknown.
    Remove {
        /// Its key.
        key: String,
    },
    /// Deletes several entries, in one step.
    RemoveMany {
        /// Their keys.
        keys: Vec<String>,
    },
    /// Gives several entries one keyword more, in one step; those that have it are left.
    AddKeyword {
        /// The keys of the entries.
        keys: Vec<String>,
        /// The keyword.
        keyword: String,
    },
    /// Adds a copy of an entry under a free key.
    Duplicate {
        /// The key of the entry to copy.
        key: String,
    },
    /// Gives an entry another key; every citation of it, and every `crossref` to it, follows.
    Rename {
        /// The key it has.
        key: String,
        /// The key it takes.
        new_key: String,
    },
    /// Adds the entries of a text, BibTeX, CSL-JSON or RIS, skipping those already there.
    Import {
        /// The text of the file, or what was pasted.
        text: String,
    },
    /// Renames a keyword in every entry of the file; a merge is a rename to a keyword that
    /// exists.
    RenameKeyword {
        /// The keyword as written now.
        from: String,
        /// What it becomes.
        to: String,
    },
    /// Takes a keyword out of every entry of the file.
    DeleteKeyword {
        /// The keyword.
        keyword: String,
    },
    /// Copies entries of the person's library into the file, as the text they were written in.
    /// An entry already there and the same is left; one that differs is replaced when `replace`
    /// is set, else reported as a clash and left.
    FromLibrary {
        /// The keys of the entries to copy.
        keys: Vec<String>,
        /// Whether the library's entry takes the place of the document's one of the same key.
        replace: bool,
        /// Whether to put a citation of them at the caret, in the same step of undo.
        cite: bool,
    },
    /// Removes the entries of the file that the document never cites.
    RemoveUncited,
    /// Puts entries given as BibTeX in the file, under the keys they have: what the library
    /// program sends for "Cite" and "Add to document". One already there and different is
    /// replaced when `replace` is set, else reported as a clash and left.
    Take {
        /// The entries, as BibTeX.
        text: String,
        /// Whether they take the place of entries of the same key.
        replace: bool,
        /// Whether to put a citation of them at the caret, in the same step of undo.
        cite: bool,
    },
    /// Makes one entry of several records of the same work; the citations of all lead to it.
    Merge {
        /// The key that stays.
        into: String,
        /// The keys that go.
        from: Vec<String>,
        /// What the entry becomes.
        entry: BibEntryEdit,
    },
    /// Gives entries the keys a pattern makes (`[auth:lower][year]`), citations following.
    MakeKeys {
        /// The entries.
        keys: Vec<String>,
        /// The pattern.
        pattern: String,
    },
    /// Writes the person's summary of an entry; an empty one removes it.
    SetSummary {
        /// The key of the entry.
        key: String,
        /// The summary, in Markdown.
        text: String,
    },
    /// Attaches a file to an entry.
    Attach {
        /// The key of the entry.
        key: String,
        /// The path of the file, as it is written in the entry.
        path: String,
    },
}

/// What a change of the entries did.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct BibEntriesChanged {
    /// The revision of the document after it, as for a command.
    pub done: Done,
    /// The file that was changed.
    pub file: String,
    /// The key of the entry added or changed, when the change was about one.
    pub key: Option<String>,
    /// What an import did.
    pub import: Option<ImportReport>,
    /// The keys copied from the library or sent back to it.
    pub copied: Vec<String>,
    /// The keys the library has differently and that were left as they were.
    pub clashes: Vec<String>,
    /// How many entries a keyword change or a removal wrote again or took out.
    pub count: usize,
}

/// Why the entries could not be changed. Nothing is changed then.
#[derive(Debug, thiserror::Error)]
pub enum BibliographyError {
    /// The entry or the key is not acceptable.
    #[error(transparent)]
    Bib(#[from] BibError),
    /// The file cannot be read or written.
    #[error(transparent)]
    File(#[from] FolderError),
    /// The text could not be changed along with the file.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// The file is not BibTeX (a Hayagriva `.yml` file): edit it by hand.
    #[error("{0} is not a BibTeX file. decker edits only .bib files.")]
    NotBibtex(String),
    /// The file is not one of the bibliography files of the document.
    #[error("{0} is not a bibliography file of this document.")]
    NotListed(String),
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
        // The file that holds the entry a change is about.
        let key = match change {
            BibChange::Put { old, .. } => old.as_deref(),
            BibChange::Remove { key }
            | BibChange::Duplicate { key }
            | BibChange::Rename { key, .. }
            | BibChange::Merge { into: key, .. }
            | BibChange::SetSummary { key, .. }
            | BibChange::Attach { key, .. } => Some(key.as_str()),
            BibChange::MakeKeys { keys, .. } | BibChange::RemoveMany { keys } | BibChange::AddKeyword { keys, .. } => {
                keys.first().map(String::as_str)
            }
            BibChange::Import { .. }
            | BibChange::RenameKeyword { .. }
            | BibChange::DeleteKeyword { .. }
            | BibChange::FromLibrary { .. }
            | BibChange::Take { .. }
            | BibChange::RemoveUncited => None,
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

    /// Changes the entries of a bibliography file (`file`, or the one the change is about,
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
    ) -> Result<BibEntriesChanged, BibliographyError> {
        let (name, naming) = self.bibliography_target(file, &change)?;
        if matches!(change, BibChange::FromLibrary { .. }) {
            self.library.load(false);
        }
        let before = self.folder.read_beside(&name)?;
        let mut source = BibSource::parse(before.as_deref().unwrap_or(""));
        let cited = self.document.citation_uses().into_iter().map(|used| used.key).collect();
        let applied = apply(&mut source, change, &Context { library: self.library.source(), cited })?;
        let after = source.text();
        let file_changed = before.as_deref().unwrap_or("") != after;
        if !file_changed && applied.renamed.is_empty() && !naming && applied.cite.is_empty() {
            let done = Done { revision: self.revision, caret: None };
            return Ok(applied.told(done, name));
        }
        if file_changed || naming {
            self.folder.write_beside(&name, Some(&after))?;
        }
        // A citation put now is a step of its own, never joined to the typing before it.
        self.typing = None;
        let depth = self.history.depth();
        if let Err(error) = self.commands_for(&name, naming, &applied) {
            // The file goes back as it was: the step did not happen.
            self.folder.write_beside(&name, before.as_deref())?;
            self.history.join_since(depth, applied.name);
            return Err(error.into());
        }
        let nothing = super::Selection::Nothing;
        let file_edit = FileEdit { name: name.clone(), before, after: Some(after) };
        self.history.did_file(Transaction { name: applied.name.to_string(), operations: vec![] }, nothing, file_edit);
        self.history.join_since(depth, applied.name);
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.seen = self.stamps();
        let done = self.changed(None);
        Ok(applied.told(done, name))
    }

    /// The changes of the text that go with the file: the file named in the title block,
    /// the citations of a renamed key, the citation of entries copied from the library.
    fn commands_for(&mut self, name: &str, naming: bool, applied: &Applied) -> Result<(), EditError> {
        if naming {
            let mut meta = self.document.meta.clone();
            meta.bibliography.push(name.to_string());
            self.run(Command::SetMetadata(Box::new(meta)), None)?;
        }
        for (from, to) in &applied.renamed {
            self.run(Command::RenameCitations { from: from.clone(), to: to.clone() }, None)?;
        }
        if !applied.cite.is_empty() {
            self.input(Input::Put(citation_of(&applied.cite)))?;
        }
        Ok(())
    }

    /// Refuses an undo or a redo that would write over what someone else wrote in the bibliography
    /// or the notations since: these are written at once, not at the next save, and the step only
    /// knows the whole of what they held.
    pub(super) fn may_step(&self, undoing: bool) -> Result<(), EditError> {
        for (name, held) in self.history.files_to_step(undoing) {
            let there = self.folder.read_beside(name).map_err(|error| EditError::File(error.to_string()))?;
            if there.as_deref() != held {
                let what = if undoing { "undo" } else { "redo" };
                return Err(EditError::File(format!("Could not {what}: another program has changed {name} since.")));
            }
        }
        Ok(())
    }

    /// After an undo or a redo: the files the step changed are written as they were, and read
    /// again.
    pub(super) fn after_step(&mut self, stepped: &Stepped) -> Result<(), EditError> {
        if stepped.files.is_empty() {
            return Ok(());
        }
        for (name, text) in &stepped.files {
            self.folder.write_beside(name, text.as_deref()).map_err(|error| EditError::File(error.to_string()))?;
        }
        if stepped.files.iter().any(|(name, _)| name == decker_science::notations::NOTATIONS_FILE) {
            self.companions.read_notations(&self.folder);
        }
        self.companions.read_bibliography(&self.folder, &self.document.meta.bibliography);
        self.seen = self.stamps();
        Ok(())
    }
}

impl Applied {
    /// What a change of the entries did, as the window is told.
    pub(crate) fn told(self, done: Done, file: String) -> BibEntriesChanged {
        BibEntriesChanged {
            done,
            file,
            key: self.key,
            import: self.import,
            copied: self.copied,
            clashes: self.clashes,
            count: self.count,
        }
    }
}

/// A citation of these entries, as one piece of text to put at the caret.
fn citation_of(keys: &[String]) -> Text {
    let items = keys.iter().map(|key| CitationItem { key: key.clone(), prefix: String::new(), locator: String::new() });
    let citation = Citation { items: items.collect(), form: CitationForm::Parenthetical };
    Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))])
}
