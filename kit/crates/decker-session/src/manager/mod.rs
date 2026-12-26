//! A library that is open by itself: a `.bib` file or a notation file in a window of its own,
//! with no document.
//!
//! [`OpenLibrary`] is to a library what `OpenDocument` is to a document, with fewer things to
//! do. The changes are the ones a document's manager makes ([`BibChange`], [`NotationChange`]),
//! made by the same functions; the differences are here:
//!
//! - every change is saved at once. The file is read again first, so what another program (or a
//!   document's panel, or an assistant) wrote meanwhile is kept, and it is written whole or not
//!   at all, in the encoding it has;
//! - undo is a list of the changes made here, each kept as the part of the text that changed.
//!   When something else changed the file, the list is emptied: undoing would mix two hands;
//! - [`OpenLibrary::look`] tells whether the file changed elsewhere, for a thread that asks it
//!   now and then.
//!
//! | File | Contents |
//! | --- | --- |
//! | `mod.rs` | the open file: reading, changing, undoing, watching |
//! | `export.rs` | a part of a library as a file of its own |
//! | `papers.rs` | PDF files: an entry made from one, their place, their text |
//! | `proposals.rs` | what an assistant proposes, until the person says |
//! | `profile.rs` | what a person looks for in a paper |

mod export;
mod papers;
mod profile;
mod proposals;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_doc::Document;
use decker_science::bib::{BibSource, KeyRule};
use decker_science::notations::NotationSource;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use export::{read_references, ExportForm};
pub use papers::{read_paper, PaperText};
pub use profile::{Focus, Profile};
pub use proposals::{FieldProposal, LibraryProposal, ProposalAnswer, ProposalKind, Proposals};

use crate::bib_entries::{bib_entries_of, BibEntries, BibEntryEdit};
use crate::kept_text::{self, Encoding};
use crate::library_file::{LibraryNotations, LibraryText};
use crate::notations::{notations, NotationChange, Notations};
use crate::open::{apply, apply_notations, Applied, AppliedNotations};
use crate::open::{BibContext, NotationContext};
use crate::settings::{LibraryKind, Settings};
use crate::written::Written;
use crate::{BibChange, BibEntriesChanged, Done, NotationsChanged};

/// How many steps can be undone.
const STEPS: usize = 200;

/// What a library file holds.
#[derive(Debug, Clone)]
enum Content {
    /// The entries of a `.bib` file.
    Bibliography(BibSource),
    /// The entries of a notation file.
    Notations(LibraryNotations),
}

impl Content {
    /// Reads a text.
    fn parse(kind: LibraryKind, text: &str) -> Content {
        match kind {
            LibraryKind::Bibliography => Content::Bibliography(BibSource::parse(text)),
            LibraryKind::Notations => Content::Notations(LibraryNotations::parse(text)),
        }
    }
}

/// One step that can be undone: the part of the text that changed.
#[derive(Debug, Clone)]
struct Step {
    /// What it did, for the menu.
    name: &'static str,
    /// Where it starts, in bytes.
    at: usize,
    /// What was there.
    before: String,
    /// What is there since.
    after: String,
}

impl Step {
    /// The part in which two texts differ.
    fn between(name: &'static str, before: &str, after: &str) -> Step {
        let same = before.bytes().zip(after.bytes()).take_while(|(a, b)| a == b).count();
        // Never in the middle of a character.
        let at = (0..=same).rev().find(|at| before.is_char_boundary(*at) && after.is_char_boundary(*at)).unwrap_or(0);
        let most = before.len().min(after.len()) - at;
        let tail = before.bytes().rev().zip(after.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
        let whole =
            |tail: usize| before.is_char_boundary(before.len() - tail) && after.is_char_boundary(after.len() - tail);
        let tail = (0..=tail).rev().find(|tail| whole(*tail)).unwrap_or(0);
        let (before, after) = (&before[at..before.len() - tail], &after[at..after.len() - tail]);
        Step { name, at, before: before.to_string(), after: after.to_string() }
    }
}

/// What a window shows of a library beside its entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryState {
    /// What it holds.
    pub kind: LibraryKind,
    /// The full path of the file.
    pub path: String,
    /// The revision: it goes up with every change, whoever made it.
    pub revision: u64,
    /// The step "Undo" would undo; `None` for none.
    pub undo: Option<String>,
    /// The step "Redo" would make again; `None` for none.
    pub redo: Option<String>,
    /// Why the file cannot be read now; the entries are then those last read.
    pub error: Option<String>,
    /// Whether the file is in an old encoding, which cannot hold every character.
    pub old_encoding: bool,
}

/// A library file that is open.
#[derive(Debug)]
pub struct OpenLibrary {
    /// Its full path.
    path: PathBuf,
    /// What it is.
    kind: LibraryKind,
    /// Its text, as last read or written.
    text: String,
    /// What the text says.
    content: Content,
    /// The encoding of the file.
    encoding: Encoding,
    /// The version of the file, as last seen.
    stamp: Option<Written>,
    /// Goes up with every change.
    revision: u64,
    /// The steps that can be undone, the last one last.
    done: Vec<Step>,
    /// The steps undone, the last one last.
    undone: Vec<Step>,
    /// Why the file could not be read the last time.
    error: Option<String>,
    /// Where the person's choices are: how their keys are made.
    settings: Settings,
}

/// An entry that was put in a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// Its key.
    pub key: String,
    /// Whether it is new; else it was there and got something more.
    pub new: bool,
    /// The key it would have, which another entry of the library has.
    pub taken: Option<String>,
}

impl OpenLibrary {
    /// Opens a file.
    ///
    /// # Errors
    ///
    /// A sentence when it cannot be read, or is not a notation file.
    pub fn open(path: &Path, kind: LibraryKind) -> Result<OpenLibrary, String> {
        let stamp = Written::of(path);
        let (text, encoding) = kept_text::read(path)?;
        let content = Content::parse(kind, &text);
        if let Content::Notations(LibraryNotations { set: Err(error), .. }) = &content {
            return Err(format!("{}: {error}", path.display()));
        }
        let path = crate::full_path(path);
        let (done, undone) = (Vec::new(), Vec::new());
        Ok(OpenLibrary {
            path,
            kind,
            text,
            content,
            encoding,
            stamp,
            revision: 1,
            done,
            undone,
            error: None,
            settings: Settings::standard(),
        })
    }

    /// Takes the person's choices from other settings than the standard ones.
    pub fn use_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// How the keys are made here, as the person chose last.
    pub(crate) fn keys(&self) -> KeyRule {
        self.settings.key_rule()
    }

    /// The key an entry being written would get: `old` is the one it has in the file.
    #[must_use]
    pub fn key_for(&self, entry: &BibEntryEdit, old: Option<&str>) -> String {
        let (rule, entry) = (self.keys(), entry.entry());
        self.bibliography().map_or_else(|| rule.key_of(&entry), |source| source.key_for(&rule, &entry, old))
    }

    /// The keys entries would get if they were made again, for those that would change: the key each
    /// has, and the one it would have.
    ///
    /// # Errors
    ///
    /// A sentence when there is no such entry.
    pub fn new_keys(&self, keys: &[String]) -> Result<Vec<(String, String)>, String> {
        let mut source = self.bibliography().ok_or("This library holds notations, not entries.")?.clone();
        let context = BibContext { library: None, cited: BTreeSet::new(), keys: self.keys() };
        let change = BibChange::MakeKeys { keys: keys.to_vec() };
        apply(&mut source, change, &context).map(|made| made.renamed).map_err(|error| error.to_string())
    }

    /// Makes an empty library file, and the folder it goes in.
    ///
    /// # Errors
    ///
    /// A sentence when there is a file already, or it cannot be written.
    pub fn create(path: &Path, kind: LibraryKind) -> Result<(), String> {
        if path.exists() {
            return Err(format!("{} already exists. Open it, or choose another name.", path.display()));
        }
        let text = match kind {
            LibraryKind::Bibliography => "",
            LibraryKind::Notations => "languages = [\"en\"]\n",
        };
        kept_text::write(path, text, Encoding::Utf8)
    }

    /// The full path of the file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What it is.
    #[must_use]
    pub fn kind(&self) -> LibraryKind {
        self.kind
    }

    /// The name of the file.
    #[must_use]
    pub fn name(&self) -> String {
        self.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// The entries, when it is a bibliography.
    #[must_use]
    pub fn bibliography(&self) -> Option<&BibSource> {
        match &self.content {
            Content::Bibliography(source) => Some(source),
            Content::Notations(_) => None,
        }
    }

    /// The text of the notations, when it is a notation file.
    #[must_use]
    pub fn notation_source(&self) -> Option<&NotationSource> {
        match &self.content {
            Content::Notations(library) => Some(&library.source),
            Content::Bibliography(_) => None,
        }
    }

    /// What a window shows beside the entries.
    #[must_use]
    pub fn state(&self) -> LibraryState {
        LibraryState {
            kind: self.kind,
            path: self.path.display().to_string(),
            revision: self.revision,
            undo: self.done.last().map(|step| step.name.to_string()),
            redo: self.undone.last().map(|step| step.name.to_string()),
            error: self.error.clone(),
            old_encoding: self.encoding == Encoding::Western,
        }
    }

    /// The entries of a bibliography, for its window.
    #[must_use]
    pub fn bib_entries_view(&self) -> BibEntries {
        self.bibliography().map(|source| bib_entries_of(&self.name(), source)).unwrap_or_default()
    }

    /// The entries of a notation file, for its window.
    #[must_use]
    pub fn notations_view(&self) -> Notations {
        let Content::Notations(library) = &self.content else { return Notations::default() };
        // No document: the forms shown are those of the default language of the file.
        let mut alone = Document::default();
        if let Ok(set) = &library.set {
            alone.meta.language = set.default_language().to_string();
        }
        notations(&alone, library.set.as_ref().ok(), None)
    }

    /// Reads the file again when something else wrote it. Says whether anything changed.
    pub fn look(&mut self) -> bool {
        let now = Written::of(&self.path);
        if now == self.stamp && (now.is_some() || self.error.is_some()) {
            return false;
        }
        let read = kept_text::read(&self.path);
        self.stamp = now;
        match read {
            Ok((text, encoding)) => {
                let healed = self.error.take().is_some();
                if text == self.text {
                    return healed;
                }
                self.encoding = encoding;
                self.done.clear();
                self.undone.clear();
                self.holds(text);
                true
            }
            Err(error) => {
                let news = self.error.as_ref() != Some(&error);
                self.error = Some(error);
                news
            }
        }
    }

    /// Takes a text as what the file holds now.
    fn holds(&mut self, text: String) {
        self.content = Content::parse(self.kind, &text);
        self.text = text;
        self.revision += 1;
    }

    /// Writes a text as the file, and keeps the step.
    fn write(&mut self, text: String) -> Result<(), String> {
        kept_text::write(&self.path, &text, self.encoding)?;
        // What something else wrote just after is read at the next look.
        let is_there = kept_text::read(&self.path).is_ok_and(|(there, _)| there == text);
        self.stamp = Written::of(&self.path).filter(|_| is_there);
        self.error = None;
        self.holds(text);
        Ok(())
    }

    /// Writes a changed text and remembers how to undo it.
    fn save(&mut self, name: &'static str, text: String) -> Result<(), String> {
        if text == self.text {
            return Ok(());
        }
        let step = Step::between(name, &self.text, &text);
        self.write(text)?;
        self.undone.clear();
        self.done.push(step);
        if self.done.len() > STEPS {
            self.done.remove(0);
        }
        Ok(())
    }

    /// Reads what something else wrote, before a change; says so when the file is gone.
    fn fresh(&mut self) -> Result<(), String> {
        // Read whatever its date says: it is about to be written over.
        self.stamp = None;
        self.look();
        match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }

    /// Changes the entries of a bibliography. The file is written.
    ///
    /// # Errors
    ///
    /// A sentence: the change is not acceptable, or the file cannot be read or written. The
    /// file is then as it was.
    pub fn change_bib_entries(&mut self, change: BibChange) -> Result<BibEntriesChanged, String> {
        self.fresh()?;
        let name = self.name();
        let Content::Bibliography(source) = &self.content else {
            return Err("This library holds notations, not entries.".to_string());
        };
        let mut source = source.clone();
        let cited = source.entries().map(|entry| entry.key.clone()).collect();
        let context = BibContext { library: None, cited, keys: self.keys() };
        let applied: Applied = apply(&mut source, change, &context).map_err(|error| error.to_string())?;
        self.save(applied.name, source.text())?;
        let done = Done { revision: self.revision, caret: None };
        Ok(applied.told(done, name))
    }

    /// Changes the entries of a notation file. The file is written.
    ///
    /// # Errors
    ///
    /// As [`OpenLibrary::change_bib_entries`].
    pub fn change_notations(&mut self, change: NotationChange) -> Result<NotationsChanged, String> {
        self.fresh()?;
        let Content::Notations(library) = &self.content else {
            return Err("This library holds entries, not notations.".to_string());
        };
        let mut source = library.source.clone();
        let applied: AppliedNotations =
            apply_notations(&mut source, change, &NotationContext::default()).map_err(|error| error.to_string())?;
        self.save(applied.name, source.text().to_string())?;
        Ok(applied.told(Done { revision: self.revision, caret: None }))
    }

    /// Undoes the last step made here, or makes the last undone one again.
    ///
    /// # Errors
    ///
    /// A sentence when the file changed since, or cannot be written.
    pub fn step(&mut self, back: bool) -> Result<bool, String> {
        self.fresh()?;
        let Some(step) = (if back { self.done.last() } else { self.undone.last() }).cloned() else {
            return Ok(false);
        };
        let (now, then) = if back { (&step.after, &step.before) } else { (&step.before, &step.after) };
        let end = step.at + now.len();
        if self.text.get(step.at..end) != Some(now.as_str()) {
            return Err("Could not undo: another program has changed the file since.".to_string());
        }
        let text = format!("{}{then}{}", &self.text[..step.at], &self.text[end..]);
        self.write(text)?;
        if back {
            self.done.pop();
            self.undone.push(step);
        } else {
            self.undone.pop();
            self.done.push(step);
        }
        Ok(true)
    }
}
