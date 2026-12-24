//! The master library: the person's own `.bib` file, from which entries are cited into
//! documents, and where the single set of keywords is kept.
//!
//! How the file is named, read, kept parsed and changed is shared with the master
//! notations file (`master.rs`). What is here is what is about entries: the summaries a
//! window lists, and the changes to keywords and the entries sent back.

use std::collections::HashMap;

use decker_science::bib::{count_keywords, keywords_of, near_duplicates, plain, same_entry, BibEntry, BibSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;
use crate::master::{Master, Presence};
use crate::settings::{MasterKind, Settings};

/// A keyword and how many entries have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct KeywordCount {
    /// The keyword, spelled as written.
    pub keyword: String,
    /// How many entries have it.
    pub count: usize,
}

/// One entry of the library, as a window lists it: a summary, not the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryEntry {
    /// The key it is cited by.
    pub key: String,
    /// The entry type.
    pub kind: String,
    /// The family names of its authors, as plain text.
    pub authors: Vec<String>,
    /// The year, or nothing.
    pub year: String,
    /// The title, as plain text.
    pub title: String,
    /// Its keywords.
    pub keywords: Vec<String>,
    /// The person's summary, in Markdown; empty for none.
    pub summary: String,
    /// Whether the document has this entry, and whether its twin differs.
    #[serde(flatten)]
    #[ts(flatten)]
    pub presence: Presence,
}

/// The library as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryView {
    /// The path of the library file, when one is set.
    pub path: Option<String>,
    /// Why it cannot be listed (no such file, not readable), when that is so.
    pub error: Option<String>,
    /// Its entries, in file order.
    pub entries: Vec<LibraryEntry>,
    /// Its keywords, each with how many entries have it.
    pub keywords: Vec<KeywordCount>,
    /// Groups of keywords that differ only by case, accents, plural or hyphen.
    pub similar: Vec<Vec<String>>,
}

/// What a window asks to be done to the library or its setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum LibraryChange {
    /// Renames a keyword in every entry of the library; a merge is a rename to a keyword
    /// that exists.
    RenameKeyword {
        /// The keyword as written now.
        from: String,
        /// What it becomes.
        to: String,
    },
    /// Takes a keyword out of every entry of the library.
    DeleteKeyword {
        /// The keyword.
        keyword: String,
    },
    /// Sets the keywords of one entry.
    SetKeywords {
        /// The key of the entry.
        key: String,
        /// Its keywords.
        keywords: Vec<String>,
    },
    /// Copies entries of the document into the library, replacing those of the same key.
    Send {
        /// The keys of the entries of the document.
        keys: Vec<String>,
    },
}

/// What a change of the library did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryChanged {
    /// How many entries of the file were written again.
    pub count: usize,
}

/// The master library of entries of an open document's person.
#[derive(Debug, Clone)]
pub struct Library {
    /// The file, shared with the master notations (see `master.rs`).
    master: Master<BibSource>,
}

impl Library {
    /// The library of the settings given.
    pub fn new(settings: Settings) -> Library {
        Library { master: Master::new(settings, MasterKind::Bibliography) }
    }

    /// The entry of key `key` in the library as last read.
    pub fn entry(&self, key: &str) -> Option<&BibEntry> {
        self.master.parsed().and_then(|source| source.entry(key))
    }

    /// Whether an entry of the library and one of a document are the same, once the
    /// abbreviations of the library are written out.
    pub fn is_same(&self, theirs: &BibEntry, mine: &BibEntry) -> bool {
        same_entry(theirs, mine) || self.source().is_some_and(|source| same_entry(&source.written_out(theirs), mine))
    }

    /// The library as last read, in pieces.
    pub fn source(&self) -> Option<&BibSource> {
        self.master.parsed()
    }

    /// Sets the library file (`None` clears the setting) and reads it.
    ///
    /// # Errors
    ///
    /// A sentence saying why the setting could not be saved.
    pub fn choose(&mut self, path: Option<&str>) -> Result<(), String> {
        self.master.choose(path)
    }

    /// Reads the file again when `reload` is asked or the setting changed, else keeps what
    /// was read. A file that cannot be read leaves no library and says why.
    pub fn load(&mut self, reload: bool) {
        self.master.load(reload);
    }

    /// The library for the panel, read again when `reload` is asked. `companions` tells which
    /// entries the document already has.
    pub fn view(&mut self, reload: bool, companions: &Companions) -> LibraryView {
        self.load(reload);
        let path = self.master.path_text();
        let Some(source) = self.master.parsed() else {
            return LibraryView { path, error: self.master.error().map(str::to_string), ..Default::default() };
        };
        let mut mine: HashMap<&str, &BibEntry> = HashMap::new();
        for bibliography in &companions.bibliography {
            for entry in bibliography.file.entries() {
                mine.entry(entry.key.as_str()).or_insert(entry);
            }
        }
        let entries = source
            .entries()
            .map(|entry| {
                let same = |mine: &BibEntry, theirs: &BibEntry| self.is_same(theirs, mine);
                let presence = Presence::of(mine.get(entry.key.as_str()).copied(), entry, same);
                LibraryEntry {
                    key: entry.key.clone(),
                    kind: entry.kind.clone(),
                    authors: entry.authors().iter().map(|name| plain(name)).collect(),
                    year: entry.year(),
                    title: plain(entry.get("title").unwrap_or("")),
                    keywords: keywords_of(entry).items,
                    summary: entry.summary().to_string(),
                    presence,
                }
            })
            .collect();
        let counts = count_keywords(source.entries());
        let similar = near_duplicates(&counts);
        let keywords = counts.into_iter().map(|(keyword, count)| KeywordCount { keyword, count }).collect();
        LibraryView { path, error: None, entries, keywords, similar }
    }

    /// Makes a change. `texts` are the entries of the document a `Send` is about, as written.
    /// Changing the file reads it again first, so what another program wrote is kept.
    ///
    /// # Errors
    ///
    /// A sentence saying why: no library is set, the file cannot be read or written. The
    /// file is then as it was.
    pub fn change(&mut self, change: LibraryChange, texts: &[String]) -> Result<LibraryChanged, String> {
        let count = self.master.rewrite(|source| apply(source, change, texts))?;
        Ok(LibraryChanged { count })
    }
}

/// Makes `change` in the text of the library. Returns how many entries were written again.
fn apply(source: &mut BibSource, change: LibraryChange, texts: &[String]) -> Result<usize, String> {
    match change {
        LibraryChange::RenameKeyword { from, to } => Ok(source.change_keyword(&from, Some(&to))),
        LibraryChange::DeleteKeyword { keyword } => Ok(source.change_keyword(&keyword, None)),
        LibraryChange::SetKeywords { key, keywords } => {
            let before = source.text();
            source.set_keywords(&key, &keywords).map_err(|error| error.to_string())?;
            Ok(usize::from(source.text() != before))
        }
        LibraryChange::Send { .. } => {
            let mut count = 0;
            for text in texts {
                let sent = BibSource::parse(text);
                let same = sent
                    .entries()
                    .next()
                    .is_some_and(|entry| source.entry(&entry.key).is_some_and(|mine| same_entry(mine, entry)));
                if !same && source.take_text(text).is_ok() {
                    count += 1;
                }
            }
            Ok(count)
        }
    }
}
