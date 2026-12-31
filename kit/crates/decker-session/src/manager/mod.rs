//! A library that is open by itself: a `.bib` file, a notation file or a folder of pictures in a window of its
//! own, with no document.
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
//! | `content.rs` | what tells the kinds of libraries apart: their changes, their lists |
//! | `export.rs` | a part of a library as a file of its own |
//! | `files.rs` | the files of an entry: where each is, what may be opened; its pages on the web |
//! | `pictures.rs` | the pictures of a library of them: one that comes in, one that goes to a document |
//! | `papers.rs` | PDF files: an entry made from one, their text |
//! | `proposals.rs` | what an assistant proposes, until the person says |
//! | `profile.rs` | what a person looks for in a paper, and their other choices |
//! | `storing.rs` | files kept in one folder, under the names of a pattern |

mod content;
mod export;
mod files;
mod papers;
mod pictures;
mod profile;
mod proposals;
mod storing;

use std::any::Any;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use decker_science::bib::{BibSource, KeyRule};
use decker_science::notations::NotationSource;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use content::{Held, LibraryContent};
pub use export::{read_references, ExportForm};
pub use files::{is_opened, EntryFiles, EntryLink, FileRow, FileState};
pub use papers::{read_paper, PaperText};
pub use pictures::{GivenPicture, KeptPicture, PictureThere};
pub use profile::{Focus, Profile};
pub use proposals::{FieldProposal, LibraryProposal, ProposalAnswer, ProposalKind, Proposals};
use storing::{put, put_back, Moved};
pub use storing::{FilePlan, FileRule, FilesFiled, Filing};

use crate::bib_entries::{BibEntries, BibEntryEdit};
use crate::kept_text::{self, Encoding};
use crate::library_file::{not_a_library, LibraryNotations};
use crate::notations::{NotationChange, Notations};
use crate::open::{apply, BibContext};
use crate::settings::{LibraryKind, Settings};
use crate::written::Written;
use crate::{BibChange, BibEntriesChanged, Done, NotationsChanged};

/// How many steps can be undone.
const STEPS: usize = 200;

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
    /// The files that were given another place with it.
    moved: Vec<Moved>,
    /// What it was done together with: steps with the same number are one.
    group: Option<u64>,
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
        Step { name, at, before: before.to_string(), after: after.to_string(), moved: Vec::new(), group: None }
    }

    /// The text before this step, from the one after it.
    fn undone_in(&self, text: &str) -> Option<String> {
        let end = self.at + self.after.len();
        let is_there = text.get(self.at..end) == Some(self.after.as_str());
        is_there.then(|| format!("{}{}{}", &text[..self.at], self.before, &text[end..]))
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
    content: Box<dyn Held>,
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
    /// Where the person's choices are: how their keys are made, where their files go.
    settings: Settings,
    /// The number of what is done together now, one file after the other.
    group: Option<u64>,
    /// The place and the size of the attached files that were looked at, by their path as written.
    sizes: HashMap<String, (PathBuf, Option<u64>)>,
    /// The number of what they were looked at for: the files may have changed since.
    sized: Option<u64>,
}

/// What became of a file, or of fields, that a library was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Taking {
    /// A new entry was made.
    New,
    /// An entry that was there got it.
    Joined,
    /// An entry that was there has it already: nothing changed.
    Same,
}

/// An entry that was put in a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// Its key.
    pub key: String,
    /// Whether it is new.
    pub how: Taking,
    /// The key it would have, which another entry of the library has.
    pub taken: Option<String>,
    /// Whether a DOI or an arXiv ID is known of it, with which the entry can be completed.
    pub identified: bool,
}

/// The last name of a path.
fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Moves the files of a step back, or once more. Copies are left alone.
fn moved_again(files: &[Moved], back: bool) -> Result<Vec<Moved>, String> {
    let mut made: Vec<Moved> = Vec::new();
    for one in files.iter().filter(|one| one.left) {
        let (from, to) = if back { (&one.to, &one.from) } else { (&one.from, &one.to) };
        if let Err(error) = put(from, to, true) {
            put_back(&made);
            let what = if back { "undo" } else { "redo" };
            let why = if to.exists() {
                "there is another file with this name".to_string()
            } else {
                decker_disk::why(from, &error)
            };
            return Err(format!("Could not {what}: {} could not go back to {}: {why}.", from.display(), to.display()));
        }
        made.push(Moved { from: from.clone(), to: to.clone(), left: true });
    }
    Ok(made)
}

impl OpenLibrary {
    /// Opens a file.
    ///
    /// # Errors
    ///
    /// A sentence when it cannot be read, or is not a notation file.
    pub fn open(path: &Path, kind: LibraryKind) -> Result<OpenLibrary, String> {
        if let Some(why) = not_a_library(path, kind) {
            return Err(why);
        }
        let stamp = Written::of(path);
        let (text, encoding) = kept_text::read(path)?;
        let content = content::read(kind, &text);
        if let Some(error) = content.error() {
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
            group: None,
            sizes: HashMap::new(),
            sized: None,
        })
    }

    /// Takes the person's choices from other settings than the standard ones.
    pub fn use_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Does something that belongs together with what was done before under the same number: one drop of
    /// many files is one step of undo.
    pub fn together<T>(&mut self, group: Option<u64>, act: impl FnOnce(&mut OpenLibrary) -> T) -> T {
        if group.is_none() || group != self.sized {
            self.sizes.clear();
        }
        (self.group, self.sized) = (group, group);
        let made = act(self);
        // What the person does next by hand is a step of its own.
        self.group = None;
        made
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
        let mut source = self.bibliography().ok_or("This library does not hold bibliography entries.")?.clone();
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
        kept_text::write(path, content::new_text(kind), Encoding::Utf8)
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
        name_of(&self.path)
    }

    /// What it holds, for the code of one kind.
    fn content<C: LibraryContent>(&self) -> Result<&C, String> {
        let held: &dyn Any = &*self.content;
        held.downcast_ref().ok_or_else(|| C::NOT_THIS.to_string())
    }

    /// The list of its window; an empty one when it is of another kind.
    fn view<C: LibraryContent>(&self) -> C::View {
        self.content::<C>().map(|content| content.view(&self.path)).unwrap_or_default()
    }

    /// Changes what it holds and writes the file. Files that `moved` for it are kept with the step.
    fn change<C: LibraryContent>(&mut self, change: C::Change, moved: Vec<Moved>) -> Result<C::Applied, String> {
        self.fresh()?;
        let mut content = self.content::<C>()?.clone();
        let (name, applied) = content.change(change, self.keys())?;
        self.save(name, content.kept(), moved)?;
        Ok(applied)
    }

    /// What a document is given to take some of the entries.
    ///
    /// # Errors
    ///
    /// A sentence when an entry cannot be written.
    pub fn given(&self, names: &[String]) -> Result<String, String> {
        self.content.given(&self.path, names)
    }

    /// The entries, when it is a bibliography.
    #[must_use]
    pub fn bibliography(&self) -> Option<&BibSource> {
        self.content::<BibSource>().ok()
    }

    /// The text of the notations, when it is a notation file.
    #[must_use]
    pub fn notation_source(&self) -> Option<&NotationSource> {
        self.content::<LibraryNotations>().ok().map(|library| &library.source)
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
        self.view::<BibSource>()
    }

    /// The entries of a notation file, for its window.
    #[must_use]
    pub fn notations_view(&self) -> Notations {
        self.view::<LibraryNotations>()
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
        self.content = content::read(self.kind, &text);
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
    fn save(&mut self, name: &'static str, text: String, moved: Vec<Moved>) -> Result<(), String> {
        if text == self.text {
            return Ok(());
        }
        let mut step = Step { moved, group: self.group, ..Step::between(name, &self.text, &text) };
        // The last step is one with this one when both are of what is done together.
        let last = self.done.last().filter(|last| last.group.is_some() && last.group == step.group);
        let joined = last.and_then(|last| {
            let moved = last.moved.iter().chain(&step.moved).cloned().collect();
            Some(Step { moved, group: last.group, ..Step::between(last.name, &last.undone_in(&self.text)?, &text) })
        });
        self.write(text)?;
        self.undone.clear();
        if let Some(joined) = joined {
            self.done.pop();
            step = joined;
        }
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
        self.change_with(change, Vec::new())
    }

    /// Changes the entries, for which files were given another place: they go back when the change
    /// cannot be made, or is undone.
    fn change_with(&mut self, change: BibChange, moved: Vec<Moved>) -> Result<BibEntriesChanged, String> {
        self.change_entries(change, moved.clone()).inspect_err(|_| put_back(&moved))
    }

    /// Changes the entries, and keeps with the step the files that `moved`.
    fn change_entries(&mut self, change: BibChange, moved: Vec<Moved>) -> Result<BibEntriesChanged, String> {
        let applied = self.change::<BibSource>(change, moved)?;
        Ok(applied.told(Done { revision: self.revision, caret: None }, self.name()))
    }

    /// Changes the entries of a notation file. The file is written.
    ///
    /// # Errors
    ///
    /// As [`OpenLibrary::change_bib_entries`].
    pub fn change_notations(&mut self, change: NotationChange) -> Result<NotationsChanged, String> {
        let applied = self.change::<LibraryNotations>(change, Vec::new())?;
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
        let moved = moved_again(&step.moved, back)?;
        self.write(text).inspect_err(|_| put_back(&moved))?;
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
