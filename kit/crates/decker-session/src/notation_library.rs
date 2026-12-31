//! The notation library: the person's own `notations.toml`, from which notations,
//! acronyms, styles and groups are put into documents, and to which a document's entries
//! can be sent.
//!
//! Naming, reading and writing the file is shared with the library `.bib` (`library_file.rs`); this
//! file is what is about notations: the summaries a window lists (so that a library of two
//! thousand entries is a list of short rows, not of whole entries) and the entries sent back.

use std::collections::BTreeSet;

use decker_science::notations::{Clash, Entry, NotationSet, NotationSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::library::LibraryChanged;
use crate::library_file::{LibraryFile, LibraryNotations, Presence};
use crate::notations::{words, EntryKind, GroupRow};
use crate::settings::{LibraryKind, Settings};

/// One entry of the library file, as a window lists it: a summary, not the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryNotation {
    /// The name it is used by.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// The symbol in Typst, or the short and long forms of an acronym, in the
    /// language of the document, else the default one of the library file.
    pub summary: String,
    /// What it stands for, in the same language.
    pub description: String,
    /// The key of its group; empty for none.
    pub group: String,
    /// Its keywords.
    pub keywords: Vec<String>,
    /// Whether the document has this entry, and whether its twin differs.
    #[serde(flatten)]
    #[ts(flatten)]
    pub presence: Presence,
}

/// The notation library as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct NotationLibraryView {
    /// The path of the file, when one is set.
    pub path: Option<String>,
    /// Why it cannot be listed (no such file, not readable, not a notation file).
    pub error: Option<String>,
    /// Its notations and acronyms, in file order.
    pub entries: Vec<LibraryNotation>,
    /// Its groups, parents first.
    pub groups: Vec<GroupRow>,
    /// Its keywords, each once, sorted.
    pub keywords: Vec<String>,
}

/// What a window asks to be done to the notation library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum NotationLibraryChange {
    /// Copies entries of the document into the file, replacing those of the same name,
    /// with what they need that the file lacks.
    Send {
        /// The names of the entries of the document.
        names: Vec<String>,
    },
}

/// The notation library of an open document's person.
#[derive(Debug, Clone)]
pub struct NotationLibrary {
    /// The file, shared with the library `.bib` (see `library_file.rs`).
    file: LibraryFile<LibraryNotations>,
}

/// The summary of an entry in a language: its symbol, or its short and long forms.
fn summary(entry: &Entry, set: &NotationSet, language: &str) -> String {
    let said = |text: &decker_science::notations::Translated| {
        set.text_in(text, language).map(|rendered| rendered.typst.clone()).unwrap_or_default()
    };
    match entry {
        Entry::Notation(notation) => said(&notation.symbol),
        Entry::Acronym(acronym) => format!("{} — {}", said(&acronym.short), said(&acronym.long)),
        Entry::Style(_) => String::new(),
    }
}

impl NotationLibrary {
    /// The notation library of the settings given.
    pub fn new(settings: Settings) -> NotationLibrary {
        NotationLibrary { file: LibraryFile::new(settings, LibraryKind::Notations) }
    }

    /// Sets the file (`None` clears the setting) and reads it.
    ///
    /// # Errors
    ///
    /// A sentence saying why the setting could not be saved.
    pub fn choose(&mut self, path: Option<&str>) -> Result<(), String> {
        self.file.choose(path)
    }

    /// Reads the file again when `reload` is asked or the setting changed.
    pub fn load(&mut self, reload: bool) {
        self.file.load(reload);
    }

    /// The file as last read, as text; `None` when none was read.
    pub fn source(&self) -> Option<&NotationSource> {
        self.file.parsed().map(|parsed| &parsed.source)
    }

    /// The set the file means, as last read; `None` when none was read or it is not a
    /// valid notation file.
    pub fn set(&self) -> Option<&NotationSet> {
        self.file.parsed().and_then(|parsed| parsed.set.as_ref().ok())
    }

    /// The file for the panel, read again when `reload` is asked. `document` is the
    /// document's own set, to tell which entries it has, and `language` its language, which the entries are shown in.
    pub fn view(&mut self, reload: bool, document: Option<&NotationSet>, language: &str) -> NotationLibraryView {
        self.load(reload);
        let path = self.file.path_text();
        let Some(parsed) = self.file.parsed() else {
            return NotationLibraryView { path, error: self.file.error().map(str::to_string), ..Default::default() };
        };
        let set = match &parsed.set {
            Ok(set) => set,
            Err(error) => return NotationLibraryView { path, error: Some(error.clone()), ..Default::default() },
        };
        let language = set.language_at(None, language);
        let empty = NotationSet::default();
        let mine = document.unwrap_or(&empty);
        let all =
            set.notations.iter().cloned().map(Entry::Notation).chain(set.acronyms.iter().cloned().map(Entry::Acronym));
        let entries = all
            .filter_map(|entry| {
                let theirs = set.adapted(&entry, mine);
                let presence = Presence::of(mine.entry(entry.name()).as_ref(), &theirs, PartialEq::eq);
                let (kind, group, keywords, description) = match &entry {
                    Entry::Notation(n) => (EntryKind::Notation, &n.group, &n.keywords, &n.description),
                    Entry::Acronym(a) => {
                        let kind = if a.abbreviation { EntryKind::Abbreviation } else { EntryKind::Acronym };
                        (kind, &a.group, &a.keywords, &a.description)
                    }
                    Entry::Style(_) => return None,
                };
                Some(LibraryNotation {
                    name: entry.name().to_string(),
                    kind,
                    summary: summary(&entry, set, language),
                    description: set.text_in(description, language).map(|r| r.typst.clone()).unwrap_or_default(),
                    group: group.clone(),
                    keywords: keywords.clone(),
                    presence,
                })
            })
            .collect();
        let keywords: BTreeSet<String> = set.keywords().into_iter().collect();
        let groups = set
            .groups
            .iter()
            .map(|group| GroupRow { key: group.key.clone(), title: words(&group.title, set) })
            .collect();
        NotationLibraryView { path, error: None, entries, groups, keywords: keywords.into_iter().collect() }
    }

    /// Makes a change. `document` is the text of the document's file, which a `Send` copies
    /// from. The file is read again first, so what another program wrote is kept.
    ///
    /// # Errors
    ///
    /// A sentence saying why: no file is set, it cannot be read or written, a name is not
    /// in the document, or the result would not be a valid file. The file is then as it was.
    pub fn change(
        &mut self,
        change: NotationLibraryChange,
        document: &NotationSource,
    ) -> Result<LibraryChanged, String> {
        let NotationLibraryChange::Send { names } = change;
        let count = self.file.rewrite(|parsed| {
            // What the library file has the same is not written again; what it has other is
            // replaced (that is what sending says); what the entries need is added only.
            let done =
                parsed.source.adopt(document, &names, Clash::Take, Clash::Keep).map_err(|error| error.to_string())?;
            parsed.set = parsed.source.set().map_err(|error| error.to_string());
            Ok(done.added.len() + done.replaced.len())
        })?;
        Ok(LibraryChanged { count })
    }
}
