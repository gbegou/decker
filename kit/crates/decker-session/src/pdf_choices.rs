//! What a person chooses for one PDF, over what the document says already.

use decker_doc::{FileMetadata, Metadata, WrittenMetadata};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    /// The metadata asked for.
    pub metadata: Option<FileMetadata>,
    /// Whether the title block and the running heads leave the authors out. A presentation has
    /// neither: it only keeps their names out of the metadata.
    pub hide_authors: Option<bool>,
}

impl Default for PdfChoices {
    /// Everything as the document says, on all its pages.
    fn default() -> Self {
        PdfChoices { standard: None, tagged: true, pages: String::new(), metadata: None, hide_authors: None }
    }
}

impl PdfChoices {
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
    let mut pages = std::collections::BTreeSet::new();
    for piece in list.split(',').map(str::trim).filter(|piece| !piece.is_empty()) {
        let wrong = || format!("`{piece}` is not a page or a range of pages. Write the pages as 1-3, 7.");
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
            let pages = if count == 1 { "1 page".into() } else { format!("{count} pages") };
            return Err(format!("There is no page {}: the document has {pages}.", first.max(last)));
        }
        pages.extend(first - 1..last);
    }
    if pages.is_empty() {
        return Err("No page is chosen. Write the pages as 1-3, 7.".into());
    }
    Ok(pages.into_iter().collect())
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
