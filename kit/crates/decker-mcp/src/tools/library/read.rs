//! Reading a library: finding entries, reading them whole, reading the papers attached to them.
//!
//! In three depths, from many entries to one: `search_library` gives a line for each entry, `read_entries`
//! all the fields of a few, with what each lacks and the entries like it, and `read_paper` the
//! text of some pages of the PDF attached to one. The constants below bound each answer.

use std::collections::HashSet;

use decker_science::bib::{fold, keywords_of, plain, BibEntry, BibSource, Known};
use decker_session::{read_paper, FileState, LibraryKind, OpenLibrary};
use schemars::JsonSchema;
use serde::Deserialize;

use super::opened;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome, Stop};
use crate::tools::{words, Effect, Tool};

/// How many entries a search gives.
const FOUND: usize = 40;
/// How many entries are read at once.
const READ: usize = 20;
/// How many pages of a paper are read at once.
const PAGES: usize = 12;
/// The longest text of a paper in one answer, in characters.
const LONGEST: usize = 60_000;
/// How many entries like one are named.
const ALIKE: usize = 8;

/// What to find in a library.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Search {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
    /// What to search.
    #[serde(default)]
    what: Kind,
    /// Words that are all in the entry: its key, authors, title, year, keywords, abstract or summary.
    #[serde(default)]
    query: String,
    /// Only the entries with this keyword.
    #[serde(default)]
    keyword: Option<String>,
    /// Only the entries that lack something: a required field, or a summary though a PDF is attached.
    #[serde(default)]
    to_complete: bool,
}

/// What a library holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Bibliography entries.
    #[default]
    Entries,
    /// Notations and acronyms.
    Notations,
}

/// Which entries to read.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reading {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
    /// The keys of the entries.
    keys: Vec<String>,
}

/// Which pages to read.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Paper {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
    /// The key of the entry the PDF is attached to.
    key: String,
    /// The first page to read, from 1.
    #[serde(default = "first")]
    first_page: usize,
    /// How many pages to read, at most 12.
    #[serde(default = "several")]
    pages: usize,
}

/// The first page.
fn first() -> usize {
    1
}

/// How many pages are read when the call does not say.
fn several() -> usize {
    PAGES
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "search_library",
            "Search library",
            Effect::Reads,
            "Finds entries of the person's bibliography library, or notations of their notation library, without any \
             document: a line each, with the key, what is missing, and whether a PDF or a summary is there.",
            search,
        ),
        Tool::new(
            "read_entries",
            "Read library entries",
            Effect::Reads,
            "Reads entries of the bibliography library whole: every field, the person's summary, the attached PDF, \
             and the entries of the library that are like it.",
            read,
        ),
        Tool::new(
            "read_paper",
            "Read attached paper",
            Effect::Reads,
            "Reads the text of the PDF attached to an entry, page by page. Formulas and tables come as loose \
             letters: say so when a summary depends on one.",
            paper,
        ),
    ]
}

/// Everything of an entry a search looks in, folded.
fn searched(entry: &BibEntry) -> String {
    let field = |name: &str| plain(entry.get(name).unwrap_or(""));
    let parts = [
        entry.key.clone(),
        field("author"),
        field("editor"),
        field("title"),
        entry.year(),
        field("keywords"),
        entry.container(),
        field("abstract"),
        entry.summary().to_string(),
    ];
    fold(&parts.join(" "))
}

/// Whether a PDF is attached to an entry.
fn has_pdf(entry: &BibEntry) -> bool {
    entry.files().iter().any(|file| file.path.to_lowercase().ends_with(".pdf"))
}

/// What an entry lacks, in words.
fn lacks(entry: &BibEntry) -> Vec<String> {
    let mut lacks = entry.missing();
    if has_pdf(entry) && entry.summary().is_empty() {
        lacks.push("summary".to_string());
    }
    lacks
}

/// An entry in a line.
fn line(entry: &BibEntry) -> String {
    let mut line = format!(
        "@{} — {} ({}), {}",
        entry.key,
        entry.authors().iter().map(|name| plain(name)).collect::<Vec<_>>().join(", "),
        entry.year(),
        words::start_of(&plain(entry.get("title").unwrap_or("")))
    );
    let keywords = keywords_of(entry).items;
    if !keywords.is_empty() {
        line.push_str(&format!(" — {}", keywords.join(", ")));
    }
    if !entry.files().is_empty() {
        line.push_str(if has_pdf(entry) { " — PDF" } else { " — file" });
    }
    if !entry.summary().is_empty() {
        line.push_str(" — summary");
    }
    let lacks = lacks(entry);
    if !lacks.is_empty() {
        line.push_str(&format!(" — missing: {}", lacks.join(", ")));
    }
    line
}

/// Finds entries or notations.
fn search(desk: &Desk, caller: &Caller, asked: Search) -> Answer {
    let query = fold(&asked.query);
    let wanted: Vec<&str> = query.split_whitespace().collect();
    let has = |text: &str| wanted.iter().all(|word| text.contains(word));
    let mut lines: Vec<String> = if asked.what == Kind::Notations {
        let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Notations)?;
        let rows = library.notations_view().rows;
        rows.iter()
            .map(|row| super::super::references::notation_line(&row.entry))
            .filter(|line| has(&fold(line)))
            .collect()
    } else {
        let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Bibliography)?;
        let keyword = asked.keyword.as_deref().map(fold);
        let tagged = |entry: &BibEntry| match &keyword {
            Some(keyword) => keywords_of(entry).items.iter().any(|one| fold(one) == *keyword),
            None => true,
        };
        let entries = library.bibliography().into_iter().flat_map(BibSource::entries);
        let found = entries.filter(|entry| tagged(entry) && has(&searched(entry)));
        found.filter(|entry| !asked.to_complete || !lacks(entry).is_empty()).map(line).collect()
    };
    if lines.is_empty() {
        return Ok(Outcome::text("There is none."));
    }
    let all = lines.len();
    if all > FOUND {
        lines.truncate(FOUND);
        lines.push(format!("… {all} in all: search with more words to see fewer."));
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// The entries of a library.
pub(super) fn entries(library: &OpenLibrary) -> Result<&BibSource, Stop> {
    library.bibliography().ok_or_else(|| refuse("This library holds notations, not entries."))
}

/// The entry of a key.
pub(super) fn entry<'a>(source: &'a BibSource, key: &str) -> Result<&'a BibEntry, Stop> {
    let key = key.trim().trim_start_matches('@');
    source.entry(key).ok_or_else(|| refuse(format!("There is no entry `{key}`. `search_library` finds the keys.")))
}

/// Reads entries whole.
fn read(desk: &Desk, caller: &Caller, asked: Reading) -> Answer {
    if asked.keys.len() > READ {
        return Err(refuse(format!("Read at most {READ} entries at once.")));
    }
    let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Bibliography)?;
    let source = entries(&library)?;
    let texts = asked.keys.iter().map(|key| Ok(whole(&library, source, entry(source, key)?)));
    Ok(Outcome::text(texts.collect::<Result<Vec<String>, Stop>>()?.join("\n\n")))
}

/// An entry with all it has, and what is like it.
pub(super) fn whole(library: &OpenLibrary, source: &BibSource, entry: &BibEntry) -> String {
    let mut text = format!("@{} ({})", entry.key, entry.kind);
    for field in entry.fields.iter().filter(|field| field.name != "file") {
        text.push_str(&format!("\n{}: {}", field.name, field.value.trim()));
    }
    let lacks = lacks(entry);
    if !lacks.is_empty() {
        text.push_str(&format!("\nMissing: {}.", lacks.join(", ")));
    }
    if library.pdf_of(&entry.key).is_ok() {
        text.push_str("\nA PDF is attached: `read_paper` reads it.");
    }
    let files = library.files_of(&entry.key).unwrap_or_default().files;
    if !files.is_empty() {
        text.push_str("\nAttached files:");
    }
    for one in files {
        let name = if one.file.name.is_empty() { String::new() } else { format!(" ({})", one.file.name) };
        let gone = if one.state == FileState::Missing { ", which is not there any more" } else { "" };
        text.push_str(&format!("\n- {}{name}{gone}", one.file.path));
    }
    if let Some((same, _)) = Known::of(source).same_as(entry, Some(&entry.key)) {
        text.push_str(&format!("\nThe library has this entry a second time, as @{same}."));
    }
    let alike = alike(source, entry);
    if !alike.is_empty() {
        let lines: Vec<String> = alike.iter().map(|one| format!("- {}", line(one))).collect();
        text.push_str(&format!("\nLike it in the library:\n{}", lines.join("\n")));
    }
    text
}

/// The entries that share the most with one: authors, keywords, telling words of the title.
fn alike<'a>(source: &'a BibSource, entry: &BibEntry) -> Vec<&'a BibEntry> {
    let marks = |entry: &BibEntry| {
        let title = fold(&plain(entry.get("title").unwrap_or("")));
        let telling = title.split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().count() > 4);
        let mut marks: HashSet<String> = telling.map(str::to_string).collect();
        marks.extend(entry.authors().iter().map(|name| format!("by {}", fold(name))));
        marks.extend(keywords_of(entry).items.iter().map(|keyword| format!("on {}", fold(keyword))));
        marks
    };
    let own = marks(entry);
    let others = source.entries().filter(|other| other.key != entry.key);
    let mut found: Vec<(usize, &BibEntry)> = others
        .map(|other| (marks(other).intersection(&own).count(), other))
        .filter(|(shared, _)| *shared > 1)
        .collect();
    found.sort_by_key(|(shared, _)| std::cmp::Reverse(*shared));
    found.into_iter().take(ALIKE).map(|(_, other)| other).collect()
}

/// Reads pages of the PDF of an entry.
fn paper(desk: &Desk, caller: &Caller, asked: Paper) -> Answer {
    let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Bibliography)?;
    let key = entry(entries(&library)?, &asked.key)?.key.clone();
    let read = read_paper(&library.pdf_of(&key)?, asked.first_page, asked.pages.clamp(1, PAGES))?;
    let mut text = String::new();
    let mut last = read.first;
    for (rank, page) in read.text.iter().enumerate() {
        if rank > 0 && text.len() + page.len() > LONGEST {
            break;
        }
        last = read.first + rank;
        let words = if page.trim().is_empty() { "(No text: the page is a picture.)" } else { page.trim() };
        text.push_str(&format!("[Page {last} of {}]\n{words}\n\n", read.pages));
    }
    if last < read.pages {
        text.push_str(&format!("The paper goes on: `first_page`: {}.", last + 1));
    }
    Ok(Outcome::text(text.trim_end().to_string()))
}
