//! Bringing entries from another file or text into a bibliography: BibTeX, CSL-JSON (what
//! Zotero exports and what a DOI registry answers) or RIS (what publishers offer).
//!
//! An entry that is already there is not added twice. It is the same work when its DOI is
//! the same, or when its title is the same (capitals, spaces and punctuation aside). An entry
//! that only has a key already used is another work: it is added under a free key, and
//! the report says so.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::identity::Known;
use super::parse::{scan, Read, Scanned};
use super::patterns::KeyRule;
use super::render::{render, Style};
use super::rules::balanced;
use super::source::BibSource;
use super::{BibEntry, BibError, BibField};

/// Why an entry was not added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum DuplicateReason {
    /// The same key and the same work.
    Key,
    /// The same DOI.
    Doi,
    /// The same title.
    Title,
}

/// An entry that was not added because it is already there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Duplicate {
    /// The key it had in what was imported.
    pub key: String,
    /// The key of the entry it duplicates.
    pub of: String,
    /// How the two were found to be one.
    pub reason: DuplicateReason,
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ImportReport {
    /// The keys added.
    pub added: Vec<String>,
    /// The entries added under another key than they had, or than the pattern gives them, because
    /// that key was taken: the key, which the entry that was there keeps, and the key they have.
    pub renamed: Vec<(String, String)>,
    /// The entries not added.
    pub duplicates: Vec<Duplicate>,
}

impl BibSource {
    /// Adds the entries of `text`, which is BibTeX, CSL-JSON or RIS, skipping those that are
    /// already there. An entry added with the key it had keeps its text as it was written; one whose
    /// key another has is told apart by `rule`, which also gives a key to one that has none.
    ///
    /// # Errors
    ///
    /// [`BibError::NotCsl`] when the text looks like JSON and is not a list of entries.
    pub fn import(&mut self, text: &str, rule: &KeyRule) -> Result<ImportReport, BibError> {
        let mut report = ImportReport::default();
        let style = Style { eol: self.eol.clone(), ..Style::of_file("") };
        let made = |entry: BibEntry| (None, Read { entry, head: String::new(), fields: vec![] });
        let scanned = if text.trim_start().starts_with(['[', '{']) {
            csl_json(text)?.into_iter().map(made).collect()
        } else if super::ris::is_ris(text) {
            super::ris::entries(text).into_iter().map(made).collect()
        } else {
            let entries = scan(text).into_iter().filter_map(|piece| match piece {
                Scanned::Entry { source, read } => Some((Some(source), read)),
                Scanned::Gap(_) => None,
            });
            entries.collect::<Vec<_>>()
        };
        let mut known = Known::of(self);
        for (source, read) in scanned {
            if let Some(added) = self.import_one((source, read), rule, &style, &known, &mut report) {
                known.add(&added);
            }
        }
        self.follow_parents(&report)?;
        Ok(report)
    }

    /// Adds one entry and gives it as it was added, or notes why not.
    fn import_one(
        &mut self,
        (source, read): (Option<String>, Read),
        rule: &KeyRule,
        style: &Style,
        known: &Known,
        report: &mut ImportReport,
    ) -> Option<BibEntry> {
        let mut entry = read.entry.clone();
        let twin = self.entry(&entry.key).filter(|other| other.fields == entry.fields);
        let same = known.same_as(&entry, None).or_else(|| Some((twin?.key.clone(), DuplicateReason::Key)));
        if let Some((of, reason)) = same {
            report.duplicates.push(Duplicate { key: entry.key, of, reason });
            return None;
        }
        let wanted = entry.key.clone();
        let base = if wanted.is_empty() { rule.key_of(&entry) } else { wanted };
        entry.key = self.free_key(rule, &base, &entry);
        if base != entry.key {
            report.renamed.push((base, entry.key.clone()));
        }
        report.added.push(entry.key.clone());
        match source {
            Some(source) if entry.key == read.entry.key => self.append_text(source, read),
            _ => {
                let (text, read) = render(None, &entry, style);
                self.append_text(text, read);
            }
        }
        Some(entry)
    }

    /// The entries added take fields from a parent they name (`crossref`). When the parent has
    /// another key here, they name that one: under the key they knew there is another work.
    fn follow_parents(&mut self, report: &ImportReport) -> Result<(), BibError> {
        let there = report.duplicates.iter().filter(|one| one.key != one.of).map(|one| (&one.key, &one.of));
        let moved: Vec<(&String, &String)> = report.renamed.iter().map(|(had, has)| (had, has)).chain(there).collect();
        for key in &report.added {
            let Some(mut entry) = self.entry(key).cloned() else { continue };
            for name in ["crossref", "xref"] {
                if let Some((_, now)) = moved.iter().find(|(had, _)| entry.get(name) == Some(had.as_str())) {
                    entry.set(name, now);
                    self.put(Some(key), entry.clone())?;
                }
            }
        }
        Ok(())
    }
}

/// The text of a CSL-JSON field as plain text, or empty.
fn csl_text(item: &Value, name: &str) -> String {
    match item.get(name) {
        Some(Value::String(text)) => balanced(text.trim()),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// A text without the tags of a page in it: registries give abstracts as `<jats:p>…</jats:p>`.
fn without_tags(text: &str) -> String {
    let mut plain = String::new();
    for (rank, piece) in text.split('<').enumerate() {
        match piece.split_once('>') {
            // A tag has a name right after its sign: `a < b` has a space.
            Some((tag, rest)) if rank > 0 && tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') => {
                plain.push(' ');
                plain.push_str(rest);
            }
            _ if rank > 0 => plain.push_str(&format!("<{piece}")),
            _ => plain.push_str(piece),
        }
    }
    let plain = plain.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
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

/// The items of a CSL-JSON text, as entries.
fn csl_json(text: &str) -> Result<Vec<BibEntry>, BibError> {
    let value: Value = serde_json::from_str(text).map_err(|error| BibError::NotCsl(error.to_string()))?;
    let items = match value {
        Value::Array(items) => items,
        single @ Value::Object(_) => vec![single],
        _ => return Err(BibError::NotCsl("expected a list of entries".to_string())),
    };
    Ok(items.iter().map(csl_entry).collect())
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
        ("abstract", without_tags(&csl_text(item, "abstract"))),
    ];
    let fields = pairs
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| BibField { name: name.to_string(), raw: name == "year", value })
        .collect();
    let mut entry = BibEntry { kind: kind.to_string(), key: csl_text(item, "id"), fields };
    // A key from a reference manager may hold characters BibTeX cannot: the import makes one.
    if !super::rules::is_usable_key(&entry.key) {
        entry.key.clear();
    }
    entry
}
