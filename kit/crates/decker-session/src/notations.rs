//! The notations of a document, as a window lists and edits them: what each one is, and
//! where it is used.
//!
//! The file is `notations.toml` (see `decker_science::notations`). A window sees every
//! entry as one row: the texts that depend on the language (symbol, units, description,
//! short and long forms) are a list with one text per language, the default language of
//! the file first. A text the same in every language is a list of one: what a window
//! sends back is what the file says, so nothing is lost by editing.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{Document, NotationUse, UseKind};
use decker_science::notations::{Acronym, Entry, Notation, NotationSet, Rendered, Translated};

use crate::notation_library::NotationLibrary;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What an entry of the file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum EntryKind {
    /// A symbol used in formulas.
    Notation,
    /// A short form that stands for a long one, printed in full at its first use.
    Acronym,
    /// A short form that is never printed in full in the text.
    Abbreviation,
}

/// A text in one language, as a window edits it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Words {
    /// The language code (`en`, `fr`).
    pub language: String,
    /// The text.
    pub text: String,
}

impl Words {
    /// A text in a language.
    pub fn new(language: &str, text: &str) -> Words {
        Words { language: language.to_string(), text: text.to_string() }
    }
}

/// A symbol in one language, written for both formats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Spelled {
    /// The language code. The symbol of the default language is the one every other
    /// language falls back on.
    pub language: String,
    /// The symbol in LaTeX.
    pub latex: String,
    /// The symbol in Typst.
    pub typst: String,
}

/// An entry as a window shows it, and as it sends it back to add or change one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct EntryEdit {
    /// What it is.
    pub kind: EntryKind,
    /// The name it is used by.
    pub name: String,
    /// The key of its group; empty for none.
    pub group: String,
    /// The name of its style (a notation); empty for none.
    pub style: String,
    /// What orders it in its list instead of its name.
    pub sort: String,
    /// The tags a document selects entries by.
    pub tags: Vec<String>,
    /// How many arguments the symbol takes (a notation).
    pub arguments: u8,
    /// The symbol of a notation, per language: one spelling (the default language) when it
    /// is the same everywhere.
    pub symbol: Vec<Spelled>,
    /// What it stands for, per language.
    pub description: Vec<Words>,
    /// Its units (a notation), per language.
    pub units: Vec<Words>,
    /// The short form (an acronym or an abbreviation), per language.
    pub short: Vec<Words>,
    /// The long form (an acronym or an abbreviation), per language.
    pub long: Vec<Words>,
}

/// One entry of the file, with where it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct NotationRow {
    /// The entry.
    pub entry: EntryEdit,
    /// Where it is used, in reading order.
    pub uses: Vec<NotationUse>,
    /// Whether the master notations file has an entry of this name; `None` when no master
    /// file has been read.
    pub in_library: Option<bool>,
    /// Whether the master file's entry of this name is not the same as this one.
    pub differs: bool,
}

/// A group of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct GroupRow {
    /// Its key: levels set apart by dots.
    pub key: String,
    /// Its title, per language.
    pub title: Vec<Words>,
}

/// The notations of a document, for its window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Notations {
    /// Every entry, in the order of the file: notations first, then acronyms.
    pub rows: Vec<NotationRow>,
    /// The groups.
    pub groups: Vec<GroupRow>,
    /// The names of the styles.
    pub styles: Vec<String>,
    /// The languages of the file, the default first.
    pub languages: Vec<String>,
    /// The names of the entries that are never used.
    pub unused: Vec<String>,
    /// The entries the text uses that the file lacks and the master file has.
    pub missing: Vec<String>,
    /// The groups of the master notations file (to file an entry in), parents first.
    pub library_groups: Vec<GroupRow>,
    /// The tags of the master notations file.
    pub library_tags: Vec<String>,
    /// The acronyms the text uses that the file does not define.
    pub undefined: Vec<String>,
    /// The names that share one symbol and mean different things, group by group.
    pub conflicts: Vec<Vec<String>>,
    /// Whether the folder has a notation file that can be read.
    pub readable: bool,
}

/// What a window asks to be done to the notations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum NotationChange {
    /// Adds an entry (`old` is `None`), or replaces the entry named `old`. A new name
    /// renames it, and every use follows.
    Put {
        /// The name the entry has now, when it is changed.
        old: Option<String>,
        /// What it becomes.
        entry: Box<EntryEdit>,
        /// The entry as it was when the person started to change it: what someone else changed
        /// in the file since, and the person did not, is kept. `None` takes `entry` as it is.
        #[serde(default)]
        was: Option<Box<EntryEdit>>,
    },
    /// Deletes an entry. It is refused while another entry refers to it.
    Remove {
        /// Its name.
        name: String,
    },
    /// Adds a copy of an entry under a free name.
    Duplicate {
        /// The name of the entry to copy.
        name: String,
    },
    /// Puts an entry in the list just before another, or last without one.
    Move {
        /// The entry to move.
        name: String,
        /// The entry it goes before.
        before: Option<String>,
    },
    /// Puts an entry in a group (empty: in none).
    SetGroup {
        /// The entry.
        name: String,
        /// The key of the group.
        group: String,
    },
    /// Adds a group (`old` is `None`), or changes the one of key `old`.
    PutGroup {
        /// The key it has now, when it is changed.
        old: Option<String>,
        /// The key it takes.
        key: String,
        /// Its title, per language.
        title: Vec<Words>,
    },
    /// Sets the languages of the file, the default first. A removed language loses its
    /// texts; a change that would leave a text needed in none is refused.
    SetLanguages {
        /// The language codes.
        languages: Vec<String>,
    },
    /// Deletes a group; its entries go to its parent.
    RemoveGroup {
        /// Its key.
        key: String,
    },
    /// Copies entries of a notation file given as text: what the library program sends for
    /// "Insert" and "Add to document". As [`NotationChange::FromLibrary`] otherwise.
    Take {
        /// The text of the file they come from.
        text: String,
        /// The names of the entries.
        names: Vec<String>,
        /// Whether they take the place of entries of the same name.
        replace: bool,
        /// Whether to put the first at the caret, in the same step of undo.
        insert: bool,
    },
    /// Copies entries of the person's master notations file into the document's file, as
    /// written, with the entries and styles they refer to and their groups. What the
    /// document has the same is left; what it has with other content is replaced when
    /// `replace` is set, else reported as a clash and left. One step of undo.
    FromLibrary {
        /// The names of the entries to copy.
        names: Vec<String>,
        /// Whether the library's entry takes the place of the document's one of the same
        /// name.
        replace: bool,
        /// Whether to put the first of them in the text at the caret, in the same step.
        insert: bool,
    },
    /// Takes the master file's version of entries the document has, replacing its own.
    UpdateFromLibrary {
        /// The names of the entries.
        names: Vec<String>,
    },
    /// Copies from the master file the entries the document uses and its file lacks.
    AddMissing,
    /// Removes the notations and acronyms the document never uses and no used one needs.
    KeepUsed,
    /// Adds the entries chosen from a review of a LaTeX preamble.
    Import {
        /// The entries, each with whether it replaces an entry of the same name.
        items: Vec<ImportItem>,
    },
}

/// One entry of an import, to add or to put in place of the one of the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ImportItem {
    /// The entry.
    pub entry: EntryEdit,
    /// Whether it replaces the entry of the same name; else it is added.
    pub replace: bool,
}

/// A translated text as a list of words, one per language written, the languages of the
/// file first in its order: the typst side of each, which is what a person types.
pub(crate) fn words(text: &Translated, set: &NotationSet) -> Vec<Words> {
    let mut found: Vec<Words> = vec![];
    for language in &set.languages {
        if let Some(rendered) = text.exact(language) {
            found.push(Words { language: language.clone(), text: rendered.typst.clone() });
        }
    }
    found
}

/// The text of a translated field in the language, empty for none.
fn said(text: &Translated, language: &str) -> String {
    text.exact(language).map(|rendered| rendered.typst.clone()).unwrap_or_default()
}

/// `text` as the window's words say: the languages told are set (an empty text takes its
/// language out), the languages not told are dropped. A text of a language that did not
/// change is kept as it was, which keeps a LaTeX spelling that differs from the Typst one.
pub(crate) fn say(text: &Translated, told: &[Words]) -> Translated {
    let mut out = Translated::default();
    for one in told {
        let words = one.text.trim();
        match text.exact(&one.language) {
            Some(kept) if kept.typst == words => out.put(&one.language, kept.clone()),
            _ => out.put(&one.language, Rendered::both(words)),
        }
    }
    out
}

/// The texts of a field that has one for each language, as [`EntryEdit::since`] puts them
/// together: each language by itself.
fn by_language<T: PartialEq>(mine: Vec<T>, was: &[T], now: Vec<T>, language: fn(&T) -> &str) -> Vec<T> {
    let mut left: Vec<Option<T>> = now.into_iter().map(Some).collect();
    let mut out = Vec::new();
    for one in mine {
        // `take` leaves in the list what the person was never shown.
        let theirs =
            left.iter_mut().find(|theirs| theirs.as_ref().is_some_and(|theirs| language(theirs) == language(&one)));
        let theirs = theirs.and_then(Option::take);
        out.extend(if was.contains(&one) { theirs } else { Some(one) });
    }
    // Of what is left, what the person was shown they took away, unless it is new since.
    out.extend(left.into_iter().flatten().filter(|theirs| !was.iter().any(|one| language(one) == language(theirs))));
    out
}

/// The symbol as symbols, one per language written.
fn symbols(text: &Translated, set: &NotationSet) -> Vec<Spelled> {
    let mut found = vec![];
    for language in &set.languages {
        if let Some(rendered) = text.exact(language) {
            found.push(Spelled {
                language: language.clone(),
                latex: rendered.latex.clone(),
                typst: rendered.typst.clone(),
            });
        }
    }
    found
}

/// The symbol a window sent, as the file keeps it.
fn spelled(told: &[Spelled]) -> Translated {
    let mut out = Translated::default();
    for one in told {
        out.put(&one.language, Rendered { latex: one.latex.trim().to_string(), typst: one.typst.trim().to_string() });
    }
    out
}

impl EntryEdit {
    /// The entry as the window shows it.
    pub fn of(entry: &Entry, set: &NotationSet) -> Option<EntryEdit> {
        let mut edit = EntryEdit::empty(entry.name());
        match entry {
            Entry::Notation(notation) => {
                edit.group = notation.group.clone();
                edit.style = notation.style.clone();
                edit.sort = notation.sort.clone();
                edit.tags = notation.tags.clone();
                edit.arguments = notation.arguments;
                edit.symbol = symbols(&notation.symbol, set);
                edit.description = words(&notation.description, set);
                edit.units = words(&notation.units, set);
            }
            Entry::Acronym(acronym) => {
                edit.kind = if acronym.abbreviation { EntryKind::Abbreviation } else { EntryKind::Acronym };
                edit.group = acronym.group.clone();
                edit.sort = acronym.sort.clone();
                edit.tags = acronym.tags.clone();
                edit.description = words(&acronym.description, set);
                edit.short = words(&acronym.short, set);
                edit.long = words(&acronym.long, set);
            }
            Entry::Style(_) => return None,
        }
        Some(edit)
    }

    /// The entry as the person left it, on top of what the file holds `now`: they started from
    /// `was`, and what they did not touch is what the file says, even if it changed meanwhile (a
    /// co-author added the words of another language).
    #[must_use]
    pub fn since(self, was: &EntryEdit, now: EntryEdit) -> EntryEdit {
        /// One field: the person's when they changed it.
        fn one<T: PartialEq>(mine: T, was: &T, now: T) -> T {
            if mine == *was {
                now
            } else {
                mine
            }
        }
        let words = |mine, was, now| by_language(mine, was, now, |one: &Words| &one.language);
        EntryEdit {
            kind: self.kind,
            name: self.name,
            group: one(self.group, &was.group, now.group),
            style: one(self.style, &was.style, now.style),
            sort: one(self.sort, &was.sort, now.sort),
            tags: one(self.tags, &was.tags, now.tags),
            arguments: one(self.arguments, &was.arguments, now.arguments),
            symbol: by_language(self.symbol, &was.symbol, now.symbol, |one| &one.language),
            description: words(self.description, &was.description, now.description),
            units: words(self.units, &was.units, now.units),
            short: words(self.short, &was.short, now.short),
            long: words(self.long, &was.long, now.long),
        }
    }

    /// The entry this describes, over `existing` (the entry it changes): a text of a
    /// language the window did not change is kept as it was.
    pub fn entry(&self, existing: Option<&Entry>) -> Entry {
        let name = self.name.trim().to_string();
        match self.kind {
            EntryKind::Notation => {
                let old = match existing {
                    Some(Entry::Notation(old)) => old.clone(),
                    _ => Notation::default(),
                };
                Entry::Notation(Notation {
                    name,
                    group: self.group.trim().to_string(),
                    style: self.style.trim().to_string(),
                    arguments: self.arguments,
                    sort: self.sort.trim().to_string(),
                    tags: self.tags.clone(),
                    symbol: spelled(&self.symbol),
                    description: say(&old.description, &self.description),
                    units: say(&old.units, &self.units),
                })
            }
            EntryKind::Acronym | EntryKind::Abbreviation => {
                let old = match existing {
                    Some(Entry::Acronym(old)) => old.clone(),
                    _ => Acronym::default(),
                };
                Entry::Acronym(Acronym {
                    name,
                    group: self.group.trim().to_string(),
                    sort: self.sort.trim().to_string(),
                    tags: self.tags.clone(),
                    short: say(&old.short, &self.short),
                    long: say(&old.long, &self.long),
                    description: say(&old.description, &self.description),
                    abbreviation: self.kind == EntryKind::Abbreviation,
                })
            }
        }
    }

    /// An entry with a name and nothing else.
    pub fn empty(name: &str) -> EntryEdit {
        EntryEdit {
            kind: EntryKind::Notation,
            name: name.to_string(),
            group: String::new(),
            style: String::new(),
            sort: String::new(),
            tags: vec![],
            arguments: 0,
            symbol: vec![],
            description: vec![],
            units: vec![],
            short: vec![],
            long: vec![],
        }
    }
}

/// The notations of a document and where they are used. `set` is `None` when the folder
/// has no readable notation file. `library` is the master notations file as last read: with
/// it, rows say whether it has their twin, and what the document uses and lacks is listed.
pub fn notations(document: &Document, set: Option<&NotationSet>, library: Option<&NotationLibrary>) -> Notations {
    let empty = NotationSet::default();
    let theirs = library.and_then(NotationLibrary::set);
    // Without a readable file the document still has no entries, and can take some.
    let mine = set.unwrap_or(&empty);
    let mut known: BTreeSet<&str> = mine.notations.iter().map(|notation| notation.name.as_str()).collect();
    known.extend(theirs.iter().flat_map(|set| set.notations.iter().map(|notation| notation.name.as_str())));
    let uses = document.notation_uses(&|word| known.contains(word));
    let mut found = Notations { readable: set.is_some(), languages: mine.languages.clone(), ..Notations::default() };
    let entries = mine.notations.iter().cloned().map(Entry::Notation);
    for entry in entries.chain(mine.acronyms.iter().cloned().map(Entry::Acronym)) {
        let Some(edit) = EntryEdit::of(&entry, mine) else { continue };
        let own: Vec<NotationUse> = uses.iter().filter(|used| used.name == edit.name).cloned().collect();
        if own.is_empty() {
            found.unused.push(edit.name.clone());
        }
        let in_library = theirs.map(|library| library.entry(&edit.name).is_some());
        let differs = theirs.is_some_and(|library| mine.differs_from(&edit.name, library));
        found.rows.push(NotationRow { entry: edit, uses: own, in_library, differs });
    }
    found.groups =
        mine.groups.iter().map(|group| GroupRow { key: group.key.clone(), title: words(&group.title, mine) }).collect();
    found.styles = mine.styles.iter().map(|style| style.name.clone()).collect();
    let defined: BTreeSet<&str> = mine.acronyms.iter().map(|acronym| acronym.name.as_str()).collect();
    let missing: BTreeSet<&str> = uses
        .iter()
        .filter(|used| used.kind == UseKind::Acronym && !defined.contains(used.name.as_str()))
        .map(|used| used.name.as_str())
        .collect();
    found.undefined = missing.into_iter().map(str::to_string).collect();
    found.conflicts = conflicts(mine);
    if let Some(library) = theirs {
        found.missing = missing_from(mine, library, &uses);
        found.library_groups = library
            .groups
            .iter()
            .map(|group| GroupRow { key: group.key.clone(), title: words(&group.title, library) })
            .collect();
        found.library_tags = library.tags();
    }
    found
}

/// The notations of a set that are written with the same symbol, in its default language: a
/// reader cannot tell them apart. Notations that take arguments are left out, since what is
/// written depends on these.
fn conflicts(set: &NotationSet) -> Vec<Vec<String>> {
    let language = set.default_language();
    let mut by_symbol: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for notation in set.notations.iter().filter(|notation| notation.arguments == 0) {
        let Some(symbol) = notation.symbol.resolve(language, language) else { continue };
        let written: String = symbol.typst.split_whitespace().collect::<Vec<_>>().join(" ");
        if !written.is_empty() {
            by_symbol.entry(written).or_default().push(notation.name.clone());
        }
    }
    by_symbol.into_values().filter(|names| names.len() > 1).collect()
}

/// The names the document uses that its set lacks and `library` has, each once, in the order
/// they are first used.
pub fn missing_from(mine: &NotationSet, library: &NotationSet, uses: &[NotationUse]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for used in uses {
        if !mine.has(&used.name) && library.has(&used.name) && !names.contains(&used.name) {
            names.push(used.name.clone());
        }
    }
    names
}

/// What the review of a definition of a LaTeX preamble found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ReviewStatus {
    /// No entry has this name: it can be added.
    New,
    /// An entry of this name has the same symbol: there is nothing to do.
    Same,
    /// An entry of this name stands for something else: it can be kept or replaced.
    Conflict,
    /// It cannot be an entry; the reason says why.
    CannotConvert,
}

/// One definition of a LaTeX preamble, for the person to accept or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct MacroReview {
    /// The name, without the backslash.
    pub name: String,
    /// How many arguments it takes.
    pub arguments: u8,
    /// The body as written in LaTeX.
    pub body: String,
    /// The body converted to Typst; empty when it cannot be.
    pub typst: String,
    /// What can be done with it.
    pub status: ReviewStatus,
    /// Why it conflicts or cannot be converted, as a sentence; empty otherwise.
    pub reason: String,
    /// The entry that accepting it adds or puts in place of the old one; `None` when it
    /// cannot be converted.
    pub entry: Option<EntryEdit>,
}

/// What the importer read of a macro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroRead {
    /// The name, without the backslash.
    pub name: String,
    /// How many arguments it takes.
    pub parameters: usize,
    /// The body as LaTeX.
    pub latex: String,
    /// The body as Typst math; empty when it could not be converted.
    pub typst: String,
    /// Why it cannot be converted, if it cannot.
    pub problem: Option<String>,
}

/// The review of a macro, against the entries the document has.
pub fn review_macro(found: &MacroRead, set: Option<&NotationSet>) -> MacroReview {
    let arguments = u8::try_from(found.parameters).unwrap_or(9);
    let blank = |status, reason: &str, entry| MacroReview {
        name: found.name.clone(),
        arguments,
        body: found.latex.clone(),
        typst: found.typst.clone(),
        status,
        reason: reason.to_string(),
        entry,
    };
    if let Some(problem) = &found.problem {
        return blank(ReviewStatus::CannotConvert, problem, None);
    }
    if !decker_science::notations::valid_name(&found.name) {
        let reason = "Use two letters or more and no digits: the name becomes a LaTeX command.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    // The preamble is in one language, whichever it is: its symbol goes in the default one.
    let language = set.map_or("en", NotationSet::default_language);
    let symbol = Spelled { language: language.to_string(), latex: found.latex.clone(), typst: found.typst.clone() };
    let entry = EntryEdit { arguments, symbol: vec![symbol], ..EntryEdit::empty(&found.name) };
    let existing = set.and_then(|set| set.notations.iter().find(|one| one.name == found.name));
    let old_symbol = existing.and_then(|old| old.symbol.resolve(language, language));
    match existing {
        Some(old)
            if old_symbol.is_some_and(|symbol| symbol.typst == found.typst && symbol.latex == found.latex)
                && old.arguments == arguments =>
        {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(_) => {
            let typst = old_symbol.map(|symbol| symbol.typst.as_str()).unwrap_or_default();
            let reason = format!("{} already stands for {typst}. Choose another name.", found.name);
            blank(ReviewStatus::Conflict, &reason, Some(entry))
        }
        None if set.is_some_and(|set| set.acronyms.iter().any(|one| one.name == found.name)) => {
            blank(ReviewStatus::Conflict, "An acronym already has this name.", Some(entry))
        }
        None => blank(ReviewStatus::New, "", Some(entry)),
    }
}

/// The review of an acronym of a preamble, against the entries the document has.
pub fn review_acronym(name: &str, short: &str, long: &str, set: Option<&NotationSet>) -> MacroReview {
    let blank = |status, reason: &str, entry| MacroReview {
        name: name.to_string(),
        arguments: 0,
        body: format!("{short}: {long}"),
        typst: String::new(),
        status,
        reason: reason.to_string(),
        entry,
    };
    if !decker_science::notations::valid_name(name) {
        let reason = "Use two letters or more and no digits.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    let language = set.map_or("en", NotationSet::default_language);
    let words = |text: &str| vec![Words { language: language.to_string(), text: text.to_string() }];
    let entry =
        EntryEdit { kind: EntryKind::Acronym, short: words(short), long: words(long), ..EntryEdit::empty(name) };
    let old = set.and_then(|set| set.acronyms.iter().find(|one| one.name == name));
    match old {
        Some(old) if said(&old.short, language) == short && said(&old.long, language) == long => {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(_) => {
            blank(ReviewStatus::Conflict, "An acronym with this name already stands for something else.", Some(entry))
        }
        None if set.is_some_and(|set| set.notations.iter().any(|one| one.name == name)) => {
            blank(ReviewStatus::Conflict, "A notation already has this name.", Some(entry))
        }
        None => blank(ReviewStatus::New, "", Some(entry)),
    }
}
