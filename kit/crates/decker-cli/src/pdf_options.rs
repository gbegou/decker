//! The options of a PDF at the command line: the choices of the dialog of the apps, for one file.
//!
//! What is not given is as the document says. What is given changes the file that is written, never
//! the document.

use decker_doc::{FileDate, Metadata, Solutions};
use decker_session::{GivenMetadata, PdfChoices};

/// The options of a PDF. What is not given is as the document says; what is given changes this
/// file only.
#[derive(clap::Args, Debug, Default)]
#[command(next_help_heading = "PDF")]
pub struct PdfOptions {
    /// PDF standard: `none` (plain PDF), `a-2b` (PDF/A, for archives and thesis deposits; needs
    /// a date), `ua-1` (PDF/UA, for screen readers; needs a title and alt text for
    /// every picture), or another PDF/A level (a-1b, a-1a, a-2u, a-2a, a-3b, a-3u,
    /// a-3a, a-4, a-4f, a-4e) [default: the document's]
    #[arg(long)]
    standard: Option<String>,
    /// Pages to write, counting from 1, such as `1-3,7` or `9-` [default: all]
    #[arg(long)]
    pages: Option<String>,
    /// Leave out the accessibility tags. The file is smaller, but screen readers can't follow the text
    #[arg(long)]
    no_tags: bool,
    /// For a blind review: leave the title, author, subject, keywords and date out of the metadata, and
    /// remove camera data from pictures. Names on the pages stay (see `--hide-authors`)
    #[arg(long, conflicts_with_all = ["title", "authors", "subject", "keywords", "date"])]
    anonymous: bool,
    /// Leave the authors, their institutions and their addresses out of the title block and the headers
    #[arg(long)]
    hide_authors: bool,
    /// Print the solutions (`::: {.solution}`) or leave them out: `show` or `hide` [default: the document's]
    #[arg(long, value_enum)]
    solutions: Option<ShownOrNot>,
    /// Print the named values of another file in the document folder, such as `values-B.toml` [default:
    /// `values.toml`]
    #[arg(long, value_name = "FILE")]
    pub values: Option<String>,
    /// Title in the metadata, or "" for none [default: the document's]
    #[arg(long)]
    title: Option<String>,
    /// Author in the metadata. Repeat it for each one, or give "" for none [default: the document's]
    #[arg(long = "author", value_name = "NAME")]
    authors: Vec<String>,
    /// Subject in the metadata: one sentence about the document
    #[arg(long)]
    subject: Option<String>,
    /// Keyword in the metadata. Repeat it for each one, or give "" for none [default: the document's]
    #[arg(long = "keyword", value_name = "KEYWORD")]
    keywords: Vec<String>,
    /// Date in the metadata: `2026-12-24`, `automatic` (when you export) or `none`
    /// [default: the document's, or automatic]
    #[arg(long, value_parser = date)]
    date: Option<FileDate>,
}

/// What is said of the solutions of a document.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ShownOrNot {
    /// Leave them out.
    Hide,
    /// Print them.
    Show,
}

impl From<ShownOrNot> for Solutions {
    fn from(word: ShownOrNot) -> Solutions {
        match word {
            ShownOrNot::Hide => Solutions::Hide,
            ShownOrNot::Show => Solutions::Show,
        }
    }
}

/// Reads a date, for `clap`.
fn date(word: &str) -> Result<FileDate, String> {
    FileDate::try_from(word.to_owned())
}

impl PdfOptions {
    /// What is asked of the solutions, for the output that is no PDF.
    pub fn solutions(&self) -> Option<Solutions> {
        self.solutions.map(Solutions::from)
    }

    /// Whether they leave no page out.
    pub fn is_whole(&self) -> bool {
        self.pages.is_none()
    }

    /// The choices they make for a document with this title block.
    pub fn choices(&self, meta: &Metadata) -> PdfChoices {
        // A list given holds at least one item: `""` alone is for none.
        let list = |given: &[String]| {
            (!given.is_empty()).then(|| given.iter().filter(|one| !one.is_empty()).cloned().collect())
        };
        let given = GivenMetadata {
            title: self.title.clone(),
            authors: list(&self.authors),
            subject: self.subject.clone(),
            keywords: list(&self.keywords),
            date: self.date,
        };
        let metadata = given.over(meta.file.clone(), self.anonymous.then_some(true));
        let standard = self.standard.as_deref().map(|name| if name == "none" { String::new() } else { name.into() });
        PdfChoices {
            standard,
            tagged: !self.no_tags,
            pages: self.pages.clone().unwrap_or_default(),
            chapter: None,
            metadata: Some(metadata),
            // Without the option, as the document says.
            hide_authors: self.hide_authors.then_some(true),
            solutions: self.solutions.map(Solutions::from),
            values: self.values.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use decker_doc::FileMetadata;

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
