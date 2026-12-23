//! Changing a bibliography: adding, replacing, removing and merging entries, and what is
//! wrong with the entries it has.

use std::collections::HashSet;

use super::{required, BibEntry, BibError, BibFile, BibItem};

/// The characters a key cannot hold: they end a key or mean something else in BibTeX, in
/// LaTeX or in a citation.
const NOT_IN_A_KEY: &str = ",{}()\"#%'=~\\";

/// One thing wrong with an entry of a bibliography.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibProblem {
    /// The key of the entry.
    pub key: String,
    /// What is wrong with it.
    pub message: String,
}

/// Whether `key` can be a key: not empty, no space and none of [`NOT_IN_A_KEY`].
pub(super) fn is_usable_key(key: &str) -> bool {
    !key.is_empty() && !key.chars().any(|c| c.is_whitespace() || NOT_IN_A_KEY.contains(c))
}

/// Whether the braces of a value pair up: a value whose braces do not would swallow the rest of
/// the file, whatever is written around it.
pub(super) fn is_balanced(value: &str) -> bool {
    let mut depth = 0i32;
    value.chars().all(|c| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        depth >= 0
    }) && depth == 0
}

/// A text from elsewhere (an abstract, a title) without the braces that do not pair up.
pub(super) fn balanced(text: &str) -> String {
    if is_balanced(text) {
        return text.to_string();
    }
    text.chars().filter(|c| !"{}".contains(*c)).collect::<String>().trim().to_string()
}

impl BibEntry {
    /// The fields the entry type requires that the entry lacks or leaves empty. A book
    /// may have an editor instead of an author, a date instead of a year; biblatex calls
    /// the journal `journaltitle`.
    ///
    /// ```
    /// use decker_science::BibFile;
    ///
    /// let bib = BibFile::parse("@book{b, editor = {E}, title = {T}, year = 2001}");
    /// assert_eq!(bib.entry("b").map(|entry| entry.missing()), Some(vec!["publisher".to_string()]));
    /// ```
    pub fn missing(&self) -> Vec<String> {
        let has = |name: &str| self.get(name).is_some_and(|value| !value.trim().is_empty());
        let mut out = vec![];
        for name in required(&self.kind) {
            let alternative = match *name {
                "author" => has("editor"),
                "year" => has("date"),
                "journal" => has("journaltitle"),
                _ => false,
            };
            if !has(name) && !alternative {
                out.push((*name).to_string());
            }
        }
        out
    }
}

impl BibFile {
    /// A key no entry has: `base`, else `basea`, `baseb`…
    pub fn free_key(&self, base: &str) -> String {
        if self.entry(base).is_none() {
            return base.to_string();
        }
        let mut candidates = ('a'..='z').map(|letter| format!("{base}{letter}"));
        candidates.find(|key| self.entry(key).is_none()).unwrap_or_else(|| format!("{base}-new"))
    }

    /// Adds `entry`, or replaces the entry of key `old` with it (keeping its place). An
    /// `old` that no entry has adds the entry at the end.
    ///
    /// ```
    /// use decker_science::bib::{BibEntry, BibError, BibFile};
    ///
    /// let mut bib = BibFile::default();
    /// let entry = BibEntry { kind: "misc".into(), key: "note".into(), fields: vec![] };
    /// bib.put(None, entry.clone())?;
    /// assert_eq!(bib.put(None, entry), Err(BibError::KeyUsed("note".into())));
    /// # Ok::<(), BibError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`BibError::UnusableKey`] when the key is empty or holds a space, a comma, a brace
    /// or a quote; [`BibError::KeyUsed`] when another entry has it; [`BibError::NoType`]
    /// when the entry has no type. The file is then unchanged.
    pub fn put(&mut self, old: Option<&str>, entry: BibEntry) -> Result<(), BibError> {
        let key = entry.key.trim();
        if !is_usable_key(key) {
            return Err(BibError::UnusableKey(key.to_string()));
        }
        if old != Some(key) && self.entry(key).is_some() {
            return Err(BibError::KeyUsed(key.to_string()));
        }
        let entry = BibEntry { key: key.to_string(), kind: entry.kind.trim().to_lowercase(), fields: entry.fields };
        if entry.kind.is_empty() {
            return Err(BibError::NoType);
        }
        let is_old = |item: &&mut BibItem| matches!(item, BibItem::Entry(e) if Some(e.key.as_str()) == old);
        match self.items.iter_mut().find(is_old) {
            Some(slot) => *slot = BibItem::Entry(entry),
            None => self.items.push(BibItem::Entry(entry)),
        }
        Ok(())
    }

    /// Removes the entries of key `key`, and says whether there was one.
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|item| !matches!(item, BibItem::Entry(entry) if entry.key == key));
        self.items.len() != before
    }

    /// Adds the entries of BibTeX `text` (pasted, or another file's); an entry whose key
    /// is taken, or missing, gets a free one. Returns the keys added. What is not an
    /// entry in `text` is left out.
    pub fn merge(&mut self, text: &str) -> Vec<String> {
        let mut added = vec![];
        for item in BibFile::parse(text).items {
            let BibItem::Entry(mut entry) = item else { continue };
            let base = if entry.key.is_empty() { entry.suggested_key() } else { entry.key.clone() };
            entry.key = self.free_key(&base);
            added.push(entry.key.clone());
            self.items.push(BibItem::Entry(entry));
        }
        added
    }

    /// What is wrong with the entries: a key used twice, a field its type requires that
    /// is missing.
    ///
    /// ```
    /// use decker_science::BibFile;
    ///
    /// let problems = BibFile::parse("@book{b, editor = {E}, title = {T}, year = 2001}").problems();
    /// assert_eq!(problems.len(), 1);
    /// assert_eq!((problems[0].key.as_str(), problems[0].message.as_str()), ("b", "publisher is missing"));
    /// ```
    pub fn problems(&self) -> Vec<BibProblem> {
        let mut out = vec![];
        let mut seen = HashSet::new();
        for entry in self.entries() {
            let mut problem = |message: String| out.push(BibProblem { key: entry.key.clone(), message });
            if !seen.insert(entry.key.as_str()) {
                problem("the key is used twice".to_string());
            }
            for name in entry.missing() {
                problem(format!("{name} is missing"));
            }
        }
        out
    }
}
