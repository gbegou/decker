//! The YAML header of the Markdown: the title block, as pandoc's templates and
//! `--citeproc` read it.
//!
//! ```text
//! ---
//! title: "Waves in a *shallow* tank"
//! author:
//!   - "Ana Le Gall^1,2^"
//!   - "Ben O'Neil^2^"
//! institute:
//!   - "^1^University of Brest"
//!   - "^2^Ifremer"
//! date: "2026"
//! lang: "en"
//! keywords:
//!   - "waves"
//! bibliography:
//!   - "references.bib"
//! abstract: |
//!   The first sentence.
//!   The second.
//! ---
//! ```
//!
//! Pandoc reads each value as Markdown. The authors are a list of names, which every
//! template of pandoc prints; when there are several institutions, each name carries the
//! numbers of its own, as in a paper, and `institute` lists them (pandoc's Beamer and
//! some templates print it). E-mail addresses and ORCID identifiers are not written:
//! pandoc's templates have no place for them.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use decker_doc::Metadata;
use decker_layout::Words;
use decker_text::markdown;
use decker_text::Text;

/// What the header is written from.
pub(super) struct Header<'a> {
    /// The metadata of the document.
    pub meta: &'a Metadata,
    /// The title, prepared as the rest of the text is.
    pub title: &'a Text,
    /// The abstract, prepared as the rest of the text is.
    pub summary: &'a Text,
    /// The LaTeX packages the formulas need, for `header-includes`.
    pub packages: &'a BTreeSet<&'static str>,
    /// Whether to ask pandoc for a table of contents.
    pub contents: bool,
    /// Whether a listing of code has a caption, which pandoc-crossref reads only when told to.
    pub listings: bool,
    /// The words of the language, for the captions of pandoc-crossref, which knows only the English ones.
    pub words: &'a Words,
}

impl Header<'_> {
    /// The header, from its first `---` line to its last; empty when it has nothing to
    /// say.
    pub fn write(&self) -> String {
        let meta = self.meta;
        let mut out = String::from("---\n");
        if !self.title.is_empty() {
            let _ = writeln!(out, "title: {}", quoted(&markdown::write_on_one_line(self.title)));
        }
        out.push_str(&self.authors());
        for (key, value) in [("date", &meta.date), ("lang", &meta.language)] {
            if !value.is_empty() {
                let _ = writeln!(out, "{key}: {}", quoted(value));
            }
        }
        let keywords: Vec<String> = meta.keywords.iter().map(|word| plain(word)).collect();
        out.push_str(&list("keywords", &keywords));
        out.push_str(&list("bibliography", &meta.bibliography));
        if self.contents {
            out.push_str("toc: true\n");
        }
        if self.listings {
            out.push_str("codeBlockCaptions: true\n");
        }
        out.push_str(&self.captions());
        if !self.packages.is_empty() {
            // A raw LaTeX block, so that pandoc passes the lines on to LaTeX untouched,
            // and leaves them out of the other formats.
            out.push_str("header-includes: |\n  ```{=latex}\n");
            for package in self.packages {
                let _ = writeln!(out, "  \\usepackage{{{package}}}");
            }
            out.push_str("  ```\n");
        }
        if !self.summary.is_empty() {
            // A block of lines kept as they are (`|`), each indented under the key: no
            // character of the Markdown needs escaping there.
            out.push_str("abstract: |\n");
            for line in markdown::write(self.summary).lines() {
                let _ = writeln!(out, "  {line}");
            }
        }
        // Pandoc reads an empty header as a horizontal rule and a heading: none is written.
        if out == "---\n" {
            return String::new();
        }
        out.push_str("---\n");
        out
    }

    /// "Figure", "Table" and the others for pandoc-crossref, in a document that is not in English.
    fn captions(&self) -> String {
        let language = self.meta.language.as_str();
        if language.is_empty() || language.split(['-', '_']).next() == Some("en") {
            return String::new();
        }
        let words = self.words;
        // Before a number, the word is that of the middle of a sentence: pandoc-crossref does not know where one starts.
        let said = |word: &String| if words.said_references.is_some() { word.to_lowercase() } else { word.clone() };
        let named = [
            ("figureTitle", words.figure.clone()),
            ("figPrefix", said(&words.figure)),
            ("tableTitle", words.table.clone()),
            ("tblPrefix", said(&words.table)),
            ("listingTitle", words.listing.clone()),
            ("lstPrefix", said(&words.listing)),
            ("eqnPrefix", said(&words.equation)),
            ("secPrefix", said(&words.section)),
            ("lofTitle", words.figures.clone()),
            ("lotTitle", words.tables.clone()),
            ("lolTitle", words.listings.clone()),
            // pandoc-crossref puts a space after it.
            ("titleDelim", words.caption_separator.trim_end().to_string()),
        ];
        named.iter().map(|(key, word)| format!("{key}: {}\n", quoted(word))).collect()
    }

    /// The lists `author` and `institute`; empty without authors.
    fn authors(&self) -> String {
        let meta = self.meta;
        let numbered = meta.affiliations.len() > 1;
        let mut names = Vec::new();
        for author in &meta.authors {
            let mut name = plain(&author.name);
            if numbered && !author.affiliations.is_empty() {
                // The ranks count from 0; readers count from 1.
                let ranks: Vec<String> = author.affiliations.iter().map(|rank| (rank + 1).to_string()).collect();
                let _ = write!(name, "^{}^", ranks.join(","));
            }
            names.push(name);
        }
        let institutes: Vec<String> = meta
            .affiliations
            .iter()
            .enumerate()
            .map(|(rank, name)| if numbered { format!("^{}^{}", rank + 1, plain(name)) } else { plain(name) })
            .collect();
        list("author", &names) + &list("institute", &institutes)
    }
}

/// A list of YAML, one value a line; empty for no value.
fn list(key: &str, values: &[String]) -> String {
    if values.is_empty() {
        return String::new();
    }
    let mut out = format!("{key}:\n");
    for value in values {
        let _ = writeln!(out, "  - {}", quoted(value));
    }
    out
}

/// Plain words as Markdown: what pandoc would read as markup is escaped.
fn plain(words: &str) -> String {
    markdown::write_on_one_line(&Text::plain(words))
}

/// A value of YAML between double quotes, where a backslash and a quote take a
/// backslash: whatever the value, YAML reads it as a string, as it is.
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' | '"' => {
                out.push('\\');
                out.push(character);
            }
            '\n' => out.push(' '),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
