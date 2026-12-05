//! BibTeX files (`.bib`), read and written directly, for the bibliography
//! editor: entries with their type, key and fields in file order; what is
//! not an entry (`@string`, `@preamble`, `@comment`, text between entries)
//! is kept as it is, so that a file edited elsewhere (JabRef, by hand)
//! comes back with nothing lost.
//!
//! A field's value is kept without its outer braces or quotes. A value
//! that is not a single braced or quoted text (a number, a `@string` name,
//! a concatenation with `#`) is kept as written (`raw`).

use serde::{Deserialize, Serialize};

/// One field of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Field {
    /// Lower case.
    pub name: String,
    pub value: String,
    /// Written as it is, without braces: a number, a macro, a concatenation.
    #[serde(default)]
    pub raw: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Entry {
    /// The entry type, lower case (`article`, `book`…).
    pub kind: String,
    pub key: String,
    pub fields: Vec<Field>,
}

impl Entry {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|f| f.name == name).map(|f| f.value.as_str())
    }

    pub fn set(&mut self, name: &str, value: &str) {
        match self.fields.iter_mut().find(|f| f.name == name) {
            Some(f) => f.value = value.to_string(),
            None => self.fields.push(Field { name: name.to_string(), value: value.to_string(), raw: false }),
        }
    }

    /// The family name of the first author (or editor), without braces.
    pub fn first_author(&self) -> String {
        let people = self.get("author").or_else(|| self.get("editor")).unwrap_or("");
        let first = people.split(" and ").next().unwrap_or("").trim();
        let family = match first.split_once(',') {
            Some((family, _)) => family.trim(),
            // "Given von Family": a braced name is one word.
            None if first.ends_with('}') => first[first.rfind('{').unwrap_or(0)..].trim(),
            None => first.rsplit(' ').next().unwrap_or(""),
        };
        family.chars().filter(|c| !"{}\\\"'`^~".contains(*c)).collect()
    }

    /// A key from the first author and the year (`knuth1984`), ASCII only.
    pub fn suggested_key(&self) -> String {
        let author: String = self.first_author().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let year: String = self
            .get("year")
            .or_else(|| self.get("date"))
            .unwrap_or("")
            .chars()
            .filter(char::is_ascii_digit)
            .take(4)
            .collect();
        let key = format!("{}{year}", author.to_lowercase());
        if key.is_empty() {
            "entry".into()
        } else {
            key
        }
    }
}

/// A piece of a file: an entry, or text kept as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Entry(Entry),
    /// `@string{…}`, `@preamble{…}`, `@comment{…}`, comments between entries.
    Verbatim(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BibFile {
    pub items: Vec<Item>,
}

/// The usual entry types, with their required and their common fields.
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
pub fn required(kind: &str) -> &'static [&'static str] {
    TYPES.iter().find(|(k, _, _)| *k == kind).map(|(_, r, _)| *r).unwrap_or(&[])
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|c| c.is_whitespace()) {
            self.bump();
        }
    }

    fn word(&mut self, stop: &str) -> &'a str {
        let start = self.at;
        while self.peek().is_some_and(|c| !c.is_whitespace() && !stop.contains(c)) {
            self.bump();
        }
        &self.text[start..self.at]
    }

    /// The text up to the delimiter matching the one just opened.
    fn balanced(&mut self, close: char) -> Option<&'a str> {
        let start = self.at;
        let mut depth = 0usize;
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '{' => depth += 1,
                '}' if depth > 0 => depth -= 1,
                c if c == close && depth == 0 => return Some(&self.text[start..self.at - c.len_utf8()]),
                _ => {}
            }
        }
        None
    }

    /// A field value: `{…}`, `"…"`, a number, a macro, or several joined by `#`.
    fn value(&mut self) -> Option<(String, bool)> {
        let start = self.at;
        let mut parts = 0;
        let mut single: Option<String>;
        loop {
            self.skip_space();
            match self.peek()? {
                '{' => {
                    self.bump();
                    single = Some(self.balanced('}')?.to_string());
                }
                '"' => {
                    self.bump();
                    single = Some(self.balanced('"')?.to_string());
                }
                _ => {
                    let w = self.word(",}#)");
                    if w.is_empty() {
                        return None;
                    }
                    single = None;
                }
            }
            parts += 1;
            self.skip_space();
            if self.peek() == Some('#') {
                self.bump();
            } else {
                break;
            }
        }
        match single {
            Some(text) if parts == 1 => Some((text, false)),
            _ => Some((self.text[start..self.at].trim().to_string(), true)),
        }
    }

    /// An entry after its `@kind`: `{key, name = value, …}`.
    fn entry(&mut self, kind: &str) -> Option<Entry> {
        self.skip_space();
        let close = match self.bump()? {
            '{' => '}',
            '(' => ')',
            _ => return None,
        };
        self.skip_space();
        let key = self.word(",})").to_string();
        let mut entry = Entry { kind: kind.to_lowercase(), key, fields: vec![] };
        loop {
            self.skip_space();
            match self.peek()? {
                ',' => {
                    self.bump();
                }
                c if c == close => {
                    self.bump();
                    return Some(entry);
                }
                _ => {
                    let name = self.word("=,})").to_lowercase();
                    self.skip_space();
                    if self.bump()? != '=' || name.is_empty() {
                        return None;
                    }
                    let (value, raw) = self.value()?;
                    entry.fields.push(Field { name, value, raw });
                }
            }
        }
    }
}

impl BibFile {
    /// Reads a `.bib` file's text. What cannot be read as an entry is kept
    /// as it is.
    pub fn parse(text: &str) -> BibFile {
        let mut p = Parser { text, at: 0 };
        let mut items = vec![];
        let mut verbatim_from = 0;
        let flush = |items: &mut Vec<Item>, from: usize, to: usize| {
            let chunk = text[from..to].trim();
            if !chunk.is_empty() {
                items.push(Item::Verbatim(chunk.to_string()));
            }
        };
        while let Some(i) = text[p.at..].find('@') {
            let start = p.at + i;
            p.at = start + 1;
            let kind = p.word("{(").to_string();
            let lower = kind.to_lowercase();
            if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            if matches!(lower.as_str(), "comment" | "string" | "preamble") {
                // Kept as written: skip its body.
                p.skip_space();
                match p.bump() {
                    Some('{') => {
                        p.balanced('}');
                    }
                    Some('(') => {
                        p.balanced(')');
                    }
                    _ => {}
                }
                continue;
            }
            let body = p.at;
            match p.entry(&kind) {
                Some(entry) => {
                    flush(&mut items, verbatim_from, start);
                    items.push(Item::Entry(entry));
                    verbatim_from = p.at;
                }
                None => p.at = body,
            }
        }
        flush(&mut items, verbatim_from, text.len());
        BibFile { items }
    }

    /// The file's text: entries one field per line, the rest as it was.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            match item {
                Item::Verbatim(text) => {
                    out.push_str(text);
                    out.push_str("\n\n");
                }
                Item::Entry(e) => {
                    out.push_str(&format!("@{}{{{},\n", e.kind, e.key));
                    let width = e.fields.iter().map(|f| f.name.len()).max().unwrap_or(0);
                    for f in e.fields.iter().filter(|f| !f.value.trim().is_empty()) {
                        let value = if f.raw { f.value.clone() } else { format!("{{{}}}", f.value) };
                        out.push_str(&format!("  {:width$} = {value},\n", f.name));
                    }
                    out.push_str("}\n\n");
                }
            }
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.items.iter().filter_map(|i| match i {
            Item::Entry(e) => Some(e),
            Item::Verbatim(_) => None,
        })
    }

    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries().find(|e| e.key == key)
    }

    /// A key no entry has: `base`, else `basea`, `baseb`…
    pub fn free_key(&self, base: &str) -> String {
        if self.entry(base).is_none() {
            return base.to_string();
        }
        ('a'..='z')
            .map(|c| format!("{base}{c}"))
            .find(|k| self.entry(k).is_none())
            .unwrap_or_else(|| format!("{base}-new"))
    }

    /// Adds `entry`, or replaces the entry `old` with it (keeping its place).
    /// The key must be free and usable.
    pub fn put(&mut self, old: Option<&str>, entry: Entry) -> Result<(), String> {
        let key = entry.key.trim();
        if key.is_empty() || key.chars().any(|c| c.is_whitespace() || ",{}()\"#%'=~\\".contains(c)) {
            return Err(format!("{key:?} is not a usable key: no space, comma, brace or quote"));
        }
        if old != Some(key) && self.entry(key).is_some() {
            return Err(format!("the key {key} is already used"));
        }
        let entry = Entry { key: key.to_string(), kind: entry.kind.trim().to_lowercase(), ..entry };
        if entry.kind.is_empty() {
            return Err("an entry needs a type".into());
        }
        let at = old.and_then(|o| self.items.iter().position(|i| matches!(i, Item::Entry(e) if e.key == o)));
        match at {
            Some(i) => self.items[i] = Item::Entry(entry),
            None => self.items.push(Item::Entry(entry)),
        }
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|i| !matches!(i, Item::Entry(e) if e.key == key));
        self.items.len() != before
    }

    /// Adds the entries of BibTeX `text` (pasted, or another file's); an
    /// entry whose key is taken, or missing, gets a free one. Returns the
    /// keys added.
    pub fn merge(&mut self, text: &str) -> Vec<String> {
        let mut added = vec![];
        for mut e in BibFile::parse(text).items.into_iter().filter_map(|i| match i {
            Item::Entry(e) => Some(e),
            Item::Verbatim(_) => None,
        }) {
            let base = if e.key.is_empty() { e.suggested_key() } else { e.key.clone() };
            e.key = self.free_key(&base);
            added.push(e.key.clone());
            self.items.push(Item::Entry(e));
        }
        added
    }

    /// What is wrong with the entries, as (key, message).
    pub fn problems(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        for e in self.entries() {
            if !seen.insert(e.key.as_str()) {
                out.push((e.key.clone(), "the key is used twice".to_string()));
            }
            let has = |name: &str| e.get(name).is_some_and(|v| !v.trim().is_empty());
            for name in required(&e.kind) {
                // A book may have an editor instead of an author; a date instead of a year.
                let alternative = match *name {
                    "author" => has("editor"),
                    "year" => has("date"),
                    "journal" => has("journaltitle"),
                    _ => false,
                };
                if !has(name) && !alternative {
                    out.push((e.key.clone(), format!("{name} is missing")));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"% My references
@string{jfm = "Journal of Fluid Mechanics"}

@Article{lamport1986,
  author  = {Lamport, Leslie and {van der Berg}, Jan},
  title   = "A {LaTeX} title, with \"quotes\"",
  journal = jfm,
  year    = 1986,
  pages   = {1--10}
}

@comment{jabref-meta: databaseType:bibtex;}

@book(knuth1984, title={The {\TeX}book}, author={Donald E. Knuth}, year={1984}, publisher={Addison} # "-Wesley")
"#;

    #[test]
    fn a_file_reads_edits_and_writes_back() {
        let mut bib = BibFile::parse(SAMPLE);
        let keys: Vec<&str> = bib.entries().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["lamport1986", "knuth1984"]);
        let lamport = bib.entry("lamport1986").unwrap();
        assert_eq!(lamport.kind, "article");
        assert_eq!(lamport.get("title"), Some(r#"A {LaTeX} title, with \"quotes\""#));
        let journal = lamport.fields.iter().find(|f| f.name == "journal").unwrap();
        assert!(journal.raw && journal.value == "jfm", "a macro stays a macro");
        assert_eq!(lamport.first_author(), "Lamport");
        let knuth = bib.entry("knuth1984").unwrap();
        assert_eq!(knuth.first_author(), "Knuth");
        assert_eq!(knuth.suggested_key(), "knuth1984");
        assert!(knuth.fields.iter().any(|f| f.name == "publisher" && f.raw), "a concatenation is kept as written");
        // What is not an entry survives a round trip.
        let written = bib.write();
        assert!(written
            .starts_with("% My references\n@string{jfm = \"Journal of Fluid Mechanics\"}\n\n@article{lamport1986,\n"));
        assert!(written.contains("@comment{jabref-meta: databaseType:bibtex;}"));
        assert!(written.contains("  journal = jfm,\n") && written.contains("  year    = 1986,\n"));
        assert_eq!(BibFile::parse(&written), bib, "{written}");
        // Editing.
        let mut e = bib.entry("knuth1984").unwrap().clone();
        e.set("edition", "2");
        e.key = "knuth".into();
        bib.put(Some("knuth1984"), e).unwrap();
        assert_eq!(bib.entries().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["lamport1986", "knuth"], "in place");
        assert!(
            bib.put(None, Entry { kind: "misc".into(), key: "knuth".into(), fields: vec![] }).is_err(),
            "a taken key"
        );
        assert!(bib.put(None, Entry { kind: "misc".into(), key: "a b".into(), fields: vec![] }).is_err());
        let added = bib.merge("@misc{knuth, title={Other}}\n@article{, author={Doe, Jane}, year={2020}}");
        assert_eq!(added, ["knutha", "doe2020"]);
        assert!(bib.remove("knutha") && !bib.remove("nothing"));
    }

    #[test]
    fn what_is_not_an_entry_is_kept_and_hides_no_entry() {
        // An entry that never closes, text with an `@`, an entry without fields, then a good one.
        let text = "Contact: me@example.org\n\n@article{broken, title = {never closed\n\n@misc{bare}\n\n@book{good, title = {Fine}, year = 2001}\n";
        let bib = BibFile::parse(text);
        let keys: Vec<&str> = bib.entries().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["bare", "good"]);
        let written = bib.write();
        assert!(written.contains("me@example.org") && written.contains("@article{broken, title = {never closed"));
        assert_eq!(BibFile::parse(&written), bib, "{written}");
        // Nothing to read: nothing, and a file of one line.
        assert_eq!(BibFile::parse("").items, []);
        assert_eq!(BibFile::parse("").write(), "\n");
        for garbage in ["@", "@article", "@article{", "@article{k,", "@article{k, a", "@article{k, a =", "@a{k, a = {é"]
        {
            let bib = BibFile::parse(garbage);
            assert_eq!(bib.entries().count(), 0, "{garbage}");
            assert_eq!(bib.write().trim(), garbage, "kept as written");
        }
        // The same key twice is reported, and a merge never makes one.
        let mut twice = BibFile::parse("@misc{a, title={1}}\n@misc{a, title={2}}\n");
        assert_eq!(twice.problems(), [("a".to_string(), "the key is used twice".to_string())]);
        assert_eq!(twice.merge("@misc{a, title={3}}"), ["aa"]);
        // An entry is replaced under its own key, and an unknown `old` adds it.
        let entry = |key: &str| Entry { kind: " Misc ".into(), key: key.into(), fields: vec![] };
        twice.put(Some("aa"), entry("aa")).unwrap();
        twice.put(Some("nothing"), entry("zz")).unwrap();
        assert_eq!(twice.entry("zz").unwrap().kind, "misc");
        assert!(twice.put(None, Entry { kind: " ".into(), ..entry("yy") }).is_err(), "an entry needs a type");
        assert!(twice.put(None, entry("")).is_err());
    }

    #[test]
    fn problems_name_missing_fields() {
        let bib = BibFile::parse("@article{a, title={T}, author={X}, date={2020}}\n@book{b, editor={E}, title={T}}");
        let problems = bib.problems();
        assert_eq!(
            problems,
            [
                ("a".to_string(), "journal is missing".to_string()),
                ("b".to_string(), "publisher is missing".to_string()),
                ("b".to_string(), "year is missing".to_string())
            ]
        );
    }
}
