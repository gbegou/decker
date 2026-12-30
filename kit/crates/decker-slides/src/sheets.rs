//! What a page of a PDF of a presentation is: a slide, a click, or a page of paper.
//!
//! Which slides are in it is another question, which the edition answers (`printed.rs`). The two are chosen apart, and
//! each kind of page only says which edition it has when nobody chooses.

use decker_doc::Audience;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a page of a PDF of a presentation is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum SlidesPages {
    /// One page a slide, every element at its place.
    #[default]
    Slides,
    /// One page a click, the builds played: to present from.
    Clicks,
    /// Several slides on a page of paper.
    Sheets(Sheets),
    /// A page of paper a slide, with the speaker's notes under it.
    Notes,
}

/// Several slides on each page of paper (A4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Sheets {
    /// How many slides a page has: 2, 4 or 6.
    pub per_page: u8,
    /// Whether there are lines to write on beside each slide.
    #[serde(default)]
    pub lines: bool,
}

impl Sheets {
    /// How many slides a page can have.
    pub const PER_PAGE: [u8; 3] = [2, 4, 6];

    /// The same with a number of slides a page can have: the first one not smaller.
    #[must_use]
    pub fn sound(self) -> Sheets {
        let per_page = Sheets::PER_PAGE.into_iter().find(|count| *count >= self.per_page).unwrap_or(6);
        Sheets { per_page, ..self }
    }
}

/// What the word of several slides on a page starts with, before their number (`sheets-4`).
const SHEETS: &str = "sheets-";
/// What it ends with when there are lines (`sheets-4-lines`).
const LINES: &str = "-lines";

impl SlidesPages {
    /// What a person asked for, in the words of the command line and of an assistant.
    ///
    /// # Errors
    ///
    /// A sentence, when two of them were asked for, or a number of slides that a page cannot have.
    ///
    /// ```
    /// use decker_slides::{Sheets, SlidesPages};
    ///
    /// assert_eq!(SlidesPages::asked(true, false, None, false), Ok(SlidesPages::Clicks));
    /// let four = SlidesPages::Sheets(Sheets { per_page: 4, lines: true });
    /// assert_eq!(SlidesPages::asked(false, false, Some(4), true), Ok(four));
    /// assert!(SlidesPages::asked(true, false, Some(4), false).is_err());
    /// ```
    pub fn asked(per_click: bool, with_notes: bool, per_page: Option<u8>, lines: bool) -> Result<SlidesPages, String> {
        match (per_click, with_notes, per_page) {
            (_, _, None) if lines => Err("Lines need a number of slides per page.".to_string()),
            (false, false, None) => Ok(SlidesPages::Slides),
            (true, false, None) => Ok(SlidesPages::Clicks),
            (false, true, None) => Ok(SlidesPages::Notes),
            (false, false, Some(per_page)) if Sheets::PER_PAGE.contains(&per_page) => {
                Ok(SlidesPages::Sheets(Sheets { per_page, lines }))
            }
            (false, false, Some(_)) => Err("A page can have 2, 4 or 6 slides.".to_string()),
            _ => Err("Choose one: a page per click, slides with notes, or several slides per page.".to_string()),
        }
    }

    /// Who such pages are for, which says the edition they have when nobody chooses.
    pub fn audience(self) -> Audience {
        match self {
            SlidesPages::Clicks | SlidesPages::Notes => Audience::Watches,
            SlidesPages::Slides | SlidesPages::Sheets(_) => Audience::Reads,
        }
    }

    /// Each choice that is one word, and its word in the file.
    const WORDS: [(SlidesPages, &'static str); 2] = [(SlidesPages::Clicks, "clicks"), (SlidesPages::Notes, "notes")];

    /// Its word in the file; none for a page a slide, which is what a file that says nothing means.
    pub(crate) fn word(self) -> String {
        if let SlidesPages::Sheets(sheets) = self {
            return format!("{SHEETS}{}{}", sheets.sound().per_page, if sheets.lines { LINES } else { "" });
        }
        let word = SlidesPages::WORDS.iter().find(|(one, _)| *one == self);
        word.map(|(_, word)| (*word).to_string()).unwrap_or_default()
    }

    /// The choice a word of the file stands for; a page a slide for an unknown one: a proposal is
    /// not worth refusing a file for.
    pub(crate) fn of_word(word: &str) -> SlidesPages {
        if let Some(rest) = word.strip_prefix(SHEETS) {
            let (count, lines) = rest.strip_suffix(LINES).map_or((rest, false), |count| (count, true));
            let count = count.parse().ok().filter(|count| Sheets::PER_PAGE.contains(count));
            return count.map_or_else(SlidesPages::default, |per_page| SlidesPages::Sheets(Sheets { per_page, lines }));
        }
        SlidesPages::WORDS.iter().find(|(_, one)| *one == word).map(|(one, _)| *one).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_is_read_back_from_its_word() {
        let mut all: Vec<SlidesPages> = SlidesPages::WORDS.iter().map(|(one, _)| *one).collect();
        for per_page in Sheets::PER_PAGE {
            all.extend([false, true].map(|lines| SlidesPages::Sheets(Sheets { per_page, lines })));
        }
        for one in all {
            assert_eq!(SlidesPages::of_word(&one.word()), one);
        }
        for unknown in ["sheets-5", "sheets-", "sheets-x-lines", "all"] {
            assert_eq!(SlidesPages::of_word(unknown), SlidesPages::Slides, "{unknown}");
        }
        assert_eq!(Sheets { per_page: 3, lines: true }.sound(), Sheets { per_page: 4, lines: true });
        assert_eq!(Sheets { per_page: 200, lines: false }.sound().per_page, 6);
    }
}
