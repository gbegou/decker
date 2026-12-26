//! A bibliography file that is edited without being rewritten.
//!
//! [`BibFile`](super::BibFile) keeps what a file means; this keeps what it says. A
//! [`BibSource`] holds the text of the file in pieces: entries, and the text between them
//! (comments, `@string`, `@preamble`, blank lines), each exactly as written. An edit
//! touches the entries it concerns and nothing else, so what the owner of the file wrote
//! by hand, or another program wrote, comes back byte for byte. Even an entry that is
//! changed keeps the text of its fields that did not change.
//!
//! ```
//! use decker_science::bib::BibSource;
//!
//! let text = "% mine\r\n@string{j = \"J. Fluid Mech.\"}\r\n@Article( a1,\r\n  title = \"One\",\r\n  year = 2001\r\n)\r\n";
//! let mut source = BibSource::parse(text);
//! assert_eq!(source.text(), text, "reading changes nothing");
//! let mut entry = source.entry("a1").cloned().expect("the entry is there");
//! entry.set("title", "Two");
//! source.put(Some("a1"), entry)?;
//! assert_eq!(source.text(), text.replace("\"One\"", "\"Two\""));
//! # Ok::<(), decker_science::BibError>(())
//! ```

use super::parse::{scan, Read, Scanned};
use super::render::{render, Style};
use super::rules::{is_balanced, is_usable_key};
use super::{BibEntry, BibError};

/// One piece of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Piece {
    /// Text between entries, exactly as written.
    Gap(String),
    /// An entry, with its text.
    Entry {
        /// The text of the entry.
        source: String,
        /// What was read of it.
        read: Read,
    },
}

/// A bibliography file as text, in pieces.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BibSource {
    /// The pieces, in file order. Their texts joined are the file.
    pub(super) pieces: Vec<Piece>,
    /// The line ending of the file.
    pub(super) eol: String,
}

impl BibSource {
    /// Reads a file's text. Reading never fails: what is not an entry is kept as text.
    pub fn parse(text: &str) -> BibSource {
        let pieces = scan(text)
            .into_iter()
            .map(|piece| match piece {
                Scanned::Gap(text) => Piece::Gap(text),
                Scanned::Entry { source, read } => Piece::Entry { source, read },
            })
            .collect();
        BibSource { pieces, eol: Style::of_file(text).eol }
    }

    /// The text of the file: what was read, with the edits made since.
    pub fn text(&self) -> String {
        let texts = self.pieces.iter().map(|piece| match piece {
            Piece::Gap(text) | Piece::Entry { source: text, .. } => text.as_str(),
        });
        texts.collect()
    }

    /// The entries, in file order.
    pub fn entries(&self) -> impl Iterator<Item = &BibEntry> {
        self.pieces.iter().filter_map(|piece| match piece {
            Piece::Entry { read, .. } => Some(&read.entry),
            Piece::Gap(_) => None,
        })
    }

    /// The first words of what starts like an entry and cannot be read as one (a brace that
    /// never closes, a comment inside it). It is kept in the file as it is.
    pub fn unread(&self) -> Vec<String> {
        let gaps = self.pieces.iter().filter_map(|piece| match piece {
            Piece::Gap(text) => Some(text.as_str()),
            Piece::Entry { .. } => None,
        });
        let starts = |line: &&str| {
            let kind: String = line.chars().skip(1).take_while(char::is_ascii_alphabetic).collect();
            let known = ["string", "preamble", "comment"].contains(&kind.to_lowercase().as_str());
            line.starts_with('@')
                && !kind.is_empty()
                && !known
                && line[1 + kind.len()..].trim_start().starts_with(['{', '('])
        };
        gaps.flat_map(str::lines)
            .map(str::trim_start)
            .filter(starts)
            .map(|line| line.chars().take(60).collect())
            .collect()
    }

    /// The first entry of key `key`.
    pub fn entry(&self, key: &str) -> Option<&BibEntry> {
        self.entries().find(|entry| entry.key == key)
    }

    /// A key no entry has: `base`, else `basea`, `baseb`…
    pub fn free_key(&self, base: &str) -> String {
        if self.entry(base).is_none() {
            return base.to_string();
        }
        let mut candidates = ('a'..='z').map(|letter| format!("{base}{letter}"));
        candidates.find(|key| self.entry(key).is_none()).unwrap_or_else(|| format!("{base}-new"))
    }

    /// The place of the first entry of key `key` among the pieces.
    fn place(&self, key: &str) -> Option<usize> {
        self.pieces.iter().position(|piece| matches!(piece, Piece::Entry { read, .. } if read.entry.key == key))
    }

    /// Adds `entry`, or replaces the entry of key `old` with it, in the same place. An
    /// entry that is the same as the one it replaces is not rewritten. Fields left empty
    /// are dropped. An `old` that no entry has adds the entry at the end.
    ///
    /// # Errors
    ///
    /// [`BibError::UnusableKey`] when the key is empty or holds a space, a comma, a brace
    /// or a quote; [`BibError::KeyUsed`] when another entry has it; [`BibError::NoType`]
    /// when the entry has no type; [`BibError::Unbalanced`] when a brace of a field has no
    /// pair. The file is then unchanged.
    pub fn put(&mut self, old: Option<&str>, entry: BibEntry) -> Result<(), BibError> {
        let key = entry.key.trim().to_string();
        if !is_usable_key(&key) {
            return Err(BibError::UnusableKey(key));
        }
        if old != Some(key.as_str()) && self.entry(&key).is_some() {
            return Err(BibError::KeyUsed(key));
        }
        let kind = entry.kind.trim().to_lowercase();
        if kind.is_empty() {
            return Err(BibError::NoType);
        }
        if let Some(field) = entry.fields.iter().find(|field| !is_balanced(&field.value)) {
            return Err(BibError::Unbalanced(field.name.clone()));
        }
        let entry = BibEntry { key, kind, fields: entry.fields };
        let file_style = Style { eol: self.eol.clone(), ..Style::of_file("") };
        match old.and_then(|old| self.place(old)) {
            Some(at) => self.replace_at(at, &entry, &file_style),
            None => self.append(&entry, &file_style),
        }
        Ok(())
    }

    /// Writes `entry` in the place of the entry at `at`, unless nothing changed.
    fn replace_at(&mut self, at: usize, entry: &BibEntry, file_style: &Style) {
        let Piece::Entry { source, read } = &self.pieces[at] else { return };
        let kept = BibEntry {
            fields: entry.fields.iter().filter(|field| !field.value.trim().is_empty()).cloned().collect(),
            ..entry.clone()
        };
        if kept == read.entry {
            return;
        }
        let style = Style::of_entry(file_style, source, read);
        let (text, read) = render(Some(read), entry, &style);
        self.pieces[at] = Piece::Entry { source: text, read };
    }

    /// Adds an entry written new at the end, after an empty line.
    fn append(&mut self, entry: &BibEntry, style: &Style) {
        let (text, read) = render(None, entry, style);
        self.append_text(text, read);
    }

    /// Adds an entry whose text is given at the end, after an empty line, followed by a
    /// line break.
    pub(super) fn append_text(&mut self, source: String, read: Read) {
        let before = self.text();
        let breaks = before.chars().rev().take_while(|c| *c == '\n' || *c == '\r').filter(|c| *c == '\n').count();
        let wanted = if before.is_empty() { 0 } else { 2usize.saturating_sub(breaks) };
        let gap = self.eol.repeat(wanted);
        if !gap.is_empty() {
            self.pieces.push(Piece::Gap(gap));
        }
        self.pieces.push(Piece::Entry { source, read });
        self.pieces.push(Piece::Gap(self.eol.clone()));
    }

    /// Removes the first entry of key `key`, with the empty lines that followed it, and
    /// says whether there was one. What is around it stays.
    pub fn remove(&mut self, key: &str) -> bool {
        let Some(at) = self.place(key) else { return false };
        self.pieces.remove(at);
        if let Some(Piece::Gap(next)) = self.pieces.get_mut(at) {
            *next = next.trim_start_matches(['\r', '\n']).to_string();
        }
        true
    }

    /// Gives the entry `key` the key `new`, and the `crossref` of other entries that
    /// named it with it. Returns how many entries were changed.
    ///
    /// # Errors
    ///
    /// As [`BibSource::put`]; and [`BibError::NoSuchKey`] when no entry has the key.
    pub fn rename(&mut self, key: &str, new: &str) -> Result<usize, BibError> {
        let mut entry = self.entry(key).cloned().ok_or_else(|| BibError::NoSuchKey(key.to_string()))?;
        entry.key = new.to_string();
        self.put(Some(key), entry)?;
        let mut changed = 1;
        let referring: Vec<BibEntry> = self
            .entries()
            .filter(|entry| ["crossref", "xref"].iter().any(|name| entry.get(name) == Some(key)))
            .cloned()
            .collect();
        for mut other in referring {
            for name in ["crossref", "xref"] {
                if other.get(name) == Some(key) {
                    other.set(name, new);
                }
            }
            let at = other.key.clone();
            self.put(Some(&at), other)?;
            changed += 1;
        }
        Ok(changed)
    }

    /// Adds a copy of the entry `key` under a free key (`key` and a letter), at the end.
    /// Returns the new key.
    ///
    /// # Errors
    ///
    /// [`BibError::NoSuchKey`] when no entry has the key.
    pub fn duplicate(&mut self, key: &str) -> Result<String, BibError> {
        let mut entry = self.entry(key).cloned().ok_or_else(|| BibError::NoSuchKey(key.to_string()))?;
        entry.key = self.free_key(key);
        let new = entry.key.clone();
        self.put(None, entry)?;
        Ok(new)
    }
}
