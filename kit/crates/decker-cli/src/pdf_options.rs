//! The options of a PDF at the command line: the choices of the dialog of the apps, for one file.

use decker_doc::{FileDate, FileMetadata, Metadata};
use decker_session::PdfChoices;

/// The options of a PDF. What is not given is as the document says; what is given changes this
/// file only.
#[derive(clap::Args, Debug, Default)]
#[command(next_help_heading = "PDF")]
pub struct PdfOptions {
    /// Standard to meet: `none` (plain PDF), `a-2b` (PDF/A, for archives and thesis deposits; needs
    /// a date), `ua-1` (PDF/UA, for screen readers; needs a title, a description of every
    /// picture, and no formula), or another level of PDF/A (a-1b, a-1a, a-2u, a-2a, a-3b, a-3u,
    /// a-3a, a-4, a-4f, a-4e) [default: the document's]
    #[arg(long)]
    standard: Option<String>,
    /// Pages to write, counted from the first, such as `1-3,7` or `9-` [default: all]
    #[arg(long)]
    pages: Option<String>,
    /// Leave out the accessibility tags, which let screen readers follow the text: a smaller file
    #[arg(long)]
    no_tags: bool,
    /// Write no title, author, subject, keyword or date in the metadata, and take out what cameras
    /// wrote in the pictures: for a blind review. Names on the pages stay (see `--hide-authors`)
    #[arg(long, conflicts_with_all = ["title", "authors", "subject", "keywords", "date"])]
    anonymous: bool,
    /// Leave the authors, their institutions and addresses out of the title block and the headers
    #[arg(long)]
    hide_authors: bool,
    /// Title in the metadata; "" for none [default: the document's]
    #[arg(long)]
    title: Option<String>,
    /// Author in the metadata; repeat it for each, or "" for none [default: the document's]
    #[arg(long = "author", value_name = "NAME")]
    authors: Vec<String>,
    /// Subject in the metadata: a sentence on what the document is about
    #[arg(long)]
    subject: Option<String>,
    /// Keyword in the metadata; repeat it for each, or "" for none [default: the document's]
    #[arg(long = "keyword", value_name = "KEYWORD")]
    keywords: Vec<String>,
    /// Date in the metadata: `2026-12-24`, `automatic` (the time of the export) or `none`
    /// [default: the document's, or automatic]
    #[arg(long, value_parser = date)]
    date: Option<FileDate>,
}

/// Reads a date, for `clap`.
fn date(word: &str) -> Result<FileDate, String> {
    FileDate::try_from(word.to_owned())
}

impl PdfOptions {
    /// The choices they make for a document with this title block.
    pub fn choices(&self, meta: &Metadata) -> PdfChoices {
        let mut file = meta.file.clone();
        // Metadata given by hand is wanted, whatever the document says.
        let given = self.title.is_some()
            || self.subject.is_some()
            || self.date.is_some()
            || !(self.authors.is_empty() && self.keywords.is_empty());
        file.anonymous = self.anonymous || (file.anonymous && !given);
        let list = |given: &[String], kept: Option<Vec<String>>| {
            if given.is_empty() {
                kept
            } else {
                Some(given.iter().filter(|one| !one.is_empty()).cloned().collect())
            }
        };
        let metadata = FileMetadata {
            anonymous: file.anonymous,
            title: self.title.clone().or(file.title),
            authors: list(&self.authors, file.authors),
            subject: self.subject.clone().unwrap_or(file.subject),
            keywords: list(&self.keywords, file.keywords),
            date: self.date.unwrap_or(file.date),
        };
        let standard = self.standard.as_deref().map(|name| if name == "none" { String::new() } else { name.into() });
        PdfChoices {
            standard,
            tagged: !self.no_tags,
            pages: self.pages.clone().unwrap_or_default(),
            metadata: Some(metadata),
            // Without the option, as the document says.
            hide_authors: self.hide_authors.then_some(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_given_replaces_what_the_document_says_and_the_rest_stays() {
        let kept = FileMetadata { subject: "Tides".into(), title: Some("Kept".into()), ..FileMetadata::default() };
        let mut meta = Metadata { file: kept, ..Metadata::default() };
        let given = PdfOptions {
            title: Some("Given".into()),
            authors: vec!["Ana".into(), "Ben".into()],
            keywords: vec![String::new()],
            standard: Some("none".into()),
            ..PdfOptions::default()
        };
        let choices = given.choices(&meta);
        let written = choices.written(&meta);
        assert_eq!((written.title.as_str(), written.subject.as_str()), ("Given", "Tides"));
        assert_eq!((written.authors.len(), written.keywords.len()), (2, 0));
        assert_eq!(choices.standard.as_deref(), Some(""));
        // A document that is anonymous stays so, unless metadata is given.
        meta.file.anonymous = true;
        assert!(PdfOptions::default().choices(&meta).written(&meta).anonymous);
        assert!(!given.choices(&meta).written(&meta).anonymous);
    }
}
