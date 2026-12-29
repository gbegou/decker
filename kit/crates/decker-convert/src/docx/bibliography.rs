//! Citations and the list of entries cited: their text (`crate::cited`) as runs, each citation linked to
//! its work in the list. The bookmarks are numbered in the order of the list, by which the import knows what a range
//! such as `[1–4]` cites.

use std::collections::HashMap;

use decker_text::Citation;

use super::markup::{bookmark_name, paragraph, plain_run, style};
use super::Writer;

/// The name of the bookmark of each entry cited, in the list.
pub(super) fn bookmarks(cited: &[String]) -> HashMap<String, String> {
    let named = |(rank, key): (usize, &String)| (key.clone(), bookmark_name("_Cite", key, rank + 1));
    cited.iter().enumerate().map(named).collect()
}

impl Writer<'_> {
    /// A citation, as text, each entry cited linked to its place in the list.
    pub(super) fn citation(&mut self, citation: &Citation) -> String {
        for key in self.bibliography.unknown(citation) {
            let message = format!("The entry {key} is not in the bibliography: the citation key is written instead.");
            self.warn("docx.citation", message);
        }
        let mut out = String::new();
        for piece in self.bibliography.citation(citation) {
            let bookmark = piece.key.and_then(|key| self.cite_bookmarks.get(&key).cloned());
            out.push_str(&match bookmark {
                Some(bookmark) => self.link_styled(&bookmark, &piece.text, &piece.style),
                None => self.styled(&piece.text, &piece.style),
            });
        }
        out
    }

    /// The list of the entries cited, under its title: numbered in the order of their first
    /// citation, or sorted by author and year.
    pub(super) fn bibliography(&mut self) -> String {
        self.listed = true;
        let list = self.bibliography.list();
        if list.is_empty() {
            return String::new();
        }
        // The title is a heading without a number, as in Typst's output.
        let properties = format!("{}<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>", style("Heading1"));
        let mut out = paragraph(&properties, &plain_run("", &self.layout.words.references));
        for entry in list {
            let mut content = String::new();
            for (words, look) in &entry.mark {
                content.push_str(&self.styled(words.trim_end(), look));
            }
            if !entry.mark.is_empty() {
                content.push_str("<w:r><w:tab/></w:r>");
            }
            for (words, look) in &entry.pieces {
                content.push_str(&self.styled(words, look));
            }
            let bookmark = self.cite_bookmarks.get(&entry.key).cloned().unwrap_or_default();
            let id = self.next_id();
            let marked = format!(
                "<w:bookmarkStart w:id=\"{id}\" w:name=\"{bookmark}\"/>{content}<w:bookmarkEnd w:id=\"{id}\"/>"
            );
            out.push_str(&paragraph(&style("Bibliography"), &marked));
        }
        out
    }
}
