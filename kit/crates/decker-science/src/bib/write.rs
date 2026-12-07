//! Writing a BibTeX file.

use std::fmt::Write as _;

use super::{BibEntry, BibFile, BibItem};

/// Adds an entry to `out`: one field per line, the `=` signs under each other.
fn write_entry(out: &mut String, entry: &BibEntry) {
    let _ = writeln!(out, "@{}{{{},", entry.kind, entry.key);
    // The width of the longest field name, in bytes: names are ASCII in practice.
    let width = entry.fields.iter().map(|field| field.name.len()).max().unwrap_or(0);
    // A field left empty is not written.
    for field in entry.fields.iter().filter(|field| !field.value.trim().is_empty()) {
        let value = if field.raw { field.value.clone() } else { format!("{{{}}}", field.value) };
        // `{:width$}` pads the name with spaces up to `width` characters.
        let _ = writeln!(out, "  {:width$} = {value},", field.name);
    }
    out.push_str("}\n\n");
}

impl BibFile {
    /// The file's text: entries one field per line, the rest as it was, an empty line
    /// between items.
    ///
    /// ```
    /// use decker_science::BibFile;
    ///
    /// let bib = BibFile::parse("@Book(knuth, title=\"The book\", year=1984)");
    /// assert_eq!(bib.write(), "@book{knuth,\n  title = {The book},\n  year  = 1984,\n}\n");
    /// ```
    pub fn write(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            match item {
                BibItem::Verbatim(text) => {
                    out.push_str(text);
                    out.push_str("\n\n");
                }
                BibItem::Entry(entry) => write_entry(&mut out, entry),
            }
        }
        // One line break at the end, whatever the last item left.
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }
}
