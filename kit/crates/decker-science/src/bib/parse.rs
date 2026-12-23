//! Reading a BibTeX file.
//!
//! The reader is forgiving: it looks for `@type{key, field = value, …}` and keeps
//! everything else as it is. An entry that cannot be read to its end (a brace never
//! closed) is kept as text too, and the reading goes on after its `@type`, so that one
//! broken entry hides no other.

use super::{BibEntry, BibField, BibFile, BibItem};

/// An entry as it was written, with the pieces of its text a rewrite can reuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Read {
    /// The entry.
    pub entry: BibEntry,
    /// The start of its text, up to the key: `@Article{`.
    pub head: String,
    /// The text of each field as written, in the order of `entry.fields`: `author  = {Knuth}`.
    pub fields: Vec<String>,
}

/// A piece of a file, with its text exactly as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Scanned {
    /// Text between entries (comments, `@string`, blank lines), exactly as written.
    Gap(String),
    /// An entry with its text.
    Entry {
        /// The text of the entry, from its `@` to its closing brace.
        source: String,
        /// What was read of it.
        read: Read,
    },
}

/// A place in the text being read.
///
/// The `'a` says that the parser borrows the text: what it gives back are slices of that
/// text, valid as long as the text is.
struct Parser<'a> {
    /// The whole text.
    text: &'a str,
    /// Where the reading is, in bytes from the start. Always between two characters.
    at: usize,
}

impl<'a> Parser<'a> {
    /// The next character, without moving.
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    /// The next character, moving past it.
    fn bump(&mut self) -> Option<char> {
        // `?` on an `Option`: at the end of the text there is no character, and the
        // function gives `None` back at once.
        let c = self.peek()?;
        // A character takes one to four bytes in UTF-8.
        self.at += c.len_utf8();
        Some(c)
    }

    /// Moves past spaces and line breaks.
    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    /// The characters up to a space or one of `stop`.
    fn word(&mut self, stop: &str) -> &'a str {
        let start = self.at;
        while self.peek().is_some_and(|c| !c.is_whitespace() && !stop.contains(c)) {
            self.bump();
        }
        &self.text[start..self.at]
    }

    /// The text up to the delimiter `close` matching the one just opened, moving past
    /// it. Braces inside are counted, and a character after a backslash is skipped, so
    /// that `{a {b} \} c}` is read whole. `None` when the text ends first.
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

    /// A field value: `{…}`, `"…"`, a number, a macro, or several joined by `#`. Gives
    /// the value and whether it is kept as written ([`BibField::raw`]).
    fn value(&mut self) -> Option<(String, bool)> {
        let start = self.at;
        let mut parts = 0;
        // The text of the last part when it was braced or quoted.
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
                    if self.word(",}#)").is_empty() {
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
        // A value on several lines is the same value in a file of Windows; `render.rs` writes it
        // with the line ends of the file.
        let lines = |text: &str| text.replace("\r\n", "\n");
        match single {
            Some(text) if parts == 1 => Some((lines(&text), false)),
            _ => Some((lines(self.text[start..self.at].trim()), true)),
        }
    }

    /// An entry after its `@kind`: `{key, name = value, …}`, or the same between
    /// parentheses. `None` when it cannot be read to its end.
    fn entry(&mut self, start: usize, kind: &str) -> Option<Read> {
        self.skip_space();
        let close = match self.bump()? {
            '{' => '}',
            '(' => ')',
            _ => return None,
        };
        self.skip_space();
        let head = self.text[start..self.at].to_string();
        let key = self.word(",})").to_string();
        let mut entry = BibEntry { kind: kind.to_lowercase(), key, fields: vec![] };
        let mut fields = vec![];
        loop {
            self.skip_space();
            match self.peek()? {
                ',' => {
                    self.bump();
                }
                c if c == close => {
                    self.bump();
                    return Some(Read { entry, head, fields });
                }
                _ => {
                    let field_start = self.at;
                    let name = self.word("=,})").to_lowercase();
                    self.skip_space();
                    if self.bump()? != '=' || name.is_empty() {
                        return None;
                    }
                    let (value, raw) = self.value()?;
                    fields.push(self.text[field_start..self.at].trim_end().to_string());
                    entry.fields.push(BibField { name, value, raw });
                }
            }
        }
    }

    /// Moves past the body of an `@comment`, `@string` or `@preamble`, which is kept as
    /// written.
    fn skip_body(&mut self) {
        self.skip_space();
        match self.bump() {
            Some('{') => {
                self.balanced('}');
            }
            Some('(') => {
                self.balanced(')');
            }
            _ => {}
        }
    }
}

/// Adds the text between two entries to `items`, without the space around it; nothing
/// when there is only space.
fn keep(items: &mut Vec<BibItem>, between: &str) {
    let chunk = between.trim();
    if !chunk.is_empty() {
        items.push(BibItem::Verbatim(chunk.to_string()));
    }
}

/// Cuts a file's text into entries and the text between them, which together give the
/// text back exactly.
pub(super) fn scan(text: &str) -> Vec<Scanned> {
    let mut parser = Parser { text, at: 0 };
    let mut pieces = vec![];
    // Where the text not yet given to a piece starts.
    let mut gap_from = 0;
    while let Some(found) = text[parser.at..].find('@') {
        let start = parser.at + found;
        parser.at = start + 1;
        let kind = parser.word("{(").to_string();
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphabetic()) {
            // An `@` in a text (an e-mail address): not an entry.
            continue;
        }
        if matches!(kind.to_lowercase().as_str(), "comment" | "string" | "preamble") {
            parser.skip_body();
            continue;
        }
        let body = parser.at;
        match parser.entry(start, &kind) {
            Some(read) => {
                if gap_from < start {
                    pieces.push(Scanned::Gap(text[gap_from..start].to_string()));
                }
                pieces.push(Scanned::Entry { source: text[start..parser.at].to_string(), read });
                gap_from = parser.at;
            }
            // Not an entry after all: it stays in the text kept as it is, and the
            // search goes on right after its `@kind`.
            None => parser.at = body,
        }
    }
    if gap_from < text.len() {
        pieces.push(Scanned::Gap(text[gap_from..].to_string()));
    }
    pieces
}

impl BibFile {
    /// Reads a `.bib` file's text. What cannot be read as an entry is kept as it is, so
    /// reading never fails.
    ///
    /// ```
    /// use decker_science::bib::{BibFile, BibItem};
    ///
    /// let bib = BibFile::parse("% a comment\n@misc{note, title = {A note}, year = 2020}");
    /// assert_eq!(bib.items[0], BibItem::Verbatim("% a comment".into()));
    /// let note = bib.entry("note").expect("the entry was just read");
    /// assert_eq!(note.get("title"), Some("A note"));
    /// assert!(note.fields[1].raw, "a number without braces is kept as written");
    /// ```
    pub fn parse(text: &str) -> BibFile {
        let mut items = vec![];
        for piece in scan(text) {
            match piece {
                Scanned::Gap(between) => keep(&mut items, &between),
                Scanned::Entry { read, .. } => items.push(BibItem::Entry(read.entry)),
            }
        }
        BibFile { items }
    }
}
