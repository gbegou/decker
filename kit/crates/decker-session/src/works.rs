//! The works of the bibliography, as a window lists them: what each one is, what it lacks,
//! and where it is cited.

use std::collections::BTreeSet;

use decker_doc::{CitationUse, Document};
use decker_science::bib::{plain, BibEntry, BibField};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;
use crate::library::{KeywordCount, Library};
use decker_science::bib::{count_keywords, duplicates, keywords_of, near_duplicates, BibSource};

/// One field of a work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct WorkField {
    /// The name of the field, in lower case: `title`.
    pub name: String,
    /// Its value as written in the file, without the braces or quotes around it.
    pub value: String,
    /// Whether the value is written without braces: a number, a `@string` name.
    pub raw: bool,
}

/// A work as a window edits it: what a window sends to add or change one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct WorkEdit {
    /// The entry type: `article`, `book`…
    pub kind: String,
    /// The key it is cited by.
    pub key: String,
    /// The fields. A field with an empty value is left out of the file.
    pub fields: Vec<WorkField>,
}

impl WorkEdit {
    /// An entry, as a window edits it.
    pub fn of(entry: &BibEntry) -> WorkEdit {
        WorkEdit { kind: entry.kind.clone(), key: entry.key.clone(), fields: fields_of(entry) }
    }

    /// The entry this describes.
    pub fn entry(&self) -> BibEntry {
        let field = |field: &WorkField| BibField {
            name: field.name.trim().to_lowercase(),
            value: field.value.clone(),
            raw: field.raw,
        };
        BibEntry { kind: self.kind.clone(), key: self.key.clone(), fields: self.fields.iter().map(field).collect() }
    }
}

/// One work of a bibliography file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Work {
    /// The bibliography file it is in.
    pub file: String,
    /// The key it is cited by.
    pub key: String,
    /// The entry type.
    pub kind: String,
    /// The family names of its authors (of its editors when it has no author), as plain
    /// text.
    pub authors: Vec<String>,
    /// The year, or nothing.
    pub year: String,
    /// The title, as plain text.
    pub title: String,
    /// The journal, book or publisher it appeared in, as plain text.
    pub container: String,
    /// Its keywords.
    pub keywords: Vec<String>,
    /// Whether the person's library has a work with this key; `None` when no library has
    /// been read.
    pub in_library: Option<bool>,
    /// Whether the library's work with this key is not the same as this one.
    pub differs: bool,
    /// Every field, as written, for the form.
    pub fields: Vec<WorkField>,
    /// The fields its type requires that it lacks.
    pub missing: Vec<String>,
    /// Where it is cited, in reading order.
    pub uses: Vec<CitationUse>,
    /// The person's summary, in Markdown; empty for none. A document's entry has none of its
    /// own: it is the one of the library's entry of the same key.
    pub summary: String,
    /// The files attached to it, as written, PDF files first.
    pub attached: Vec<String>,
}

/// The bibliography of a document, for its window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Works {
    /// The BibTeX files of the document that a work can be added to. When it names none, a
    /// new work goes to a file made for it.
    pub files: Vec<String>,
    /// Every work, file by file, in file order.
    pub works: Vec<Work>,
    /// The keys of the works that are never cited.
    pub uncited: Vec<String>,
    /// The keys cited that no bibliography file has.
    pub unknown: Vec<String>,
    /// The keywords of the works of the document, each with how many works have it.
    pub keywords: Vec<KeywordCount>,
    /// Groups of keywords that differ only by case, accents, plural or hyphen.
    pub similar: Vec<Vec<String>>,
    /// What the file uses between keywords, for a form that writes them.
    pub separator: String,
    /// Groups of keys that are records of one work (same DOI, or same title and year).
    pub duplicates: Vec<Vec<String>>,
    /// The first words of what starts like an entry in the file and cannot be read.
    pub unread: Vec<String>,
}

/// The works of a document's bibliography files and where they are cited.
pub fn works(document: &Document, companions: &Companions) -> Works {
    works_with(document, companions, None)
}

/// The works of a document's bibliography files, with whether the person's library has each
/// (`library` is the library as last read, if it was).
pub fn works_with(document: &Document, companions: &Companions, library: Option<&Library>) -> Works {
    let uses = document.citation_uses();
    let mut found = Works::default();
    let mut known = BTreeSet::new();
    for bibliography in &companions.bibliography {
        if bibliography.is_bibtex() {
            found.files.push(bibliography.name.clone());
        }
        for entry in bibliography.file.entries() {
            known.insert(entry.key.clone());
            found.works.push(work(&bibliography.name, entry, &uses, library));
        }
    }
    let cited: BTreeSet<&str> = uses.iter().map(|used| used.key.as_str()).collect();
    found.uncited =
        found.works.iter().filter(|work| !cited.contains(work.key.as_str())).map(|work| work.key.clone()).collect();
    let unknown: BTreeSet<&str> = cited.into_iter().filter(|key| !known.contains(*key)).collect();
    found.unknown = unknown.into_iter().map(str::to_string).collect();
    let entries =
        || companions.bibliography.iter().filter(|file| file.is_bibtex()).flat_map(|file| file.file.entries());
    let counts = count_keywords(entries());
    found.similar = near_duplicates(&counts);
    found.keywords = counts.into_iter().map(|(keyword, count)| KeywordCount { keyword, count }).collect();
    found.separator = keyword_separator(entries());
    found
}

/// The works of a bibliography file that is open by itself, without a document.
pub fn works_of(name: &str, source: &BibSource) -> Works {
    let counts = count_keywords(source.entries());
    // A journal is often an abbreviation the file defines: the list shows its words.
    let known = source.abbreviations();
    let listed = |entry| Work { container: known.written_out(entry).container(), ..work(name, entry, &[], None) };
    Works {
        files: vec![name.to_string()],
        works: source.entries().map(listed).collect(),
        similar: near_duplicates(&counts),
        keywords: counts.into_iter().map(|(keyword, count)| KeywordCount { keyword, count }).collect(),
        separator: source.keyword_separator(),
        duplicates: duplicates(source),
        unread: source.unread(),
        ..Works::default()
    }
}

/// One entry as a work.
fn work(file: &str, entry: &BibEntry, uses: &[CitationUse], library: Option<&Library>) -> Work {
    let twin = library.filter(|library| library.source().is_some()).map(|library| library.entry(&entry.key));
    Work {
        keywords: keywords_of(entry).items,
        in_library: twin.map(|twin| twin.is_some()),
        differs: twin.flatten().is_some_and(|theirs| !library.is_some_and(|library| library.is_same(theirs, entry))),
        file: file.to_string(),
        key: entry.key.clone(),
        kind: entry.kind.clone(),
        authors: entry.authors().iter().map(|name| plain(name)).collect(),
        year: entry.year(),
        title: plain(entry.get("title").unwrap_or("")),
        container: entry.container(),
        fields: fields_of(entry),
        missing: entry.missing(),
        uses: uses.iter().filter(|used| used.key == entry.key).cloned().collect(),
        summary: match entry.summary() {
            "" => twin.flatten().map(|theirs| theirs.summary().to_string()).unwrap_or_default(),
            own => own.to_string(),
        },
        attached: entry.files(),
    }
}

/// The fields of an entry, for a form.
fn fields_of(entry: &BibEntry) -> Vec<WorkField> {
    let field = |field: &BibField| WorkField { name: field.name.clone(), value: field.value.clone(), raw: field.raw };
    entry.fields.iter().map(field).collect()
}

/// The separator the first work with two keywords or more uses; `, ` when none does.
fn keyword_separator<'a>(entries: impl Iterator<Item = &'a BibEntry>) -> String {
    for entry in entries {
        let keywords = keywords_of(entry);
        if keywords.items.len() > 1 {
            return keywords.separator;
        }
    }
    ", ".to_string()
}
