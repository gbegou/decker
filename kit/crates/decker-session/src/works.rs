//! The works of the bibliography, as a window lists them: what each one is, what it lacks,
//! and where it is cited.

use std::collections::BTreeSet;

use decker_doc::{CitationUse, Document};
use decker_science::bib::{plain, BibEntry, BibField};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::companions::Companions;

/// One field of a work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkField {
    /// The name of the field, in lower case: `title`.
    pub name: String,
    /// Its value as written in the file, without the braces or quotes around it.
    pub value: String,
    /// Whether the value is written without braces: a number, a `@string` name.
    pub raw: bool,
}

/// A work as a window edits it: what a window sends to add or change one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkEdit {
    /// The entry type: `article`, `book`…
    pub kind: String,
    /// The key it is cited by.
    pub key: String,
    /// The fields. A field with an empty value is left out of the file.
    pub fields: Vec<WorkField>,
}

impl WorkEdit {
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    /// Every field, as written, for the form.
    pub fields: Vec<WorkField>,
    /// The fields its type requires that it lacks.
    pub missing: Vec<String>,
    /// Where it is cited, in reading order.
    pub uses: Vec<CitationUse>,
}

/// The bibliography of a document, for its window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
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
}

/// The works of a document's bibliography files and where they are cited.
pub fn works(document: &Document, companions: &Companions) -> Works {
    let uses = document.citation_uses();
    let mut found = Works::default();
    let mut known = BTreeSet::new();
    for bibliography in &companions.bibliography {
        if bibliography.is_bibtex() {
            found.files.push(bibliography.name.clone());
        }
        for entry in bibliography.file.entries() {
            known.insert(entry.key.clone());
            found.works.push(work(&bibliography.name, entry, &uses));
        }
    }
    let cited: BTreeSet<&str> = uses.iter().map(|used| used.key.as_str()).collect();
    found.uncited =
        found.works.iter().filter(|work| !cited.contains(work.key.as_str())).map(|work| work.key.clone()).collect();
    let unknown: BTreeSet<&str> = cited.into_iter().filter(|key| !known.contains(*key)).collect();
    found.unknown = unknown.into_iter().map(str::to_string).collect();
    found
}

/// One entry as a work.
fn work(file: &str, entry: &BibEntry, uses: &[CitationUse]) -> Work {
    Work {
        file: file.to_string(),
        key: entry.key.clone(),
        kind: entry.kind.clone(),
        authors: entry.authors().iter().map(|name| plain(name)).collect(),
        year: entry.year(),
        title: plain(entry.get("title").unwrap_or("")),
        container: entry.container(),
        fields: entry
            .fields
            .iter()
            .map(|field| WorkField { name: field.name.clone(), value: field.value.clone(), raw: field.raw })
            .collect(),
        missing: entry.missing(),
        uses: uses.iter().filter(|used| used.key == entry.key).cloned().collect(),
    }
}
