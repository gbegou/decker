//! The title block of LaTeX's own classes, which have no command for an institution, an
//! e-mail address or keywords: what is written in the `\thanks` of an author, and on a line
//! that starts with "Keywords". What is under the names is read by `authors.rs`.
//!
//! This is also how decker's own export writes them for `article`
//! (`latex/title.rs`), so that a document exported comes back whole.

use decker_doc::BlockKind;
use decker_tex::Command;
use decker_text::{InlineKind, Run};

use super::{trimmed, Importer};

impl Importer<'_> {
    /// The address in a `\thanks` of the author just read, if it holds one. Its other words
    /// (thanks to a funder) are of the page, not of the author: they are left out.
    pub(super) fn thanks(&mut self, command: &Command) {
        let words = trimmed(command.mandatory(0).unwrap_or_default());
        let words = self.text(command.mandatory(0).unwrap_or_default()).to_plain() + " " + &words;
        if let Some(address) = address_in(&words) {
            self.address_of_last_author(address);
        }
    }

    /// Notes the e-mail address of the author just read, once.
    fn address_of_last_author(&mut self, address: String) {
        if let Some(author) = self.document.meta.authors.last_mut().filter(|author| author.email.is_empty()) {
            author.email = address;
        }
    }

    /// Takes the line of keywords out of the text: a paragraph before the first heading that
    /// starts with the word in bold or italic (`\textbf{Keywords:} waves, tides`).
    pub(super) fn keyword_line(&mut self) {
        if !self.document.meta.keywords.is_empty() {
            return;
        }
        let language = decker_layout::resolve(&self.document.layout, &self.document.meta.language);
        let known = [language.words.keywords.to_lowercase(), "keywords".to_string(), "key words".to_string()];
        let before = self.blocks.iter().take_while(|(_, kind)| !matches!(kind, BlockKind::Heading(_)));
        let mut keywords = Vec::new();
        let rank = before.enumerate().find_map(|(rank, (_, kind))| {
            let BlockKind::Paragraph(paragraph) = kind else { return None };
            // The word is styled, which tells it from a sentence that starts with it.
            let first = paragraph.text.inlines().first()?;
            let InlineKind::Run(Run { text, style }) = &first.kind else { return None };
            if !(style.bold || style.italic) {
                return None;
            }
            let word = text.trim().trim_end_matches([':', '.', '—', '-']).trim_end().to_lowercase();
            if !known.contains(&word) {
                return None;
            }
            let all = paragraph.text.to_plain();
            let list = all.strip_prefix(text.as_str())?.trim_start_matches([':', '.', '—', '-', ' ']);
            let words = list.trim_end().trim_end_matches('.').split([',', ';', '·']);
            keywords = words.map(|word| word.trim().to_string()).filter(|word| !word.is_empty()).collect();
            Some(rank)
        });
        if let Some(rank) = rank {
            self.blocks.remove(rank);
            self.document.meta.keywords = keywords;
        }
    }
}

/// The e-mail address in some words, if there is one.
fn address_in(words: &str) -> Option<String> {
    let around = |character: char| !character.is_alphanumeric();
    let is_address =
        |word: &&str| word.split_once('@').is_some_and(|(name, place)| !name.is_empty() && place.contains('.'));
    words.split_whitespace().map(|word| word.trim_matches(around)).find(is_address).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::super::read;

    /// The title block of an `article` with this `\author` and this text.
    fn meta(author: &str, text: &str) -> decker_doc::Metadata {
        let source = format!(
            "\\documentclass{{article}}\n\\title{{T}}\n\\author{{{author}}}\n\\begin{{document}}\n\\maketitle\n{text}\n\\end{{document}}\n"
        );
        read(&source, "a.tex").document.meta
    }

    #[test]
    fn an_institution_and_an_address_are_read_under_the_names() {
        let read = meta(
            "Ana Lopes\\\\ Dept of Physics\\\\ Brest\\\\ \\texttt{ana@example.org} \\and Ben\\\\ Ifremer",
            "Text.",
        );
        assert_eq!(read.affiliations, ["Dept of Physics, Brest", "Ifremer"]);
        assert_eq!(
            (read.authors[0].email.as_str(), read.authors[0].affiliations.as_slice()),
            ("ana@example.org", [0].as_slice())
        );
        assert_eq!((read.authors[1].name.as_str(), read.authors[1].affiliations.as_slice()), ("Ben", [1].as_slice()));
        // With marks, as many papers write them by hand.
        let read =
            meta("Ana$^{1,2}$\\thanks{Funded by X. ana@example.org} and Ben\\\\ $^1$Brest\\\\ $^2$Ifremer", "Text.");
        assert_eq!(read.affiliations, ["Brest", "Ifremer"]);
        assert_eq!(
            (read.authors[0].email.as_str(), read.authors[0].affiliations.as_slice()),
            ("ana@example.org", [0, 1].as_slice())
        );
    }

    #[test]
    fn a_line_of_keywords_is_not_text() {
        let read = meta("Ana", "\\noindent\\textbf{Keywords:} waves; tides.\n\n\\section{One}\nText.");
        assert_eq!(read.keywords, ["waves", "tides"]);
        assert!(meta("Ana", "Keywords are words.").keywords.is_empty());
    }
}
