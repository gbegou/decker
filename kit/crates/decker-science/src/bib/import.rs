//! Bringing works from another file or text into a bibliography: BibTeX, or CSL-JSON (what
//! Zotero and others export).
//!
//! A work that is already there is not added twice. It is the same work when its DOI is
//! the same, or when its title is the same (capitals, spaces and punctuation aside). A work
//! that only has a key already used is another work: it is added under a free key, and
//! the report says so.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::parse::{scan, Read, Scanned};
use super::render::{render, Style};
use super::source::BibSource;
use super::{BibEntry, BibError, BibField};

/// Why a work was not added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum DuplicateReason {
    /// The same key and the same work.
    Key,
    /// The same DOI.
    Doi,
    /// The same title.
    Title,
}

/// A work that was not added because it is already there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Duplicate {
    /// The key it had in what was imported.
    pub key: String,
    /// The key of the work it duplicates.
    pub of: String,
    /// How the two were found to be one.
    pub reason: DuplicateReason,
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ImportReport {
    /// The keys added.
    pub added: Vec<String>,
    /// The works added under another key than they had, because that key was taken: the
    /// key they had, and the key they have.
    pub renamed: Vec<(String, String)>,
    /// The works not added.
    pub duplicates: Vec<Duplicate>,
}

/// A DOI in its plain form: lower case, without `https://doi.org/`.
fn normal_doi(doi: &str) -> String {
    let doi = doi.trim().to_lowercase();
    let doi = doi.trim_start_matches("https://").trim_start_matches("http://");
    doi.trim_start_matches("dx.doi.org/").trim_start_matches("doi.org/").trim_start_matches("doi:").trim().to_string()
}

/// A title as letters and digits only, in lower case: two titles that differ in capitals,
/// spaces, braces or punctuation are the same.
fn normal_title(title: &str) -> String {
    super::plain(title).chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Which entry of `source` is the same work as `entry`, and why.
fn find_same(source: &BibSource, entry: &BibEntry) -> Option<(String, DuplicateReason)> {
    let doi = entry.get("doi").map(normal_doi).unwrap_or_default();
    let title = entry.get("title").map(normal_title).unwrap_or_default();
    for other in source.entries() {
        let other_doi = other.get("doi").map(normal_doi).unwrap_or_default();
        let other_title = other.get("title").map(normal_title).unwrap_or_default();
        let key = (other.key == entry.key).then_some(DuplicateReason::Key);
        if !doi.is_empty() && doi == other_doi {
            return Some((other.key.clone(), DuplicateReason::Doi));
        }
        if !title.is_empty() && title == other_title {
            return Some((other.key.clone(), key.unwrap_or(DuplicateReason::Title)));
        }
        if key.is_some() && other.fields == entry.fields {
            return Some((other.key.clone(), DuplicateReason::Key));
        }
    }
    None
}

impl BibSource {
    /// Adds the works of `text`, which is BibTeX or CSL-JSON, skipping those that are
    /// already there. A work added with the key it had keeps its text as it was written.
    ///
    /// # Errors
    ///
    /// [`BibError::NotCsl`] when the text looks like JSON and is not a list of works.
    pub fn import(&mut self, text: &str) -> Result<ImportReport, BibError> {
        let mut report = ImportReport::default();
        let style = Style { eol: self.eol.clone(), ..Style::of_file("") };
        let scanned = if text.trim_start().starts_with(['[', '{']) {
            csl_json(text)?.into_iter().map(|read| (None, read)).collect()
        } else {
            let entries = scan(text).into_iter().filter_map(|piece| match piece {
                Scanned::Entry { source, read } => Some((Some(source), read)),
                Scanned::Gap(_) => None,
            });
            entries.collect::<Vec<_>>()
        };
        for (source, read) in scanned {
            self.import_one(source, read, &style, &mut report);
        }
        Ok(report)
    }

    /// Adds one work, or says why not.
    fn import_one(&mut self, source: Option<String>, read: Read, style: &Style, report: &mut ImportReport) {
        let mut entry = read.entry.clone();
        if let Some((of, reason)) = find_same(self, &entry) {
            report.duplicates.push(Duplicate { key: entry.key, of, reason });
            return;
        }
        let wanted = entry.key.clone();
        let base = if wanted.is_empty() { entry.suggested_key() } else { wanted.clone() };
        entry.key = self.free_key(&base);
        if !wanted.is_empty() && wanted != entry.key {
            report.renamed.push((wanted, entry.key.clone()));
        }
        report.added.push(entry.key.clone());
        match source {
            Some(source) if entry.key == read.entry.key => self.append_text(source, read),
            _ => {
                let (text, read) = render(None, &entry, style);
                self.append_text(text, read);
            }
        }
    }
}

/// The text of a CSL-JSON field as plain text, or empty.
fn csl_text(item: &Value, name: &str) -> String {
    match item.get(name) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// The names of a CSL-JSON list of people, as BibTeX writes them: `Family, Given and …`.
fn csl_people(item: &Value, name: &str) -> String {
    let people = item.get(name).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let names: Vec<String> = people
        .iter()
        .map(|person| match (csl_text(person, "family"), csl_text(person, "given")) {
            (family, given) if given.is_empty() => format!("{{{family}}}"),
            (family, given) => format!("{family}, {given}"),
        })
        .collect();
    names.join(" and ")
}

/// The entry type BibTeX uses for a CSL type.
fn csl_kind(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "article-journal" | "article" | "article-magazine" | "article-newspaper" => ("article", "journal"),
        "book" => ("book", "series"),
        "chapter" => ("incollection", "booktitle"),
        "paper-conference" => ("inproceedings", "booktitle"),
        "thesis" => ("phdthesis", "school"),
        "report" => ("techreport", "institution"),
        "webpage" | "post-weblog" => ("online", "organization"),
        _ => ("misc", "howpublished"),
    }
}

/// The works of a CSL-JSON text, as entries.
fn csl_json(text: &str) -> Result<Vec<Read>, BibError> {
    let value: Value = serde_json::from_str(text).map_err(|error| BibError::NotCsl(error.to_string()))?;
    let items = match value {
        Value::Array(items) => items,
        single @ Value::Object(_) => vec![single],
        _ => return Err(BibError::NotCsl("expected a list of works".to_string())),
    };
    Ok(items.iter().map(csl_entry).map(|entry| Read { entry, head: String::new(), fields: vec![] }).collect())
}

/// One CSL-JSON work as an entry.
fn csl_entry(item: &Value) -> BibEntry {
    let (kind, container_field) = csl_kind(&csl_text(item, "type"));
    let year = item.pointer("/issued/date-parts/0/0").map(|part| part.to_string().trim_matches('"').to_string());
    let pairs = [
        ("author", csl_people(item, "author")),
        ("editor", csl_people(item, "editor")),
        ("title", csl_text(item, "title")),
        (container_field, csl_text(item, "container-title")),
        ("year", year.unwrap_or_default()),
        ("volume", csl_text(item, "volume")),
        ("number", csl_text(item, "issue")),
        ("pages", csl_text(item, "page").replace('-', "--")),
        ("publisher", csl_text(item, "publisher")),
        ("address", csl_text(item, "publisher-place")),
        ("doi", csl_text(item, "DOI")),
        ("url", csl_text(item, "URL")),
        ("isbn", csl_text(item, "ISBN")),
    ];
    let fields = pairs
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| BibField { name: name.to_string(), raw: name == "year", value })
        .collect();
    let mut entry = BibEntry { kind: kind.to_string(), key: csl_text(item, "id"), fields };
    // A key from a reference manager may hold characters BibTeX cannot: a new one is made.
    if !super::edit::is_usable_key(&entry.key) {
        entry.key = entry.suggested_key();
    }
    entry
}
