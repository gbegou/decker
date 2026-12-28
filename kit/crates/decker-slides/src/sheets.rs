//! Which PDF of a presentation is made, and the handouts with several slides on a page of paper.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which PDF of a presentation is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum SlidesPdf {
    /// The talk: one page a click, the builds played, the slides of the talk only.
    Talk,
    /// The handout: one page a slide, every element at its place, the slides of the
    /// handout only.
    #[default]
    Handout,
    /// The handout on paper, several slides on a page.
    Sheets(Sheets),
    /// Every slide, drafts too, one page a slide, numbered as in the editor: to
    /// proofread.
    Everything,
    /// The speaker's notes: one page of paper a slide of the talk, the slide and its notes
    /// under it.
    Notes,
}

/// A handout with several slides on each page of paper (A4).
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

/// What the word of a handout on paper starts with, before the slides of a page (`handout-4`).
const SHEETS: &str = "handout-";
/// What it ends with when there are lines (`handout-4-lines`).
const LINES: &str = "-lines";

impl SlidesPdf {
    /// Each choice that is one word, and its word in the file.
    const WORDS: [(SlidesPdf, &'static str); 4] = [
        (SlidesPdf::Talk, "talk"),
        (SlidesPdf::Handout, "handout"),
        (SlidesPdf::Everything, "everything"),
        (SlidesPdf::Notes, "notes"),
    ];

    /// Its word in the file; none for the handout, which is what a file that says nothing means.
    pub(crate) fn word(self) -> String {
        if let SlidesPdf::Sheets(sheets) = self {
            return format!("{SHEETS}{}{}", sheets.sound().per_page, if sheets.lines { LINES } else { "" });
        }
        let word = SlidesPdf::WORDS.iter().find(|(one, _)| *one == self && self != SlidesPdf::default());
        word.map(|(_, word)| (*word).to_string()).unwrap_or_default()
    }

    /// The choice a word of the file stands for; the handout for an unknown one: a proposal is
    /// not worth refusing a file for.
    pub(crate) fn of_word(word: &str) -> SlidesPdf {
        if let Some(rest) = word.strip_prefix(SHEETS) {
            let (count, lines) = rest.strip_suffix(LINES).map_or((rest, false), |count| (count, true));
            let count = count.parse().ok().filter(|count| Sheets::PER_PAGE.contains(count));
            return count.map_or_else(SlidesPdf::default, |per_page| SlidesPdf::Sheets(Sheets { per_page, lines }));
        }
        SlidesPdf::WORDS.iter().find(|(_, one)| *one == word).map(|(one, _)| *one).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_is_read_back_from_its_word() {
        let mut all: Vec<SlidesPdf> = SlidesPdf::WORDS.iter().map(|(one, _)| *one).collect();
        for per_page in Sheets::PER_PAGE {
            all.extend([false, true].map(|lines| SlidesPdf::Sheets(Sheets { per_page, lines })));
        }
        for one in all {
            assert_eq!(SlidesPdf::of_word(&one.word()), one);
        }
        for unknown in ["handout-5", "handout-", "handout-x-lines", "all"] {
            assert_eq!(SlidesPdf::of_word(unknown), SlidesPdf::Handout, "{unknown}");
        }
        assert_eq!(Sheets { per_page: 3, lines: true }.sound(), Sheets { per_page: 4, lines: true });
        assert_eq!(Sheets { per_page: 200, lines: false }.sound().per_page, 6);
    }
}
