//! Changing the notations of the open document: the entries of `notations.toml`. Those of a
//! presentation are changed the same way (`slides/notations.rs`).
//!
//! Like a change to a `.bib` file, a change to the notations is a step of undo. The file
//! is written at once, and the step remembers what it held before and after. A rename
//! also changes the formulas and the text that use the name, in the same step.

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;

use decker_doc::edit::{Command, EditError};
use decker_doc::Transaction;
use decker_science::notations::{Clash, Entry, Group, Notation, NotationSet, NotationSource};
use decker_science::notations::{NotationError, NOTATIONS_FILE};
use decker_text::{AcronymForm, Inline, InlineKind, Text};

use super::{Done, Input, OpenDocument};
use crate::folder::FolderError;
use crate::history::FileEdit;
use crate::notation_library::NotationLibrary;
use crate::notations::{known, missing_from, uses_in, EntryEdit, ImportItem, NotationChange, NotationUse};

/// What a change of the notations did.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct NotationsChanged {
    /// The revision of the document after it, as for a command.
    pub done: Done,
    /// The name of the entry added or changed, when the change was about one.
    pub name: Option<String>,
    /// The names an import added or replaced.
    pub imported: Vec<String>,
    /// The names copied from the library file or sent to it, with what they needed.
    pub copied: Vec<String>,
    /// The names the library file has differently and that were left as they were.
    pub clashes: Vec<String>,
    /// How many entries a removal took out.
    pub count: usize,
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
    /// The slides could not be changed along with the file.
    #[error(transparent)]
    Slides(#[from] decker_slides::edit::EditError),
}

/// What a change leaves to do besides writing the file.
pub(crate) struct Applied {
    /// The undo menu's name for the step.
    pub name: &'static str,
    /// The entry concerned.
    pub entry: Option<String>,
    /// An entry that was renamed: the formulas and text follow.
    pub renamed: Option<(String, String)>,
    /// What an import added or replaced.
    pub imported: Vec<String>,
    /// What was copied from the library file.
    pub copied: Vec<String>,
    /// What clashed with it and was left.
    pub clashes: Vec<String>,
    /// How many entries were removed.
    pub count: usize,
    /// The name to put in the text at the caret, in the same step.
    pub insert: Option<String>,
}

/// What a change may need besides the file it is made on.
#[derive(Default)]
pub(crate) struct Context<'a> {
    /// The notation library as last read.
    pub library: Option<&'a NotationSource>,
    /// The names the document uses, formulas and acronyms.
    pub used: HashSet<String>,
    /// The entries of the document the text uses that the file lacks (see
    /// [`crate::notations::missing_from`]).
    pub missing: Vec<String>,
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
pub(crate) fn apply(
    source: &mut NotationSource,
    change: NotationChange,
    context: &Context,
) -> Result<Applied, NotationError> {
    let set = source.set()?;
    let mut applied = Applied {
        name: "Change notation",
        entry: None,
        renamed: None,
        imported: vec![],
        copied: vec![],
        clashes: vec![],
        count: 0,
        insert: None,
    };
    match change {
        NotationChange::Put { old, entry, was } => apply_put(source, (old, *entry, was), &set, context, &mut applied)?,
        NotationChange::Remove { name } => {
            applied.name = "Delete notation";
            source.remove(&name)?;
        }
        NotationChange::Duplicate { name } => {
            applied.name = "Duplicate notation";
            let copy = named(find(&set, &name)?, &set.free_name(&name));
            applied.entry = Some(copy.name().to_string());
            source.put(None, copy)?;
        }
        NotationChange::Move { name, before } => {
            applied.name = "Move notation";
            applied.entry = Some(name.clone());
            source.move_entry(&name, before.as_deref())?;
        }
        NotationChange::SetGroup { name, group } => {
            applied.name = "Move to group";
            applied.entry = Some(name.clone());
            source.put(Some(&name), grouped(find(&set, &name)?, &group))?;
        }
        NotationChange::PutGroup { old, key, title } => {
            applied.name = "Change group";
            let existing = set.groups.iter().find(|group| Some(&group.key) == old.as_ref());
            let title = crate::notations::say(&existing.cloned().unwrap_or_default().title, &title);
            source.put_group(old.as_deref(), Group { key, title, ..Group::default() })?;
        }
        NotationChange::SetLanguages { languages } => {
            applied.name = "Change languages";
            source.set_languages(languages)?;
        }
        NotationChange::RemoveGroup { key } => {
            applied.name = "Delete group";
            source.remove_group(&key)?;
        }
        library @ (NotationChange::FromLibrary { .. }
        | NotationChange::UpdateFromLibrary { .. }
        | NotationChange::AddMissing
        | NotationChange::KeepUsed) => apply_library(source, library, context, &mut applied)?,
        NotationChange::Import { items } => {
            applied.name = "Import notations";
            applied.imported = import(source, items)?;
        }
        NotationChange::Take { text, names, replace, insert } => {
            apply_take(source, &text, &names, (replace, insert), &mut applied)?;
        }
    }
    Ok(applied)
}

/// Puts in the entries that decker Library gives, written as a notation file.
fn apply_take(
    source: &mut NotationSource,
    text: &str,
    names: &[String],
    (replace, insert): (bool, bool),
    applied: &mut Applied,
) -> Result<(), NotationError> {
    applied.name = if insert { "Insert from library" } else { "Add from library" };
    let given = NotationSource::parse(text);
    let context = Context { library: Some(&given), ..Context::default() };
    let policy = if replace { Clash::Take } else { Clash::Keep };
    from_library(source, &context, names, (policy, policy), applied)?;
    if insert && applied.clashes.is_empty() {
        applied.insert = names.first().cloned();
    }
    Ok(())
}

/// What [`NotationChange::Put`] asks for: the name the entry has in the file (`None` for a new one),
/// what it becomes, and what the form was opened with.
type Asked = (Option<String>, EntryEdit, Option<Box<EntryEdit>>);

/// Adds or changes one entry from the form, bringing along a group only the library file has.
fn apply_put(
    source: &mut NotationSource,
    (old, entry, was): Asked,
    set: &NotationSet,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), NotationError> {
    let existing = old.as_deref().map(|name| find(set, name)).transpose()?;
    let now = existing.as_ref().and_then(|existing| EntryEdit::of(existing, set));
    let entry = match (was, now) {
        (Some(was), Some(now)) => entry.since(&was, now),
        _ => entry,
    };
    let entry = entry.entry(existing.as_ref());
    // A group only the library file has is filed under: it comes along.
    if let (Some(library), Some(group)) = (context.library, Some(entry_group(&entry))) {
        if !group.is_empty() && !set.groups.iter().any(|one| one.key == group) {
            adopt_group(source, library, &group)?;
        }
    }
    applied.name = if old.is_some() { "Change notation" } else { "Add notation" };
    applied.entry = Some(entry.name().to_string());
    if let Some(from) = old.as_deref().filter(|from| *from != entry.name()) {
        applied.renamed = Some((from.to_string(), entry.name().to_string()));
    }
    source.put(old.as_deref(), entry)?;
    Ok(())
}

/// Makes a change that involves the library file, or that thins out the document's own entries.
/// Apart from `apply` so that neither is long.
fn apply_library(
    source: &mut NotationSource,
    change: NotationChange,
    context: &Context,
    applied: &mut Applied,
) -> Result<(), NotationError> {
    match change {
        NotationChange::FromLibrary { names, replace, insert } => {
            applied.name = match (insert, replace) {
                (true, _) => "Insert from library",
                (false, true) => "Update from library",
                (false, false) => "Add from library",
            };
            let policy = if replace { Clash::Take } else { Clash::Keep };
            from_library(source, context, &names, (policy, policy), applied)?;
            // A clash waits for the person's choice: nothing is put in the text before it.
            if insert && applied.clashes.is_empty() {
                applied.insert = names.first().cloned();
            }
        }
        NotationChange::UpdateFromLibrary { names } => {
            applied.name = "Update from library";
            from_library(source, context, &names, (Clash::Take, Clash::Keep), applied)?;
        }
        NotationChange::AddMissing => {
            applied.name = "Add missing notations";
            let names = context.missing.clone();
            from_library(source, context, &names, (Clash::Keep, Clash::Keep), applied)?;
        }
        NotationChange::KeepUsed => {
            applied.name = "Remove unused notations";
            applied.count = source.keep_only(&context.used)?.len();
        }
        _ => {}
    }
    Ok(())
}

/// The key of the group an entry is filed in.
fn entry_group(entry: &Entry) -> String {
    match entry {
        Entry::Notation(notation) => notation.group.clone(),
        Entry::Acronym(acronym) => acronym.group.clone(),
        Entry::Style(_) => String::new(),
    }
}

/// Brings the group `key` of the library file, with its parents, into the file.
fn adopt_group(source: &mut NotationSource, library: &NotationSource, key: &str) -> Result<(), NotationError> {
    source.adopt_groups(library, &[key.to_string()]).map(|_| ())
}

/// Copies `names` from the library file, saying what happened in `applied`. `policy` is what
/// is done with a clash of the names asked for and with one of what they need.
fn from_library(
    source: &mut NotationSource,
    context: &Context,
    names: &[String],
    policy: (Clash, Clash),
    applied: &mut Applied,
) -> Result<(), NotationError> {
    let library = context.library.ok_or_else(|| NotationError::NoEntry("the library".to_string()))?;
    let done = source.adopt(library, names, policy.0, policy.1)?;
    applied.entry = names.first().cloned();
    applied.copied = done.added.into_iter().chain(done.replaced).collect();
    applied.clashes = done.clashes;
    Ok(())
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

impl<'a> Context<'a> {
    /// What a change may need: the library file, read when the change is about it, and what the text
    /// uses, which `uses` finds once it is given the names to look for.
    pub(crate) fn of(
        change: &NotationChange,
        mine: Option<&NotationSet>,
        library: &'a mut NotationLibrary,
        uses: impl FnOnce(&HashSet<String>) -> Vec<NotationUse>,
    ) -> Context<'a> {
        let wants_library = matches!(
            change,
            NotationChange::Put { .. }
                | NotationChange::FromLibrary { .. }
                | NotationChange::UpdateFromLibrary { .. }
                | NotationChange::AddMissing
        );
        if wants_library {
            library.load(false);
        }
        let uses = uses(&known(mine, Some(library)));
        let empty = NotationSet::default();
        let missing = library.set().map(|theirs| missing_from(mine.unwrap_or(&empty), theirs, &uses));
        let used = uses.into_iter().map(|used| used.name).collect();
        Context { library: library.source(), used, missing: missing.unwrap_or_default() }
    }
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
        let mine = self.companions.notations.as_ref();
        let uses = |known: &HashSet<String>| uses_in(&self.document, known);
        let context = Context::of(&change, mine, &mut self.notation_library, uses);
        let applied = apply(&mut source, change, &context)?;
        let after = source.text().to_string();
        let kept = before.as_deref().unwrap_or("") == after;
        if kept && applied.renamed.is_none() {
            let done = Done { revision: self.revision, caret: None };
            return Ok(applied.told(done));
        }
        self.folder.write_beside(NOTATIONS_FILE, Some(&after))?;
        // What is put in the text is a step of its own, never joined to the typing before it.
        self.typing = None;
        let depth = self.history.depth();
        if let Err(error) = self.commands_for_notations(&applied) {
            // The file goes back as it was: the step did not happen.
            self.folder.write_beside(NOTATIONS_FILE, before.as_deref())?;
            self.history.join_since(depth, applied.name);
            return Err(error.into());
        }
        let nothing = super::Selection::Nothing;
        let file_edit = FileEdit::of_text(NOTATIONS_FILE, before, after);
        self.history.did_file(Transaction { name: applied.name.to_string(), operations: vec![] }, nothing, file_edit);
        self.history.join_since(depth, applied.name);
        self.companions.read_notations(&self.folder);
        self.seen = self.stamps();
        let done = self.changed(None);
        Ok(applied.told(done))
    }

    /// The changes of the text that go with the file: the uses of a renamed entry, and the
    /// entry put at the caret.
    fn commands_for_notations(&mut self, applied: &Applied) -> Result<(), EditError> {
        if let Some((from, to)) = &applied.renamed {
            self.run(Command::RenameNotation { from: from.clone(), to: to.clone() }, None)?;
        }
        if let Some(name) = &applied.insert {
            // The file just written is read again so that the name is known as an acronym or
            // a notation: `insertion_of` asks the set.
            self.companions.read_notations(&self.folder);
            let text = insertion_of(name, self.companions.notations.as_ref());
            self.input(Input::Put(text))?;
        }
        Ok(())
    }
}

impl Applied {
    /// What a change of the notations did, as the window is told.
    pub(crate) fn told(self, done: Done) -> NotationsChanged {
        NotationsChanged {
            done,
            name: self.entry,
            imported: self.imported,
            copied: self.copied,
            clashes: self.clashes,
            count: self.count,
        }
    }
}

/// What is put in the text for an entry: a formula that uses it, or the acronym.
pub(crate) fn insertion_of(name: &str, set: Option<&NotationSet>) -> Text {
    let acronym = set.is_some_and(|set| set.acronyms.iter().any(|one| one.name == name));
    let inline = if acronym {
        InlineKind::Acronym(decker_text::Acronym { key: name.to_string(), form: AcronymForm::Auto })
    } else {
        let arguments =
            set.and_then(|set| set.notations.iter().find(|one| one.name == name)).map_or(0, |n| n.arguments);
        // As the panel writes it: with placeholder arguments when it takes some.
        let letters = ["x", "y", "z", "u", "v", "w", "p", "q", "r"];
        let source = if arguments == 0 {
            name.to_string()
        } else {
            format!("{name}({})", letters.iter().take(usize::from(arguments)).copied().collect::<Vec<_>>().join(", "))
        };
        InlineKind::Math(decker_text::Math { source })
    };
    Text::from_inlines(vec![Inline::new(inline)])
}
