//! The keywords of entries: reading the `keywords` field, comparing two spellings, and
//! changing a keyword in every entry of a file.
//!
//! A BibTeX `keywords` field is one text, `turbulence, boundary layer`, with commas or
//! semicolons between the words. The owner keeps one library file and wants one set of
//! keywords, so this module answers three questions: what are the keywords of an entry
//! ([`Keywords`]), are two spellings the same word ([`fold`] for suggestions, [`normal_form`]
//! for near-duplicates), and how is a keyword renamed, merged or deleted over a whole file
//! ([`BibSource::change_keyword`]). Only the entries that have the keyword are written again,
//! and they keep the separator their file uses.
//!
//! ```
//! use decker_science::bib::{BibSource, Keywords};
//!
//! let mut source = BibSource::parse("@misc{a, keywords = {Flow; Boundary layer}}\n@misc{b, title = {T}}\n");
//! assert_eq!(Keywords::parse("Flow; Boundary layer").items, ["Flow", "Boundary layer"]);
//! assert_eq!(source.change_keyword("Flow", Some("Fluid flow")), 1);
//! assert!(source.text().contains("keywords = {Fluid flow; Boundary layer}"));
//! assert!(source.text().ends_with("@misc{b, title = {T}}\n"), "untouched entries stay as written");
//! ```

use std::collections::BTreeMap;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use super::source::BibSource;
use super::{BibEntry, BibError};

/// The separator used when nothing in a file shows which one it prefers.
const DEFAULT_SEPARATOR: &str = ", ";

/// The keywords of one entry, and how the file separates them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keywords {
    /// The keywords, trimmed, in the order written, empty ones left out.
    pub items: Vec<String>,
    /// What stands between two keywords: `, ` or `; ` or whatever the file used.
    pub separator: String,
}

impl Keywords {
    /// Reads the value of a `keywords` field. Commas and semicolons inside braces do not
    /// separate (`{Navier, Stokes}` is one keyword). The separator is the first one found
    /// with the spaces after it; a single keyword has the default one.
    pub fn parse(value: &str) -> Keywords {
        let mut items = Vec::new();
        let mut separator = None;
        let mut depth = 0usize;
        let mut current = String::new();
        let mut chars = value.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' | ';' if depth == 0 => {
                    if separator.is_none() {
                        let mut sep = c.to_string();
                        while let Some(space) = chars.next_if(|next| *next == ' ' || *next == '\t') {
                            sep.push(space);
                        }
                        separator = Some(sep);
                    }
                    items.push(std::mem::take(&mut current));
                    continue;
                }
                _ => {}
            }
            current.push(c);
        }
        items.push(current);
        let items = items.into_iter().map(|item| item.trim().to_string()).filter(|item| !item.is_empty()).collect();
        Keywords { items, separator: separator.unwrap_or_else(|| DEFAULT_SEPARATOR.to_string()) }
    }

    /// The value of the field: the keywords joined with the separator.
    pub fn join(&self) -> String {
        self.items.join(&self.separator)
    }
}

/// A text without capitals or accents, for matching what someone types against the
/// keywords there are: `Écoulement` and `ecoulement` fold to the same text.
pub fn fold(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

/// A keyword reduced so that spellings of one idea are equal: folded, hyphens, underscores
/// and runs of spaces as one space, and a plural `s` dropped from words of four letters
/// or more (`flows` and `flow`, `Boundary-Layers` and `boundary layer`).
pub fn normal_form(text: &str) -> String {
    let folded = fold(text).replace(['-', '_', '\u{2010}', '\u{2011}'], " ");
    let words = folded.split_whitespace().map(|word| match word.strip_suffix('s') {
        Some(stem) if stem.chars().count() >= 3 && !stem.ends_with('s') => stem,
        _ => word,
    });
    words.collect::<Vec<_>>().join(" ")
}

/// The keywords of `entries`, each with how many entries have it, spelled as written (so
/// `Flow` and `flow` are two rows). Ordered by folded text, then by spelling.
pub fn count_keywords<'a>(entries: impl Iterator<Item = &'a BibEntry>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in entries {
        let mut seen = Vec::new();
        for keyword in keywords_of(entry).items {
            if !seen.contains(&keyword) {
                *counts.entry(keyword.clone()).or_default() += 1;
                seen.push(keyword);
            }
        }
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| fold(&a.0).cmp(&fold(&b.0)).then_with(|| a.0.cmp(&b.0)));
    rows
}

/// The groups of spellings in `counts` that [`normal_form`] makes one: each group has two
/// or more spellings, the most used first (the likely one to keep).
pub fn near_duplicates(counts: &[(String, usize)]) -> Vec<Vec<String>> {
    let mut groups: BTreeMap<String, Vec<&(String, usize)>> = BTreeMap::new();
    for row in counts {
        groups.entry(normal_form(&row.0)).or_default().push(row);
    }
    let mut found: Vec<Vec<String>> = groups
        .into_values()
        .filter(|group| group.len() > 1)
        .map(|mut group| {
            group.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            group.into_iter().map(|row| row.0.clone()).collect()
        })
        .collect();
    found.sort();
    found
}

/// The keywords of an entry; none when it has no `keywords` field.
pub fn keywords_of(entry: &BibEntry) -> Keywords {
    Keywords::parse(entry.get("keywords").unwrap_or(""))
}

impl BibSource {
    /// The separator the file uses between keywords: that of the first entry that has two
    /// or more, or `, `.
    pub fn keyword_separator(&self) -> String {
        for entry in self.entries() {
            let keywords = keywords_of(entry);
            if keywords.items.len() > 1 {
                return keywords.separator;
            }
        }
        DEFAULT_SEPARATOR.to_string()
    }

    /// Renames the keyword `from` to `to` in every entry that has it (`to` of `None`
    /// deletes it). An entry that already has `to` just loses `from`. Returns how many entries
    /// were written again; the others are not touched, nor is the text of their fields.
    pub fn change_keyword(&mut self, from: &str, to: Option<&str>) -> usize {
        let from = from.trim();
        let to = to.map(str::trim).filter(|to| !to.is_empty());
        let has = |entry: &&BibEntry| keywords_of(entry).items.iter().any(|keyword| keyword == from);
        let wanted: Vec<BibEntry> = self.entries().filter(has).cloned().collect();
        let mut changed = 0;
        for mut entry in wanted {
            let mut keywords = keywords_of(&entry);
            let mut items: Vec<String> = Vec::new();
            for item in keywords.items {
                let item = if item == from { to.map(str::to_string) } else { Some(item) };
                if let Some(item) = item.filter(|item| !items.contains(item)) {
                    items.push(item);
                }
            }
            keywords.items = items;
            entry.set("keywords", &keywords.join());
            let key = entry.key.clone();
            if self.put(Some(&key), entry).is_ok() {
                changed += 1;
            }
        }
        changed
    }

    /// Sets the keywords of the entry `key`; none removes the field. The entry is not written
    /// again when they are already those.
    ///
    /// # Errors
    ///
    /// [`BibError::NoSuchKey`] when no entry has the key.
    pub fn set_keywords(&mut self, key: &str, items: &[String]) -> Result<(), BibError> {
        let mut entry = self.entry(key).cloned().ok_or_else(|| BibError::NoSuchKey(key.to_string()))?;
        let mut keywords = keywords_of(&entry);
        let old = keywords.items.clone();
        if old.len() < 2 {
            keywords.separator = self.keyword_separator();
        }
        keywords.items = items.iter().map(|item| item.trim().to_string()).filter(|item| !item.is_empty()).collect();
        if keywords.items == old {
            return Ok(());
        }
        entry.set("keywords", &keywords.join());
        self.put(Some(key), entry)
    }
}
