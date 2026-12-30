//! What a person chooses for one PDF, over what the document says already.

use decker_doc::{FileDate, FileMetadata, Metadata, WrittenMetadata};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::copied::CopyOf;

/// The choices of one export as PDF. What is `None` is as the document says; what is given
/// here changes this file only, not the document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct PdfChoices {
    /// The standard the file meets (`a-2b`, `ua-1`; empty for a plain PDF).
    pub standard: Option<String>,
    /// Whether it has accessibility tags.
    pub tagged: bool,
    /// The pages to write, counted from 1 (`1-3, 7`); empty for all of them.
    pub pages: String,
    /// The file of a chapter (`chapters/tank.md`) when only the pages of that chapter are to be
    /// written, as they are in the whole document; `None` for all of it. `pages` is then not
    /// looked at.
    pub chapter: Option<String>,
    /// The metadata asked for.
    pub metadata: Option<FileMetadata>,
    /// Whether the title block and the running heads leave the authors out. A presentation has
    /// neither: it only keeps their names out of the metadata.
    pub hide_authors: Option<bool>,
    /// The edition printed, by its id; `None` for the one used by itself. That of a presentation is then the talk or
    /// the handout, as its pages ask.
    pub edition: Option<String>,
    /// The file of the folder whose named values are printed, `values-B.toml`; `None` for
    /// those of the edition. A
    /// presentation prints its own.
    pub values: Option<String>,
}

impl Default for PdfChoices {
    /// Everything as the document says, on all its pages.
    fn default() -> Self {
        PdfChoices {
            standard: None,
            tagged: true,
            pages: String::new(),
            chapter: None,
            metadata: None,
            hide_authors: None,
            edition: None,
            values: None,
        }
    }
}

impl PdfChoices {
    /// The edition and the values chosen.
    pub fn copied(&self) -> CopyOf<'_> {
        CopyOf { edition: self.edition.as_deref(), values: self.values.as_deref() }
    }

    /// The title block with what is chosen here, when that changes it.
    pub(crate) fn applied_to(&self, meta: &Metadata) -> Option<Metadata> {
        let changed = Metadata {
            file: self.metadata.clone().unwrap_or_else(|| meta.file.clone()),
            hide_authors: self.hide_authors.unwrap_or(meta.hide_authors),
            ..meta.clone()
        };
        (changed != *meta).then_some(changed)
    }

    /// The metadata the file is written with.
    ///
    /// ```
    /// use decker_doc::{FileMetadata, Metadata};
    /// use decker_session::PdfChoices;
    ///
    /// let meta = Metadata { keywords: vec!["tides".into()], ..Metadata::default() };
    /// assert_eq!(PdfChoices::default().written(&meta).keywords, ["tides"]);
    ///
    /// let anonymous = FileMetadata { anonymous: true, ..FileMetadata::default() };
    /// let choices = PdfChoices { metadata: Some(anonymous), ..PdfChoices::default() };
    /// assert!(choices.written(&meta).keywords.is_empty());
    /// ```
    pub fn written(&self, meta: &Metadata) -> WrittenMetadata {
        self.applied_to(meta).as_ref().unwrap_or(meta).written()
    }

    /// The pages to write, counted from 0, of a file of `count` pages; `None` for all of them.
    ///
    /// # Errors
    ///
    /// As [`pages_of`].
    pub(crate) fn ranks(&self, count: usize) -> Result<Option<Vec<usize>>, String> {
        if self.pages.trim().is_empty() {
            Ok(None)
        } else {
            pages_of(&self.pages, count).map(Some)
        }
    }
}

/// The pages a list such as `1-3, 7, 9-` names, in the order of the document, counted from 0.
///
/// ```
/// use decker_session::pages_of;
///
/// assert_eq!(pages_of("7, 1-3", 10).unwrap(), [0, 1, 2, 6]);
/// assert_eq!(pages_of("9-", 10).unwrap(), [8, 9]);
/// assert!(pages_of("12", 10).unwrap_err().contains("10 pages"));
/// ```
///
/// # Errors
///
/// A sentence for the person, when a piece is not a page or a range, or names no page of the
/// document.
pub fn pages_of(list: &str, count: usize) -> Result<Vec<usize>, String> {
    ranks_in(list, count, "page", "document")
}

/// The slides a list such as `1-3, 7` names, as [`pages_of`] reads the pages.
///
/// ```
/// use decker_session::slides_of;
///
/// assert_eq!(slides_of("2, 5-7", 7).unwrap(), [1, 4, 5, 6]);
/// assert_eq!(slides_of("9", 3).unwrap_err(), "There is no slide 9: the presentation has 3 slides.");
/// ```
///
/// # Errors
///
/// As [`pages_of`].
pub fn slides_of(list: &str, count: usize) -> Result<Vec<usize>, String> {
    ranks_in(list, count, "slide", "presentation")
}

/// The ranks from 0 that a list of numbers from 1 names, among `count` things called `one` of a `whole`.
fn ranks_in(list: &str, count: usize, one: &str, whole: &str) -> Result<Vec<usize>, String> {
    let mut pages = std::collections::BTreeSet::new();
    for piece in list.split(',').map(str::trim).filter(|piece| !piece.is_empty()) {
        let wrong = || format!("`{piece}` is not a {one} or a range of {one}s. Write the {one}s as 1-3, 7.");
        // An end left out is the first or the last page.
        let number = |text: &str, absent: usize| match text.trim() {
            "" => Ok(absent),
            text => text.parse::<usize>().map_err(|_| wrong()),
        };
        // People type a dash as often as a hyphen.
        let (first, last) = match piece.split_once(['-', '–']) {
            Some((first, last)) if !(first.trim().is_empty() && last.trim().is_empty()) => {
                (number(first, 1)?, number(last, count)?)
            }
            Some(_) => return Err(wrong()),
            None => (number(piece, 1)?, number(piece, 1)?),
        };
        if first == 0 || first > last && last != count {
            return Err(wrong());
        }
        if first > count || last > count {
            let all = format!("{count} {one}{}", if count == 1 { "" } else { "s" });
            return Err(format!("There is no {one} {}: the {whole} has {all}.", first.max(last)));
        }
        pages.extend(first - 1..last);
    }
    if pages.is_empty() {
        return Err(format!("No {one} is chosen. Write the {one}s as 1-3, 7."));
    }
    Ok(pages.into_iter().collect())
}

/// The metadata given for one file at the command line or by an assistant, over what the document
/// asks. What is `None` is as the document says; an empty value writes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct GivenMetadata {
    /// The title.
    pub title: Option<String>,
    /// The names of the authors.
    pub authors: Option<Vec<String>>,
    /// A sentence on what it is about.
    pub subject: Option<String>,
    /// The keywords.
    pub keywords: Option<Vec<String>>,
    /// `2026-12-24`, `automatic` (now) or `none`.
    pub date: Option<FileDate>,
}

impl GivenMetadata {
    /// What the file asks: this, over what the document asks. `anonymous` is as the document says
    /// when it is `None`; but metadata given by hand is wanted, so it makes the file say who made
    /// it unless the contrary is asked too.
    ///
    /// ```
    /// use decker_doc::FileMetadata;
    /// use decker_session::GivenMetadata;
    ///
    /// let kept = FileMetadata { anonymous: true, subject: "Tides".into(), ..FileMetadata::default() };
    /// assert!(GivenMetadata::default().over(kept.clone(), None).anonymous);
    /// let given = GivenMetadata { title: Some("Waves".into()), ..GivenMetadata::default() };
    /// let asked = given.over(kept, None);
    /// assert!(!asked.anonymous);
    /// assert_eq!((asked.title.as_deref(), asked.subject.as_str()), (Some("Waves"), "Tides"));
    /// ```
    pub fn over(self, kept: FileMetadata, anonymous: Option<bool>) -> FileMetadata {
        let nothing = self == GivenMetadata::default();
        FileMetadata {
            anonymous: anonymous.unwrap_or(kept.anonymous && nothing),
            title: self.title.or(kept.title),
            authors: self.authors.or(kept.authors),
            subject: self.subject.unwrap_or(kept.subject),
            keywords: self.keywords.or(kept.keywords),
            date: self.date.unwrap_or(kept.date),
            unread: kept.unread,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_pages_is_read_or_refused_with_a_sentence() {
        assert_eq!(pages_of("2–3, 3, -1", 5), Ok(vec![0, 1, 2]));
        assert_eq!(pages_of(" 5 ,", 5), Ok(vec![4]));
        for wrong in ["a", "1-b", "-", "0", "0-2", "3-2", "1.5", ",", "6", "2-9", "7-"] {
            let why = pages_of(wrong, 5).expect_err(wrong);
            assert!(why.ends_with('.'), "{wrong}: {why}");
        }
    }
}
