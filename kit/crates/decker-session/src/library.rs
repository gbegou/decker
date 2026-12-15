//! The master library: the person's own `.bib` file, from which works are cited into
//! documents, and where the single set of keywords is kept.
//!
//! The path of the file is a per-person setting ([`Settings`]). The file is read when the
//! panel opens and when asked, never watched, and kept parsed once ([`Library`]) so that a
//! window gets summaries of thousands of works at once instead of whole entries. Changes
//! to the library are outside the undo history of any document: each one reads the file
//! again, changes only the works concerned (so an edit made by another program meanwhile is
//! not lost) and writes the file whole or not at all.

use std::collections::HashMap;
use std::path::PathBuf;

use decker_science::bib::{count_keywords, keywords_of, near_duplicates, plain, same_entry, BibEntry, BibSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;
use crate::settings::{write_atomic, Settings};

/// A keyword and how many works have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct KeywordCount {
    /// The keyword, spelled as written.
    pub keyword: String,
    /// How many works have it.
    pub count: usize,
}

/// One work of the library, as a window lists it: a summary, not the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryWork {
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
    /// Whether a bibliography file of the document has a work with this key.
    pub in_document: bool,
    /// Whether the document's work with this key is not the same as this one.
    pub differs: bool,
}

/// The library as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryView {
    /// The path of the library file, when one is set.
    pub path: Option<String>,
    /// Why it cannot be listed (no such file, not readable), when that is so.
    pub error: Option<String>,
    /// Its works, in file order.
    pub works: Vec<LibraryWork>,
    /// Its keywords, each with how many works have it.
    pub keywords: Vec<KeywordCount>,
    /// Groups of keywords that differ only by case, accents, plural or hyphen.
    pub similar: Vec<Vec<String>>,
}

/// What a window asks to be done to the library or its setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum LibraryChange {
    /// Sets the library file (`None` clears the setting).
    Choose {
        /// The path of the file.
        path: Option<String>,
    },
    /// Renames a keyword in every work of the library; a merge is a rename to a keyword
    /// that exists.
    RenameKeyword {
        /// The keyword as written now.
        from: String,
        /// What it becomes.
        to: String,
    },
    /// Takes a keyword out of every work of the library.
    DeleteKeyword {
        /// The keyword.
        keyword: String,
    },
    /// Sets the keywords of one work.
    SetKeywords {
        /// The key of the work.
        key: String,
        /// Its keywords.
        keywords: Vec<String>,
    },
    /// Copies works of the document into the library, replacing those of the same key.
    Send {
        /// The keys of the works of the document.
        keys: Vec<String>,
    },
}

/// What a change of the library did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryChanged {
    /// How many works of the file were written again.
    pub count: usize,
}

/// A file that was read, parsed once.
#[derive(Debug, Clone)]
struct Loaded {
    /// Where it is.
    path: PathBuf,
    /// Its text, in pieces.
    source: BibSource,
}

/// The master library of an open document's person.
#[derive(Debug, Clone)]
pub struct Library {
    /// Where the person's settings are.
    settings: Settings,
    /// The file as last read.
    loaded: Option<Loaded>,
    /// Why the last reading failed.
    error: Option<String>,
}

impl Library {
    /// The library of the settings given.
    pub fn new(settings: Settings) -> Library {
        Library { settings, loaded: None, error: None }
    }

    /// The settings the library path is kept in.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The work of key `key` in the library as last read.
    pub fn entry(&self, key: &str) -> Option<&BibEntry> {
        self.loaded.as_ref().and_then(|loaded| loaded.source.entry(key))
    }

    /// The library as last read, in pieces.
    pub fn source(&self) -> Option<&BibSource> {
        self.loaded.as_ref().map(|loaded| &loaded.source)
    }

    /// Reads the file again when `reload` is asked or the setting changed, else keeps what
    /// was read. A file that cannot be read leaves no library and says why.
    pub fn load(&mut self, reload: bool) {
        let path = self.settings.library();
        let same = self.loaded.as_ref().map(|loaded| &loaded.path) == path.as_ref();
        if same && !reload && self.loaded.is_some() {
            return;
        }
        self.loaded = None;
        self.error = None;
        let Some(path) = path else { return };
        match std::fs::read_to_string(&path) {
            Ok(text) => self.loaded = Some(Loaded { path, source: BibSource::parse(&text) }),
            Err(error) => self.error = Some(format!("{}: {error}", path.display())),
        }
    }

    /// The library for the panel, read again when `reload` is asked. `companions` tells which
    /// works the document already has.
    pub fn view(&mut self, reload: bool, companions: &Companions) -> LibraryView {
        self.load(reload);
        let path = self.settings.library().map(|path| path.to_string_lossy().into_owned());
        let Some(loaded) = &self.loaded else {
            return LibraryView { path, error: self.error.clone(), ..Default::default() };
        };
        let mut mine: HashMap<&str, &BibEntry> = HashMap::new();
        for bibliography in &companions.bibliography {
            for entry in bibliography.file.entries() {
                mine.entry(entry.key.as_str()).or_insert(entry);
            }
        }
        let works = loaded
            .source
            .entries()
            .map(|entry| LibraryWork {
                key: entry.key.clone(),
                kind: entry.kind.clone(),
                authors: entry.authors().iter().map(|name| plain(name)).collect(),
                year: entry.year(),
                title: plain(entry.get("title").unwrap_or("")),
                keywords: keywords_of(entry).items,
                in_document: mine.contains_key(entry.key.as_str()),
                differs: mine.get(entry.key.as_str()).is_some_and(|theirs| !same_entry(theirs, entry)),
            })
            .collect();
        let counts = count_keywords(loaded.source.entries());
        let similar = near_duplicates(&counts);
        let keywords = counts.into_iter().map(|(keyword, count)| KeywordCount { keyword, count }).collect();
        LibraryView { path, error: None, works, keywords, similar }
    }

    /// Makes a change. `texts` are the entries of the document a `Send` is about, as written.
    /// Changing the file reads it again first, so what another program wrote is kept.
    ///
    /// # Errors
    ///
    /// A sentence saying why: no library is set, the file cannot be read or written, the
    /// settings cannot be saved. The file is then as it was.
    pub fn change(&mut self, change: LibraryChange, texts: &[String]) -> Result<LibraryChanged, String> {
        if let LibraryChange::Choose { path } = &change {
            let path = path.as_deref().map(str::trim).filter(|path| !path.is_empty()).map(PathBuf::from);
            self.settings.set_library(path.as_deref()).map_err(|error| error.to_string())?;
            self.load(true);
            return Ok(LibraryChanged { count: 0 });
        }
        let path = self.settings.library().ok_or("no library file is set")?;
        let before = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut source = BibSource::parse(&before);
        let count = apply(&mut source, change, texts)?;
        let after = source.text();
        if after != before {
            write_atomic(&path, &after).map_err(|error| error.to_string())?;
        }
        self.loaded = Some(Loaded { path, source });
        self.error = None;
        Ok(LibraryChanged { count })
    }
}

/// Makes `change` in the text of the library. Returns how many works were written again.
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
                if !same && source.put_text(text).is_ok() {
                    count += 1;
                }
            }
            Ok(count)
        }
        LibraryChange::Choose { .. } => Ok(0),
    }
}
