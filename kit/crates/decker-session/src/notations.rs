//! The notations of a document, as a window lists and edits them: what each one is, and
//! where it is used.
//!
//! The file is `notations.toml` (see `decker_science::notations`). A window sees every
//! entry as one flat row of text fields, in the default language of the file; the
//! translations to other languages are kept as they are when an entry is changed.

use std::collections::BTreeSet;

use decker_doc::{Document, NotationUse, UseKind};
use decker_science::notations::{Acronym, Entry, Notation, NotationSet, Rendered, Translated};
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
    /// The symbol in LaTeX (a notation).
    pub latex: String,
    /// The symbol in Typst (a notation).
    pub typst: String,
    /// What it stands for, in the default language.
    pub description: String,
    /// Its units (a notation).
    pub units: String,
    /// The short form (an acronym or an abbreviation), in the default language.
    pub short: String,
    /// The long form (an acronym or an abbreviation), in the default language.
    pub long: String,
}

/// One entry of the file, with where it is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct NotationRow {
    /// The entry.
    pub entry: EntryEdit,
    /// Where it is used, in reading order.
    pub uses: Vec<NotationUse>,
}

/// A group of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct GroupRow {
    /// Its key: levels set apart by dots.
    pub key: String,
    /// Its title, in the default language.
    pub title: String,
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
    /// The acronyms the text uses that the file does not define.
    pub undefined: Vec<String>,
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
        /// Its title, in the default language.
        title: String,
    },
    /// Deletes a group; its entries go to its parent.
    RemoveGroup {
        /// Its key.
        key: String,
    },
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

/// The text of a translated field in the language, empty for none.
fn said(text: &Translated, language: &str) -> String {
    text.resolve(language, language).map(|rendered| rendered.typst.clone()).unwrap_or_default()
}

/// `text` with the words in `language` set to `words` and the other languages kept.
fn say(text: &Translated, language: &str, words: &str) -> Translated {
    let mut others: Vec<(String, Rendered)> = text.0.iter().filter(|(one, _)| one != language).cloned().collect();
    if !words.trim().is_empty() {
        others.insert(0, (language.to_string(), Rendered::both(words.trim())));
    }
    Translated(others)
}

impl EntryEdit {
    /// The entry as the window shows it, in the default language of `set`.
    pub fn of(entry: &Entry, set: &NotationSet) -> Option<EntryEdit> {
        let language = set.default_language();
        let mut edit = EntryEdit {
            kind: EntryKind::Notation,
            name: entry.name().to_string(),
            group: String::new(),
            style: String::new(),
            sort: String::new(),
            tags: vec![],
            arguments: 0,
            latex: String::new(),
            typst: String::new(),
            description: String::new(),
            units: String::new(),
            short: String::new(),
            long: String::new(),
        };
        match entry {
            Entry::Notation(notation) => {
                edit.group = notation.group.clone();
                edit.style = notation.style.clone();
                edit.sort = notation.sort.clone();
                edit.tags = notation.tags.clone();
                edit.arguments = notation.arguments;
                edit.latex = notation.symbol.latex.clone();
                edit.typst = notation.symbol.typst.clone();
                edit.description = said(&notation.description, language);
                edit.units = notation.units.typst.clone();
            }
            Entry::Acronym(acronym) => {
                edit.kind = if acronym.abbreviation { EntryKind::Abbreviation } else { EntryKind::Acronym };
                edit.group = acronym.group.clone();
                edit.sort = acronym.sort.clone();
                edit.tags = acronym.tags.clone();
                edit.description = said(&acronym.description, language);
                edit.short = said(&acronym.short, language);
                edit.long = said(&acronym.long, language);
            }
            Entry::Style(_) => return None,
        }
        Some(edit)
    }

    /// The entry this describes, over `existing` (the entry it changes): the translations
    /// to other languages are kept.
    pub fn entry(&self, set: &NotationSet, existing: Option<&Entry>) -> Entry {
        let language = set.default_language();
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
                    symbol: Rendered { latex: self.latex.trim().to_string(), typst: self.typst.trim().to_string() },
                    description: say(&old.description, language, &self.description),
                    units: Rendered::both(self.units.trim()),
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
                    short: say(&old.short, language, &self.short),
                    long: say(&old.long, language, &self.long),
                    description: say(&old.description, language, &self.description),
                    abbreviation: self.kind == EntryKind::Abbreviation,
                })
            }
        }
    }
}

/// The notations of a document and where they are used. `set` is `None` when the folder
/// has no readable notation file.
pub fn notations(document: &Document, set: Option<&NotationSet>) -> Notations {
    let Some(set) = set else { return Notations::default() };
    let known: BTreeSet<&str> = set.notations.iter().map(|notation| notation.name.as_str()).collect();
    let uses = document.notation_uses(&|word| known.contains(word));
    let mut found = Notations { readable: true, languages: set.languages.clone(), ..Notations::default() };
    let entries = set.notations.iter().cloned().map(Entry::Notation);
    for entry in entries.chain(set.acronyms.iter().cloned().map(Entry::Acronym)) {
        let Some(edit) = EntryEdit::of(&entry, set) else { continue };
        let own: Vec<NotationUse> = uses.iter().filter(|used| used.name == edit.name).cloned().collect();
        if own.is_empty() {
            found.unused.push(edit.name.clone());
        }
        found.rows.push(NotationRow { entry: edit, uses: own });
    }
    let language = set.default_language();
    found.groups = set
        .groups
        .iter()
        .map(|group| GroupRow { key: group.key.clone(), title: said(&group.title, language) })
        .collect();
    found.styles = set.styles.iter().map(|style| style.name.clone()).collect();
    let defined: BTreeSet<&str> = set.acronyms.iter().map(|acronym| acronym.name.as_str()).collect();
    let missing: BTreeSet<&str> = uses
        .iter()
        .filter(|used| used.kind == UseKind::Acronym && !defined.contains(used.name.as_str()))
        .map(|used| used.name.as_str())
        .collect();
    found.undefined = missing.into_iter().map(str::to_string).collect();
    found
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
        let reason = "A name has two letters or more and no digit: it becomes a command in LaTeX.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    let entry = EntryEdit {
        kind: EntryKind::Notation,
        name: found.name.clone(),
        arguments,
        latex: found.latex.clone(),
        typst: found.typst.clone(),
        ..EntryEdit::empty(&found.name)
    };
    let existing = set.and_then(|set| set.notations.iter().find(|one| one.name == found.name));
    match existing {
        Some(old)
            if old.symbol.typst == found.typst && old.symbol.latex == found.latex && old.arguments == arguments =>
        {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(old) => {
            let reason = format!("{} already stands for {}.", found.name, old.symbol.typst);
            blank(ReviewStatus::Conflict, &reason, Some(entry))
        }
        None if set.is_some_and(|set| set.acronyms.iter().any(|one| one.name == found.name)) => {
            blank(ReviewStatus::Conflict, "An acronym has this name already.", Some(entry))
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
        let reason = "A name has two letters or more and no digit.";
        return blank(ReviewStatus::CannotConvert, reason, None);
    }
    let entry = EntryEdit {
        kind: EntryKind::Acronym,
        short: short.to_string(),
        long: long.to_string(),
        ..EntryEdit::empty(name)
    };
    let old = set.and_then(|set| set.acronyms.iter().find(|one| one.name == name));
    let language = set.map_or("en", NotationSet::default_language);
    match old {
        Some(old) if said(&old.short, language) == short && said(&old.long, language) == long => {
            blank(ReviewStatus::Same, "", Some(entry))
        }
        Some(_) => blank(ReviewStatus::Conflict, "An acronym of this name stands for something else.", Some(entry)),
        None if set.is_some_and(|set| set.notations.iter().any(|one| one.name == name)) => {
            blank(ReviewStatus::Conflict, "A notation has this name already.", Some(entry))
        }
        None => blank(ReviewStatus::New, "", Some(entry)),
    }
}

impl EntryEdit {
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
            latex: String::new(),
            typst: String::new(),
            description: String::new(),
            units: String::new(),
            short: String::new(),
            long: String::new(),
        }
    }
}
