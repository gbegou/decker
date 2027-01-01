//! The title block: the title, the authors with the numbers of their institutions, the
//! institutions, the address to write to, the date, the abstract and the keywords. Each
//! has a paragraph style of its own (Title, Author, Affiliation, Date, Abstract), which
//! a co-author can restyle in Word at once.

use super::markup::{plain_run, style};
use super::Writer;

/// The properties of a raised mark: the number of an institution, the star of the author
/// to write to.
const RAISED: &str = "<w:vertAlign w:val=\"superscript\"/>";

impl Writer<'_> {
    /// The paragraphs of the title block; empty for a document without one.
    pub(super) fn title_block(&mut self) -> String {
        if self.starts.is_some() {
            // A chapter alone starts with its own title.
            return String::new();
        }
        if self.layout.page.letter {
            // That of a letter is its subject, under the sender and the recipient.
            return String::new();
        }
        let meta = &self.document.meta;
        let mut out = String::new();
        if !meta.title.is_empty() {
            let content = self.text(&meta.title);
            out.push_str(&self.paragraph(&style("Title"), &content));
        }
        out.push_str(&self.authors());
        let meta = &self.document.meta;
        if !meta.date.trim().is_empty() {
            out.push_str(&self.paragraph(&style("Date"), &plain_run("", meta.date.trim())));
        }
        if !meta.summary.is_empty() {
            let word = plain_run("<w:b/>", &format!("{}. ", self.layout.words.summary));
            let content = self.text(&meta.summary);
            out.push_str(&self.paragraph(&style("Abstract"), &format!("{word}{content}")));
        }
        let meta = &self.document.meta;
        if !meta.keywords.is_empty() {
            let word = plain_run("<w:b/>", &format!("{}: ", self.layout.words.keywords));
            let content = plain_run("", &meta.keywords.join(", "));
            out.push_str(&self.paragraph(&style("Abstract"), &format!("{word}{content}")));
        }
        out
    }

    /// The subject line of a letter, which is the title of the document; empty without one.
    pub(super) fn subject(&mut self) -> String {
        let title = &self.document.meta.title;
        if title.is_empty() {
            return String::new();
        }
        let content = self.text(title);
        self.paragraph(&style("Subject"), &format!("{}{content}", plain_run("", &self.layout.words.letter.subject)))
    }

    /// The authors on one line, then their institutions and the address to write to, one
    /// per line. Institutions are numbered when there are several.
    fn authors(&mut self) -> String {
        let meta = &self.document.meta;
        if meta.authors.is_empty() {
            return String::new();
        }
        let several = meta.affiliations.len() > 1;
        let mut names = String::new();
        for (rank, author) in meta.authors.iter().enumerate() {
            if rank > 0 {
                names.push_str(&plain_run("", ", "));
            }
            names.push_str(&plain_run("", &author.name));
            let mut marks: Vec<String> = Vec::new();
            if several {
                // The ranks count from 0; readers count from 1.
                let known = author.affiliations.iter().filter(|rank| **rank < meta.affiliations.len());
                marks.extend(known.map(|rank| (rank + 1).to_string()));
            }
            if author.corresponding && !author.email.is_empty() {
                marks.push(String::from("*"));
            }
            names.push_str(&plain_run(RAISED, &marks.join(",")));
        }
        let mut out = self.paragraph(&style("Author"), &names);
        for (rank, affiliation) in meta.affiliations.iter().enumerate() {
            let mark = if several { plain_run(RAISED, &(rank + 1).to_string()) } else { String::new() };
            out.push_str(&self.paragraph(&style("Affiliation"), &format!("{mark}{}", plain_run("", affiliation))));
        }
        for author in meta.authors.iter().filter(|author| author.corresponding && !author.email.is_empty()) {
            let content = plain_run(RAISED, "*") + &plain_run("", &author.email);
            out.push_str(&self.paragraph(&style("Affiliation"), &content));
        }
        out
    }
}
