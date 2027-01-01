//! The title block: the title, the authors and their institutions, the date, the
//! abstract and the keywords, written after `\begin{document}`.
//!
//! Each journal writes it its own way. The way is not here but in the journal's record
//! (`decker-layout`, [`decker_layout::TitleBlock`]): templates of LaTeX with holes,
//! which this file fills. Only the form of `article`, which numbers the institutions
//! only when there are several, is written by code ([`Writer::article_people`]).

use std::fmt::Write as _;

use decker_doc::{BlockId, Diagnostic, Place, ENCLOSURES, PLACE_DATE, RECIPIENT, SIGNATURE};
use decker_layout::{fill, AuthorsForm, TitleBlock};

use super::{escape, Writer};

/// The texts of the title block, already LaTeX.
struct Front {
    /// The title; empty for none.
    title: String,
    /// The notes of the title.
    notes: Vec<String>,
    /// The date, as the document gives it.
    date: String,
    /// The abstract; empty for none.
    summary: String,
    /// The keywords, each escaped.
    keywords: Vec<String>,
}

impl Writer<'_> {
    /// The title, the authors and the abstract: the lines after `\begin{document}`.
    /// Empty for a document that has none of them.
    pub(super) fn title(&mut self) -> String {
        if self.layout.page.letter {
            // That of a letter is its subject, under the sender and the recipient.
            return String::new();
        }
        let shape = &self.layout.latex_class.journal().title_block;
        let front = self.front();
        let mut chunks: Vec<String> = Vec::new();
        // The lines up to `\maketitle`, which come only with a title.
        let mut head: Vec<String> = Vec::new();
        let titled = !front.title.is_empty();
        if titled {
            head.push(shape.begin.clone());
            head.push(fill(&shape.title, &[&front.title]));
            let notes = front.notes.iter().zip(1..);
            head.extend(notes.map(|(note, rank): (_, usize)| fill(&shape.title_note_text, &[note, &rank.to_string()])));
            head.push(self.people(shape));
            if !shape.date.is_empty() {
                head.push(fill(&shape.date, &[&escape(&front.date)]));
            }
        }
        let summary = self.summary(shape, &front);
        if shape.abstract_first {
            head.extend(summary.iter().cloned());
        }
        if titled {
            head.push(shape.end.clone());
            head.push(shape.maketitle.clone());
        }
        head.retain(|line| !line.is_empty());
        if !head.is_empty() {
            chunks.push(head.join("\n"));
        }
        if !shape.abstract_first {
            chunks.extend(summary);
        }
        chunks.iter().map(|chunk| format!("{chunk}\n\n")).collect()
    }

    /// The subject line of a letter, which is the title of the document; empty without one.
    pub(super) fn subject(&mut self) -> String {
        let title = &self.document.meta.title;
        if title.is_empty() {
            return String::new();
        }
        let content = self.text(title, BlockId(0));
        format!("\\bigskip\\noindent\\textbf{{{}{content}}}\\bigskip\n\n", escape(&self.layout.words.letter.subject))
    }

    /// A part of a letter in its place: on the right half of the page for some, in French.
    pub(super) fn letter_part(&self, part: &str, text: &str) -> String {
        let words = &self.layout.words.letter;
        let before = if part == SIGNATURE { "\\vspace{3\\baselineskip}" } else { "\\bigskip" };
        if words.at_right && [RECIPIENT, PLACE_DATE, SIGNATURE].contains(&part) {
            return format!(
                "{before}\\noindent\\hspace*{{0.5\\linewidth}}%\n\\begin{{minipage}}[t]{{0.5\\linewidth}}\\raggedright\n{text}\n\\end{{minipage}}\\bigskip"
            );
        }
        let word = if part == ENCLOSURES { escape(&words.enclosures) } else { String::new() };
        format!("{before}\\noindent {word}{text}\\bigskip")
    }

    /// The texts of the title block, made LaTeX.
    fn front(&mut self) -> Front {
        let meta = &self.document.meta;
        let (title, summary) = (meta.title.clone(), meta.summary.clone());
        let date = meta.date.clone();
        let keywords = meta.keywords.iter().map(|word| escape(word)).collect();
        // Their diagnostics, if any, are about the first block: the title is before it.
        let block = self.document.blocks().first().map_or(decker_doc::BlockId(0), |block| block.id);
        self.title_notes = Some(Vec::new());
        let title = if title.is_empty() { String::new() } else { self.text(&title, block) };
        let notes = self.title_notes.take().unwrap_or_default();
        let shape = &self.layout.latex_class.journal().title_block;
        if !notes.is_empty() && shape.title_note.is_empty() && shape.title_note_text.is_empty() {
            let message = "The class of this journal prints no footnote of the title: it was left out.";
            let hint = "Put it in the acknowledgments.";
            self.diagnostics
                .push(Diagnostic::warning("latex.title-note", Place::Block(block), message).with_hint(hint));
        }
        let summary = if summary.is_empty() { String::new() } else { self.text(&summary, block) };
        Front { title, notes, date, summary, keywords }
    }

    /// The abstract and the keywords, as the journal places them: one chunk for each,
    /// or the keywords inside the abstract. Empty when the document has neither.
    fn summary(&self, shape: &TitleBlock, front: &Front) -> Vec<String> {
        let keywords = if front.keywords.is_empty() {
            String::new()
        } else if shape.keywords.is_empty() {
            // The way of `article`: a line that starts with the word, in the language.
            let word = escape(&self.layout.words.keywords);
            format!("\\noindent\\textbf{{{word}}} {}", front.keywords.join(", "))
        } else {
            fill(&shape.keywords, &[&front.keywords.join(&shape.keyword_separator)])
        };
        let mut chunks = Vec::new();
        if shape.keywords_in_abstract {
            if !front.summary.is_empty() || !keywords.is_empty() {
                chunks.push(fill(&shape.summary, &[&front.summary, &keywords]));
            }
            return chunks;
        }
        if !front.summary.is_empty() {
            chunks.push(fill(&shape.summary, &[&front.summary, ""]));
        }
        if !keywords.is_empty() {
            chunks.push(keywords);
        }
        chunks
    }

    /// The authors and their institutions, in the form of the journal.
    fn people(&self, shape: &TitleBlock) -> String {
        let meta = &self.document.meta;
        if meta.authors.is_empty() {
            return String::new();
        }
        let (authors, affiliations) = match shape.form {
            AuthorsForm::Article => return self.article_people(),
            AuthorsForm::Each => (self.each_author(shape), String::new()),
            AuthorsForm::Listed => self.listed_authors(shape),
        };
        without_blank_lines(&fill(&shape.people, &[&authors, &affiliations, &self.running_authors()]))
    }

    /// The names of the authors as the top of a page has them.
    fn running_authors(&self) -> String {
        match self.document.meta.authors.as_slice() {
            [] => String::new(),
            [one] => escape(&one.name),
            [one, two] => format!("{} and {}", escape(&one.name), escape(&two.name)),
            [first, ..] => format!("{} \\emph{{et al.}}", escape(&first.name)),
        }
    }

    /// The form `each`: every author, followed by their institutions.
    fn each_author(&self, shape: &TitleBlock) -> String {
        let meta = &self.document.meta;
        let mut entries = Vec::new();
        for author in &meta.authors {
            let mut entry = self.author_entry(shape, author, "");
            for rank in &author.affiliations {
                if let Some(affiliation) = meta.affiliations.get(*rank) {
                    let _ = write!(entry, "\n{}", fill(&shape.affiliation, &[&escape(affiliation), ""]));
                }
            }
            entries.push(entry);
        }
        fill(&shape.authors, &[&entries.join(&shape.author_separator)])
    }

    /// The form `listed`: the authors marked with the numbers of their institutions,
    /// then the institutions. Gives the authors and the institutions apart.
    fn listed_authors(&self, shape: &TitleBlock) -> (String, String) {
        let meta = &self.document.meta;
        // The ranks count from 0; readers count from 1.
        let mark = |ranks: &[usize]| {
            let numbers: Vec<String> = ranks.iter().map(|rank| (rank + 1).to_string()).collect();
            if numbers.is_empty() {
                String::new()
            } else {
                fill(&shape.mark, &[&numbers.join(",")])
            }
        };
        let entries: Vec<String> =
            meta.authors.iter().map(|author| self.author_entry(shape, author, &mark(&author.affiliations))).collect();
        let authors = fill(&shape.authors, &[&entries.join(&shape.author_separator)]);
        let listed: Vec<String> = meta
            .affiliations
            .iter()
            .enumerate()
            .map(|(rank, affiliation)| fill(&shape.affiliation, &[&escape(affiliation), &mark(&[rank])]))
            .collect();
        if listed.is_empty() {
            return (authors, String::new());
        }
        (authors, fill(&shape.affiliations, &[&listed.join(&shape.affiliation_separator)]))
    }

    /// One author, with the mark of their institutions and their e-mail address, as the
    /// template `author` writes them.
    fn author_entry(&self, shape: &TitleBlock, author: &decker_doc::Author, mark: &str) -> String {
        let email = if author.email.is_empty() { String::new() } else { fill(&shape.email, &[&escape(&author.email)]) };
        without_blank_lines(&fill(&shape.author, &[&escape(&author.name), mark, &email]))
    }

    /// The authors in the way of `article`, for `\maketitle`: each with the numbers of
    /// their institutions, and the institutions under them. These lines are what every
    /// class reads.
    fn article_people(&self) -> String {
        let meta = &self.document.meta;
        let numbered = meta.affiliations.len() > 1;
        let mut names = Vec::new();
        for author in &meta.authors {
            let mut name = escape(&author.name);
            if numbered && !author.affiliations.is_empty() {
                // The ranks count from 0; readers count from 1.
                let ranks: Vec<String> = author.affiliations.iter().map(|rank| (rank + 1).to_string()).collect();
                let _ = write!(name, "\\textsuperscript{{{}}}", ranks.join(","));
            }
            if !author.email.is_empty() {
                let _ = write!(name, "\\thanks{{\\texttt{{{}}}}}", escape(&author.email));
            }
            names.push(name);
        }
        let mut lines: Vec<String> = Vec::new();
        for (rank, affiliation) in meta.affiliations.iter().enumerate() {
            let mark = if numbered { format!("\\textsuperscript{{{}}}", rank + 1) } else { String::new() };
            // Smaller than the names. Each line of `\author` is a cell of a table, and
            // a size lasts to the end of its cell: it is said again on each line.
            lines.push(format!("\\small {mark}{}", escape(affiliation)));
        }
        let mut out = format!("\\author{{{}", names.join(" \\and "));
        if !lines.is_empty() {
            // Under the names: `\\` starts a line inside `\author`.
            let _ = write!(out, "\\\\[1ex]\n  {}", lines.join("\\\\\n  "));
        }
        out.push('}');
        out
    }
}

/// The text without its lines that are empty or only spaces: those a template leaves
/// when a hole has nothing to fill it (an author with no e-mail address).
fn without_blank_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines.join("\n")
}
