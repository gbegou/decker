//! The metadata of the files made of a document: what a PDF or a Word file says of itself besides
//! its pages, in the "Properties" of a PDF viewer.
//!
//! Two structures. [`FileMetadata`] is what the document asks for, and is kept in it: each field
//! left alone follows the title block. [`WrittenMetadata`] is what comes out of it, ready to be
//! written: an export writes it, and a window shows it, so that both say the same.

use decker_layout::unread::{self, Unread};
use decker_text::{Inline, InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::meta::Metadata;

/// What the document asks of the metadata of the files made of it.
///
/// The fields that are `None` follow the title block; an empty value means "write nothing".
/// That difference is why they are `Option`s.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct FileMetadata {
    /// Whether the files say nothing of who made them, nor of when: for a blind review. The other
    /// fields are then kept, and not used.
    pub anonymous: bool,
    /// The title; `None` for that of the title block.
    pub title: Option<String>,
    /// The names of the authors; `None` for those of the title block.
    pub authors: Option<Vec<String>>,
    /// A sentence on what the document is about. It is never taken from the abstract, which is
    /// too long for the place where viewers show it.
    pub subject: String,
    /// The keywords; `None` for those of the title block.
    pub keywords: Option<Vec<String>>,
    /// The date the files say they were made at.
    pub date: FileDate,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// [`FileMetadata`] as it is written in the file of a document or of a presentation (`[file]`):
/// nothing is written for what is left alone, and a name decker does not know is kept.
///
/// It is a structure of its own because a window wants the opposite: every field, always.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct FileMetadataEntry {
    /// Whether the files say nothing of who made them, nor of when.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    anonymous: bool,
    /// The title; left out of the file for that of the title block.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// The names of the authors.
    #[serde(skip_serializing_if = "Option::is_none")]
    authors: Option<Vec<String>>,
    /// What the document is about, in a sentence.
    #[serde(skip_serializing_if = "String::is_empty")]
    subject: String,
    /// The keywords; left out for those of the title block, and an empty list for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    keywords: Option<Vec<String>>,
    /// The date the files say they were made at; left out for the time of the export.
    #[serde(skip_serializing_if = "FileDate::is_automatic")]
    date: FileDate,
    /// The fields decker does not know.
    #[serde(flatten)]
    #[schemars(skip)]
    unread: toml::Table,
}

impl From<&FileMetadata> for FileMetadataEntry {
    fn from(file: &FileMetadata) -> FileMetadataEntry {
        // Taken apart by name, so that a field added to one is not forgotten in the other.
        let FileMetadata { anonymous, title, authors, subject, keywords, date, unread } = file.clone();
        let unread = unread::table(&unread);
        FileMetadataEntry { anonymous, title, authors, subject, keywords, date, unread }
    }
}

impl From<FileMetadataEntry> for FileMetadata {
    fn from(entry: FileMetadataEntry) -> FileMetadata {
        let FileMetadataEntry { anonymous, title, authors, subject, keywords, date, unread } = entry;
        let unread = unread::kept(&unread);
        FileMetadata { anonymous, title, authors, subject, keywords, date, unread }
    }
}

/// The date a file says it was made at.
///
/// In the file of the document and in a message it is one word: `automatic`, `none`, or the date
/// itself (`2026-12-24`). `into` and `try_from` tell `serde` to go through a `String` for that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(into = "String", try_from = "String")]
#[ts(as = "String")]
#[schemars(with = "String")]
pub enum FileDate {
    /// The time of the export.
    #[default]
    Automatic,
    /// No date.
    None,
    /// A date of one's own.
    On {
        /// The year, up to 9999.
        year: u16,
        /// The month, from 1.
        month: u8,
        /// The day of the month, from 1.
        day: u8,
    },
}

impl FileDate {
    /// Whether it is the time of the export, which a file does not say.
    pub fn is_automatic(&self) -> bool {
        *self == FileDate::Automatic
    }
}

impl From<FileDate> for String {
    fn from(date: FileDate) -> String {
        match date {
            FileDate::Automatic => "automatic".into(),
            FileDate::None => "none".into(),
            FileDate::On { year, month, day } => format!("{year:04}-{month:02}-{day:02}"),
        }
    }
}

impl TryFrom<String> for FileDate {
    type Error = String;

    /// Reads the word. A day the month does not have is refused, rather than moved to another one.
    fn try_from(word: String) -> Result<FileDate, String> {
        match word.trim() {
            "" | "automatic" => return Ok(FileDate::Automatic),
            "none" => return Ok(FileDate::None),
            _ => {}
        }
        let wrong = || format!("`{word}` is not a date. Write it as 2026-12-24, or `automatic`, or `none`.");
        let numbers: Vec<u16> = word.trim().split('-').map_while(|part| part.parse().ok()).collect();
        let [year, month, day] = numbers[..] else { return Err(wrong()) };
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = match month {
            2 => 28 + u16::from(leap),
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => return Err(wrong()),
        };
        if !(1..=days).contains(&day) || year > 9999 || word.trim().matches('-').count() != 2 {
            return Err(wrong());
        }
        let small = |number: u16| u8::try_from(number).map_err(|_| wrong());
        Ok(FileDate::On { year, month: small(month)?, day: small(day)? })
    }
}

/// The metadata as it is written in a file: nothing is left to look up.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct WrittenMetadata {
    /// Whether the file must name nobody: the writer of the file then also takes out what is not
    /// a field here (the metadata of the pictures, an id made from the title).
    pub anonymous: bool,
    /// The title; empty for none.
    pub title: String,
    /// The names of the authors.
    pub authors: Vec<String>,
    /// The subject; empty for none.
    pub subject: String,
    /// The keywords, one per entry; none when the list is empty.
    pub keywords: Vec<String>,
    /// The date to write; [`FileDate::Automatic`] is replaced by the time when the file is made.
    pub date: FileDate,
}

impl Metadata {
    /// The metadata a file made of this document is written with.
    ///
    /// ```
    /// use decker_doc::{Author, Metadata};
    ///
    /// let mut meta = Metadata::default();
    /// meta.authors.push(Author { name: "Ana Le Gall".into(), ..Author::default() });
    /// assert_eq!(meta.written().authors, ["Ana Le Gall"]);
    ///
    /// // A name given for the files replaces that of the title block, and leaves it alone.
    /// meta.file.authors = Some(vec!["A. Le Gall".into()]);
    /// assert_eq!(meta.written().authors, ["A. Le Gall"]);
    ///
    /// meta.file.anonymous = true;
    /// assert!(meta.written().authors.is_empty());
    /// ```
    pub fn written(&self) -> WrittenMetadata {
        let asked = &self.file;
        if asked.anonymous {
            return WrittenMetadata { anonymous: true, date: FileDate::None, ..WrittenMetadata::default() };
        }
        // Authors hidden on the pages are not told by the file either, unless it is given names.
        let signed = self.printed_authors().map(|author| author.name.trim().to_owned()).collect();
        WrittenMetadata {
            anonymous: false,
            title: asked.title.clone().unwrap_or_else(|| words_of(&self.title)).trim().to_owned(),
            authors: asked.authors.clone().unwrap_or(signed),
            subject: asked.subject.trim().to_owned(),
            keywords: asked.keywords.clone().unwrap_or_else(|| self.keywords.clone()),
            date: asked.date,
        }
    }
}

/// The words of a title for a property of a file, where a formula cannot be: a number or a word that takes the place of
/// a named value is as it reads.
fn words_of(title: &Text) -> String {
    let of = |inline: &Inline| match &inline.kind {
        InlineKind::Math(math) => math.source.replace(" thin ", " ").replace('"', ""),
        _ => Text::from_inlines(vec![inline.clone()]).to_words(),
    };
    title.inlines().iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::Author;

    #[test]
    fn a_date_is_read_as_it_is_written_and_a_wrong_one_is_refused() {
        for word in ["automatic", "none", "2026-12-24", "2024-02-29", "0987-01-31"] {
            let date = FileDate::try_from(word.to_owned()).expect(word);
            assert_eq!(String::from(date), word);
        }
        for word in ["2026-02-29", "2026-13-01", "2026-00-10", "2026-04-31", "2026-04-00", "24/12/2026", "2026-1-1-x"] {
            assert!(FileDate::try_from(word.to_owned()).is_err(), "{word}");
        }
    }

    #[test]
    fn what_is_left_alone_follows_the_title_block_and_what_is_emptied_is_not_written() {
        let author = |name: &str| Author { name: name.into(), ..Author::default() };
        let mut meta = Metadata { keywords: vec!["tides".into()], ..Metadata::default() };
        // One being added has no name yet.
        meta.authors = vec![author("Ana"), author(" ")];
        assert_eq!(meta.written().authors, ["Ana"]);
        assert_eq!(meta.written().keywords, ["tides"]);
        meta.file.keywords = Some(Vec::new());
        assert!(meta.written().keywords.is_empty());
        meta.hide_authors = true;
        assert!(meta.written().authors.is_empty());
    }
}
