//! What a person keeps about an entry for themselves: their summary, and the PDF on their
//! disk.
//!
//! Both are fields of the entry, so that the library stays one file which other programs read:
//!
//! - the **summary** is the field `comment`. JabRef shows it as the comments of the entry, in
//!   several lines and in Markdown; Zotero imports it as a note; no bibliography style prints
//!   it. A summary that is there already as `annotation`, `annote` (what Zotero exports) or
//!   `review` is read, and written again, where it is;
//! - the **file** is the field `file`, in the form JabRef and Zotero write: `name:path:type`,
//!   several of them separated by semicolons.
//!
//! They are the person's own ([`PRIVATE_FIELDS`]): a copy of an entry for a document leaves
//! them behind ([`BibSource::public_text`]), and a copy that comes back does not wipe them
//! ([`BibSource::take_text`]). The abstract of the publisher is another field, `abstract`.

use super::source::{BibSource, Piece};
use super::{BibEntry, BibError};

/// The fields where a summary may be, the one written first.
const SUMMARY_FIELDS: [&str; 4] = ["comment", "annotation", "annote", "review"];

/// The fields that stay in the person's library when an entry is copied into a document.
pub const PRIVATE_FIELDS: [&str; 5] = ["comment", "annotation", "annote", "review", "file"];

/// Whether a field is the person's own.
#[must_use]
pub fn is_private(field: &str) -> bool {
    PRIVATE_FIELDS.contains(&field)
}

/// The fields programs write for themselves: who added the entry, when, in which group.
const TRACES: [&str; 9] = [
    "owner",
    "timestamp",
    "username",
    "creationdate",
    "modificationdate",
    "date-added",
    "date-modified",
    "groups",
    "local-url",
];

/// Whether a field is one a program keeps for itself.
fn is_trace(field: &str) -> bool {
    TRACES.contains(&field) || field.starts_with("bdsk-") || field.starts_with("__")
}

/// The `@preamble{…}` of what stands between two entries: titles may use the commands it defines.
fn commands(gap: &str) -> Option<&str> {
    let start = gap.to_ascii_lowercase().find("@preamble")?;
    let mut depth = 0_usize;
    for (at, sign) in gap[start..].char_indices() {
        match sign {
            '{' => depth += 1,
            '}' if depth == 1 => return Some(&gap[start..=start + at]),
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

impl BibEntry {
    /// The field the summary of this entry is in, or goes to.
    #[must_use]
    pub fn summary_field(&self) -> &'static str {
        let has = |name: &&&str| self.get(name).is_some_and(|value| !value.trim().is_empty());
        SUMMARY_FIELDS.iter().find(has).unwrap_or(&SUMMARY_FIELDS[0])
    }

    /// The person's summary, empty when there is none.
    #[must_use]
    pub fn summary(&self) -> &str {
        self.get(self.summary_field()).unwrap_or("").trim()
    }

    /// The paths of the files attached to the entry, as written, PDF files first.
    ///
    /// ```
    /// use decker_science::bib::BibEntry;
    ///
    /// let mut entry = BibEntry::default();
    /// entry.set("file", ":papers/tide.pdf:PDF;Notes:C\\:\\\\me\\\\tide.txt:Text");
    /// assert_eq!(entry.files(), ["papers/tide.pdf", "C:\\me\\tide.txt"]);
    /// entry.set("file", "/home/me/tide.pdf");
    /// assert_eq!(entry.files(), ["/home/me/tide.pdf"]);
    /// ```
    #[must_use]
    pub fn files(&self) -> Vec<String> {
        let value = self.get("file").unwrap_or("");
        let mut files: Vec<String> = split(value, ';').iter().filter_map(|one| path_of(one)).collect();
        files.sort_by_key(|path| !path.to_lowercase().ends_with(".pdf"));
        files
    }

    /// Attaches a PDF, given by its path. The other files stay.
    pub fn attach(&mut self, path: &str) {
        let one = format!(":{}:PDF", path.replace('\\', "\\\\").replace(':', "\\:").replace(';', "\\;"));
        let before = self.get("file").unwrap_or("").trim().to_string();
        let value = if before.is_empty() { one } else { format!("{before};{one}") };
        self.set("file", &value);
    }
}

/// Cuts a text at a sign, not where the sign has a backslash before it.
fn split(text: &str, sign: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut escaped = false;
    for c in text.chars() {
        if c == sign && !escaped {
            parts.push(String::new());
            continue;
        }
        escaped = c == '\\' && !escaped;
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
}

/// The path in one file of the field: `name:path:type`, or a bare path.
fn path_of(one: &str) -> Option<String> {
    let parts = split(one, ':');
    // `C:\papers\tide.pdf`, bare: the drive is not a name.
    let drive = parts.len() == 2 && parts[0].trim().len() == 1;
    let path = if parts.len() >= 2 && !drive { parts[1].as_str() } else { one };
    let mut plain = String::new();
    let mut chars = path.trim().chars().peekable();
    while let Some(c) = chars.next() {
        // A backslash before one of the signs of the field is only there for the field.
        match chars.peek() {
            Some(next) if c == '\\' && parts.len() >= 2 && ":;\\".contains(*next) && !drive => {
                plain.push(*next);
                chars.next();
            }
            _ => plain.push(c),
        }
    }
    (!plain.is_empty()).then_some(plain)
}

impl BibSource {
    /// The text of an entry for someone else, or for a document: as written, without the
    /// fields that are the person's own and with the abbreviations of the file written out. `None` when there is no such entry.
    #[must_use]
    pub fn public_text(&self, key: &str) -> Option<String> {
        let entry = self.entry(key)?;
        let text = self.entry_text(key)?;
        let mut shared = self.written_out(entry);
        shared.fields.retain(|field| !is_private(&field.name));
        if shared == *entry {
            return Some(text.to_string());
        }
        let mut alone = BibSource::parse(text);
        alone.put(Some(key), shared).ok()?;
        alone.entry_text(key).map(str::to_string)
    }

    /// The text of the file for somebody who must not learn whose it is: the entries without what the
    /// person and their program keep in them, and nothing of what stands between them (the comments, the
    /// folders of JabRef, "Created for …"), except commands the entries are written with.
    ///
    /// ```
    /// use decker_science::bib::BibSource;
    ///
    /// let file = BibSource::parse("%% Created for Ana\n@misc{tide, title = {Tides}, file = {/home/ana/tide.pdf}}\n");
    /// assert!(file.public().contains("Tides") && !file.public().to_lowercase().contains("ana"));
    /// ```
    #[must_use]
    pub fn public(&self) -> String {
        let mut text = String::new();
        for piece in &self.pieces {
            let kept = match piece {
                Piece::Gap(gap) => commands(gap).map(str::to_string),
                Piece::Entry { source, read } => self.entry_for_anybody(&read.entry, source),
            };
            if let Some(kept) = kept {
                text.push_str(kept.trim());
                text.push_str("\n\n");
            }
        }
        text
    }

    /// An entry without the fields a person or a program keeps for itself; `source` is its text.
    fn entry_for_anybody(&self, entry: &BibEntry, source: &str) -> Option<String> {
        let mut shared = self.written_out(entry);
        shared.fields.retain(|field| !is_private(&field.name) && !is_trace(&field.name));
        let mut alone = BibSource::parse(source);
        alone.put(Some(&entry.key), shared).ok()?;
        alone.entry_text(&entry.key).map(str::to_string)
    }

    /// Puts an entry given as text into the file, as [`BibSource::put_text`], keeping the
    /// person's own fields of the entry it takes the place of when the text has none.
    ///
    /// # Errors
    ///
    /// As [`BibSource::put_text`].
    pub fn take_text(&mut self, text: &str) -> Result<String, BibError> {
        let key = BibSource::parse(text).entries().next().map(|entry| entry.key.clone()).unwrap_or_default();
        let own: Vec<_> = self
            .entry(&key)
            .map(|entry| entry.fields.iter().filter(|field| is_private(&field.name)).cloned().collect())
            .unwrap_or_default();
        self.put_text(text)?;
        let missing = |entry: &BibEntry, name: &str| entry.get(name).is_none_or(|value| value.trim().is_empty());
        if let Some(mut entry) = self.entry(&key).cloned() {
            for field in own {
                if missing(&entry, &field.name) {
                    entry.fields.push(field);
                }
            }
            self.put(Some(&key), entry)?;
        }
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry of a library, with a summary, a file and a comment of the owner's hand.
    const MINE: &str = "@Article{tide,\n\ttitle = \"Tides\",\n\tcomment = {Read *this*.\n\nCompare [@wave].},\n\tfile = {:tide.pdf:PDF},\n\tyear = 2001\n}";

    #[test]
    fn a_document_gets_the_entry_without_what_is_the_persons() {
        let source = BibSource::parse(MINE);
        let text = source.public_text("tide").expect("there");
        assert!(text.starts_with("@Article{tide,\n\ttitle = \"Tides\""), "{text}");
        assert!(text.contains("year = 2001") && !text.contains("comment") && !text.contains("tide.pdf"), "{text}");
        let plain = "@misc{a, title={T}}";
        assert_eq!(BibSource::parse(plain).public_text("a").as_deref(), Some(plain));
    }

    #[test]
    fn a_summary_on_several_lines_takes_the_line_ends_of_the_file() {
        let mut source = BibSource::parse(&MINE.replace('\n', "\r\n"));
        let mut entry = source.entry("tide").cloned().expect("there");
        assert_eq!(entry.summary(), "Read *this*.\n\nCompare [@wave].");
        entry.set("comment", "One\nTwo");
        source.put(Some("tide"), entry).expect("written");
        assert!(source.text().contains("comment = {One\r\nTwo},\r\n") && !source.text().contains("\r\r"));
    }

    #[test]
    fn an_entry_that_comes_back_does_not_wipe_the_summary() {
        let mut source = BibSource::parse(MINE);
        source.take_text("@article{tide, title = {Tides at sea}, year = 2002}").expect("taken");
        let entry = source.entry("tide").expect("there");
        assert_eq!((entry.get("title"), entry.get("year")), (Some("Tides at sea"), Some("2002")));
        assert_eq!(entry.summary(), "Read *this*.\n\nCompare [@wave].");
        assert_eq!(entry.files(), ["tide.pdf"]);
    }

    #[test]
    fn a_summary_written_by_another_program_is_changed_where_it_is() {
        let entry = |text: &str| BibSource::parse(text).entries().next().cloned().expect("an entry");
        assert_eq!(entry("@misc{a, annote = {Good}}").summary_field(), "annote");
        assert_eq!(entry("@misc{a, annotation = {Good}, comment = { }}").summary(), "Good");
        assert_eq!(entry("@misc{a, title = {T}}").summary_field(), "comment");
    }

    #[test]
    fn a_second_pdf_is_added_after_the_first_and_odd_paths_come_back() {
        let mut entry = BibEntry::default();
        entry.attach("C:\\papers; old\\a.pdf");
        entry.attach("b.pdf");
        assert_eq!(entry.files(), ["C:\\papers; old\\a.pdf", "b.pdf"]);
        entry.set("file", "C:\\papers\\a.pdf");
        assert_eq!(entry.files(), ["C:\\papers\\a.pdf"]);
        entry.set("file", "");
        assert!(entry.files().is_empty());
    }
}
