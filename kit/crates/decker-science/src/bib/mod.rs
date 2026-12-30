//! BibTeX files (`.bib`), read and written directly, for the bibliography editor.
//!
//! A file is a list of entries, each with its type, key and fields in file order, and of what is
//! not an entry between them (`@string`, `@preamble`, `@comment`, text). Two types hold one:
//! [`BibFile`] has the entries only, for whoever reads them; [`BibSource`] has every byte, for whoever
//! changes the file, so that one edited elsewhere (JabRef, by hand) comes back with nothing lost.
//!
//! ```text
//! % My references
//! @string{jfm = "Journal of Fluid Mechanics"}
//!
//! @article{lamport1986,
//!   author  = {Lamport, Leslie},
//!   journal = jfm,
//!   year    = 1986,
//! }
//! ```
//!
//! A field's value is kept without its outer braces or quotes. A value that is not a
//! single braced or quoted text (a number, a `@string` name, a concatenation with `#`) is
//! kept as written, and marked [`raw`](BibField::raw).
//!
//! | File | Holds |
//! |---|---|
//! | `mod.rs` (this file) | the types, the entry types BibTeX knows |
//! | `parse.rs` | [`BibFile::parse`] |
//! | `rules.rs` | what a key and a value may hold, [`BibEntry::missing`] |
//! | `attached.rs` | [`AttachedFile`]: the files of an entry, as JabRef and Zotero write them |
//! | `classic.rs` | [`BibSource::for_bibtex`]: a file for BibLaTeX as BibTeX reads it |
//! | `keys.rs` | [`bib_keys`]: the keys of a bibliography file, BibTeX or Hayagriva |
//! | `source.rs`, `render.rs`, `import.rs` | [`BibSource`]: a file edited without touching what is not edited, and importing into it |
//! | `keywords.rs` | [`Keywords`]: the `keywords` field, near-duplicates, [`BibSource::change_keyword`] |
//! | `identity.rs` | [`Known`], [`duplicates`]: records of the same work |
//! | `patterns.rs` | [`KeyRule`]: citation keys made by a pattern, and what tells two apart |
//! | `file_names.rs` | [`file_name_by`]: names of files made by a pattern |
//! | `personal.rs` | what the person keeps in an entry for themselves, which a document does not get |
//! | `ris.rs` | reading RIS |
//! | `strings.rs` | the abbreviations of a file, written out in an entry that leaves it |
//! | `verbatim.rs` | entries copied between files as text, [`same_entry`] |
//! | `plain.rs` | [`plain()`]: BibTeX text without braces and accent commands |
//!
//! # Example
//!
//! ```
//! use decker_science::bib::{BibFile, BibSource};
//!
//! let bib = BibFile::parse("@book{knuth1984, title = {The {\\TeX}book}, author = {Donald E. Knuth}, year = 1984}");
//! let knuth = bib.entry("knuth1984").expect("the entry was just read");
//! assert_eq!(knuth.first_author(), "Knuth");
//! assert_eq!(knuth.get("year"), Some("1984"));
//!
//! // To change a file, a `BibSource`: it writes the entry that changed, and nothing else.
//! let mut source = BibSource::parse("% mine\n@misc{note, year = 1984}\n");
//! assert!(source.remove("note"));
//! assert_eq!(source.text(), "% mine\n");
//! ```

mod attached;
mod classic;
mod file_names;
mod identity;
mod import;
mod keys;
mod keywords;
#[cfg(test)]
mod keywords_tests;
mod merge;
mod parse;
mod patterns;
mod personal;
mod plain;
mod render;
mod ris;
mod rules;
mod source;
mod spelled;
mod strings;
#[cfg(test)]
mod tests;
mod typst;
mod verbatim;

pub use attached::AttachedFile;
pub use file_names::{
    file_name_by, file_parts, folders_by, is_file_pattern, is_folder_pattern, safe_name, FILE_PATTERNS,
};
pub use identity::{duplicates, Known};
pub use import::{Duplicate, DuplicateReason, ImportReport};
pub use keys::bib_keys;
pub use keywords::{count_keywords, fold, keywords_of, near_duplicates, normal_form, Keywords};
pub use merge::{Followed, MergedEntries};
pub use patterns::{is_key_pattern, key_by, KeyClash, KeyRule, KEY_PARTS, KEY_PATTERN, KEY_PATTERNS};
pub use personal::{is_private, PRIVATE_FIELDS};
pub use plain::plain;
pub use source::BibSource;
pub use spelled::{edition_words, style_needs_words};
pub use strings::Abbreviations;
pub use verbatim::{same_content, same_entry};

/// One field of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BibField {
    /// The name of the field, in lower case: `author`, `title`…
    pub name: String,
    /// Its value, without the braces or quotes around it.
    pub value: String,
    /// Whether the value is written as it is, without braces: a number, a `@string`
    /// name, a concatenation.
    pub raw: bool,
}

/// One entry of a bibliography: a book, an article…
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BibEntry {
    /// The entry type, lower case (`article`, `book`…).
    pub kind: String,
    /// The key the entry is cited by.
    pub key: String,
    /// The fields, in file order.
    pub fields: Vec<BibField>,
}

impl BibEntry {
    /// The value of the field `name`, if the entry has it.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|field| field.name == name).map(|field| field.value.as_str())
    }

    /// Sets the field `name` to `value`, adding it at the end when the entry has none.
    pub fn set(&mut self, name: &str, value: &str) {
        match self.fields.iter_mut().find(|field| field.name == name) {
            Some(field) => field.value = value.to_string(),
            None => self.fields.push(BibField { name: name.to_string(), value: value.to_string(), raw: false }),
        }
    }

    /// The family name of the first author (or editor), without braces or accent
    /// commands.
    ///
    /// ```
    /// use decker_science::bib::BibEntry;
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("author", "Lamport, Leslie and Knuth, Donald");
    /// assert_eq!(entry.first_author(), "Lamport");
    /// entry.set("author", "Jan {van der Berg}");
    /// assert_eq!(entry.first_author(), "van der Berg");
    /// ```
    pub fn first_author(&self) -> String {
        let people = self.get("author").or_else(|| self.get("editor")).unwrap_or("");
        family_name(people.split(" and ").next().unwrap_or("").trim())
    }

    /// The family names of the authors (the editors when there is no author), without
    /// braces or accent commands, in order.
    ///
    /// ```
    /// use decker_science::bib::BibEntry;
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("author", "Lamport, Leslie and Donald E. Knuth");
    /// assert_eq!(entry.authors(), ["Lamport", "Knuth"]);
    /// ```
    pub fn authors(&self) -> Vec<String> {
        let people = self.get("author").or_else(|| self.get("editor")).unwrap_or("");
        people.split(" and ").map(str::trim).filter(|name| !name.is_empty()).map(family_name).collect()
    }

    /// The authors as a sentence names them: "Knuth", "Knuth and Lamport", "Knuth et al."; empty without
    /// authors or editors. `and` is the word between two names, in the language of the sentence.
    ///
    /// ```
    /// use decker_science::bib::BibEntry;
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("author", "Lamport, Leslie and Knuth, Donald");
    /// assert_eq!(entry.named("et"), "Lamport et Knuth");
    /// // BibTeX writes "and others" for the authors that are not listed.
    /// entry.set("author", "Lamport, Leslie and others");
    /// assert_eq!(entry.named("and"), "Lamport et al.");
    /// ```
    pub fn named(&self, and: &str) -> String {
        let names = self.authors();
        match names.iter().map(String::as_str).collect::<Vec<&str>>().as_slice() {
            [] => String::new(),
            [one] => (*one).to_string(),
            [one, two] if *two != "others" => format!("{one} {and} {two}"),
            [one, ..] => format!("{one} et al."),
        }
    }

    /// Whether a sentence names both authors, as in "Lamport and Knuth", and neither is a company with "&" in its
    /// name.
    pub fn has_two_authors(&self) -> bool {
        let names = self.authors();
        names.len() == 2 && names[1] != "others" && !names.iter().any(|name| name.contains('&'))
    }

    /// Where the work appeared: the journal, the book or the series, as plain text.
    pub fn container(&self) -> String {
        let name = ["journal", "journaltitle", "booktitle", "series", "school", "institution", "publisher"]
            .iter()
            .find_map(|field| self.get(field).filter(|value| !value.trim().is_empty()))
            .unwrap_or("");
        plain(name)
    }

    /// Which thesis the entry is, in the words the lists print: "Doctoral dissertation", "Master's thesis", or those
    /// of its `type`. `None` when it is no thesis.
    pub fn thesis(&self) -> Option<String> {
        let own = self.get("type").map(str::trim).filter(|kind| !kind.is_empty());
        let is_master = match (self.kind.as_str(), own) {
            ("phdthesis" | "mastersthesis" | "thesis", Some(own)) if !["phdthesis", "mathesis"].contains(&own) => {
                return Some(own.to_string());
            }
            ("phdthesis", None) | ("thesis", None | Some("phdthesis")) => false,
            ("mastersthesis", _) | ("thesis", _) => true,
            ("phdthesis", Some(own)) => own == "mathesis",
            _ => return None,
        };
        Some(String::from(if is_master { "Master's thesis" } else { "Doctoral dissertation" }))
    }

    /// The year of the entry: the digits of its `year`, else the first four of its
    /// `date`; empty without either.
    pub fn year(&self) -> String {
        let written = self.get("year").or_else(|| self.get("date")).unwrap_or("");
        written.chars().filter(char::is_ascii_digit).take(4).collect()
    }
}

/// The family name in one name of a list of authors: "Family, Given", "Given Family" or
/// "Given {von Family}", without braces or accent commands.
fn family_name(first: &str) -> String {
    let family = match first.split_once(',') {
        // "Family, Given".
        Some((family, _)) => family.trim(),
        // "Given {von Family}": a braced name is one word. In "Paul Erd{\H{o}}s" the braces are those
        // of an accent, inside a word.
        None if first.ends_with('}') && (first.starts_with('{') || first.contains(" {")) => {
            first[first.rfind(" {").unwrap_or(0)..].trim()
        }
        // "Given Family", "Given van der Family": a word in small letters starts the family name.
        None => {
            let starts = first.match_indices(' ').map(|(at, _)| at + 1);
            let small = |at: &usize| first[*at..].chars().next().is_some_and(char::is_lowercase);
            let last = first.rfind(' ').map_or(0, |at| at + 1);
            &first[starts.clone().find(small).unwrap_or(last)..]
        }
    };
    plain(family)
}

/// The entries of a BibTeX file, for whoever only reads them: to complete a key, to typeset.
/// What stands between them is not here; [`BibSource`] has it, and is what changes a file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BibFile {
    /// What was read, in file order.
    entries: Vec<BibEntry>,
}

impl BibFile {
    /// The entries, in file order.
    ///
    /// `impl Iterator<Item = &BibEntry>` says "something that hands out entries one by
    /// one" without naming its exact type: use it in a `for` loop, or `.collect()` it.
    pub fn entries(&self) -> impl Iterator<Item = &BibEntry> {
        self.entries.iter()
    }

    /// The entry of key `key`.
    pub fn entry(&self, key: &str) -> Option<&BibEntry> {
        self.entries().find(|entry| entry.key == key)
    }
}

/// The usual entry types, each with its required fields and its common ones.
pub const TYPES: [(&str, &[&str], &[&str]); 12] = [
    ("article", &["author", "title", "journal", "year"], &["volume", "number", "pages", "month", "doi", "url"]),
    ("book", &["author", "title", "publisher", "year"], &["editor", "volume", "series", "address", "edition", "isbn"]),
    ("inproceedings", &["author", "title", "booktitle", "year"], &["editor", "pages", "publisher", "address", "doi"]),
    (
        "incollection",
        &["author", "title", "booktitle", "publisher", "year"],
        &["editor", "pages", "chapter", "address"],
    ),
    ("inbook", &["author", "title", "chapter", "publisher", "year"], &["editor", "pages", "volume", "address"]),
    ("phdthesis", &["author", "title", "school", "year"], &["address", "month", "url"]),
    ("mastersthesis", &["author", "title", "school", "year"], &["address", "month", "url"]),
    ("techreport", &["author", "title", "institution", "year"], &["number", "address", "month", "url"]),
    ("proceedings", &["title", "year"], &["editor", "publisher", "address", "volume", "series"]),
    ("unpublished", &["author", "title", "note"], &["year", "month", "url"]),
    ("online", &["title", "url"], &["author", "year", "urldate", "note"]),
    ("misc", &[], &["author", "title", "howpublished", "year", "month", "note", "url"]),
];

/// The required fields of an entry type (none for an unknown type).
///
/// `&'static` marks text that is part of the program itself and so lives as long as it
/// runs: the names come from [`TYPES`].
///
/// ```
/// assert_eq!(decker_science::bib::required("proceedings"), ["title", "year"]);
/// assert!(decker_science::bib::required("patent").is_empty());
/// ```
pub fn required(kind: &str) -> &'static [&'static str] {
    TYPES.iter().find(|(name, _, _)| *name == kind).map_or(&[], |(_, required, _)| *required)
}

/// What can be wrong with a change asked of a [`BibSource`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BibError {
    /// The key holds a character BibTeX or a citation could not read.
    #[error("{0:?} is not a usable key: no space, comma, brace or quote")]
    UnusableKey(String),
    /// Another entry has the key.
    #[error("the key {0} is already used")]
    KeyUsed(String),
    /// The entry has no type (`article`, `book`…).
    #[error("an entry needs a type")]
    NoType,
    /// A field with a brace that does not close, or was not opened.
    #[error("the braces of the field {0} do not pair up: every {{ needs a }}")]
    Unbalanced(String),
    /// No entry has the key.
    #[error("there is no entry with the key {0}")]
    NoSuchKey(String),
    /// A CSL-JSON text that is not valid JSON, or not a list of entries.
    #[error("this is not CSL-JSON: {0}")]
    NotCsl(String),
}
