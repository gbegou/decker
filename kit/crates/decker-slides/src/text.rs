//! The text of a text box or a shape: paragraphs of rich text.
//!
//! The characters, their styles and the atoms (formulas, citations, notes) are a
//! [`decker_text::Text`], exactly as in a document. What a slide adds is per paragraph: its
//! alignment, its bullet or number, its size and font. A size and a font belong to the paragraph and
//! not to the characters, because [`decker_text::CharStyle`] is shared with documents,
//! whose sizes and fonts come from the layout.

use decker_doc::Align;
use decker_layout::unread::Unread;
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the text sits in its box, from top to bottom (PowerPoint's "anchor").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum VerticalAlign {
    /// At the top.
    #[default]
    Top,
    /// In the middle.
    Middle,
    /// At the bottom.
    Bottom,
}

/// One paragraph of a text box.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
// In TypeScript it is `SlideParagraph`: a window also knows the document's `Paragraph`, and the two
// would be written to one file.
#[ts(rename = "SlideParagraph")]
#[schemars(rename = "SlideParagraph")]
pub struct Paragraph {
    /// Its text.
    pub text: Text,
    /// How its lines are aligned; `None` for as the placeholder says, else on the side its text starts
    /// from: the left, the right for Arabic or Hebrew.
    pub align: Option<Align>,
    /// Its bullet: `None` for none, `Some(0)` for a first-level bullet, `Some(1)` for a
    /// bullet under it, and so on.
    pub bullet: Option<u8>,
    /// How the points of a list are numbered, in the place of its bullet: `1.`, `a)`, `(i)`, as a layout of decker
    /// Write says it; `None` for a bullet. Without a level ([`Paragraph::bullet`]) it says nothing.
    #[serde(default)]
    pub numbers: Option<String>,
    /// The number the point has, where the count starts again or does not start at 1; `None` to count on.
    #[serde(default)]
    pub start: Option<u32>,
    /// The sign before the point, in the place of the one its level has; `None` for that one. A number comes
    /// before it, and without a level it says nothing.
    #[serde(default)]
    pub mark: Option<String>,
    /// Whether it is written from the right to the left; `None` for as its first letter says
    /// ([`Text::is_rtl`]).
    pub rtl: Option<bool>,
    /// The space above it, in points, besides that between two lines; `None` as the placeholder says. Nothing is
    /// left above the first paragraph of a box. The space between two paragraphs is the one after the first and
    /// the one before the second, together; the usual one when neither is said.
    #[serde(default)]
    pub space_before: Option<f64>,
    /// The space under it, in the same way.
    #[serde(default)]
    pub space_after: Option<f64>,
    /// How far its lines are from one another, 1 for the usual distance, 1.5 for half as much again; `None` as the
    /// placeholder says.
    #[serde(default)]
    pub line_spacing: Option<f64>,
    /// The size of its characters, in points; `None` for the size of the theme.
    pub size: Option<f64>,
    /// The font of its characters; `None` for the font of the theme.
    pub font: Option<String>,
    /// The click it comes at, in a text that comes paragraph by paragraph ([`crate::RevealBy::Paragraphs`]):
    /// `None` for the click after the paragraph before. It never comes before that one.
    #[serde(default)]
    pub click: Option<u32>,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Paragraph {
    /// Whether it is written from the right to the left.
    pub fn is_rtl(&self) -> bool {
        self.rtl.unwrap_or_else(|| self.text.is_rtl())
    }

    /// A paragraph of plain text, with nothing of its own.
    pub fn plain(text: &str) -> Paragraph {
        Paragraph { text: Text::plain(text), ..Paragraph::default() }
    }

    /// Puts the paragraph at a level of a list, or out of the list with its number.
    pub(crate) fn set_bullet(&mut self, level: Option<u8>) {
        self.bullet = level;
        if level.is_none() {
            (self.numbers, self.start, self.mark) = (None, None, None);
        }
    }
}

/// The text of a text box or of a shape, with how it fits its box.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TextBody {
    /// The paragraphs, in order. An empty box has none.
    pub paragraphs: Vec<Paragraph>,
    /// Where the text sits in the box; `None` for where the placeholder says, else at the top of a text box and
    /// in the middle of a shape.
    pub align: Option<VerticalAlign>,
    /// Whether the text is drawn smaller when it does not fit (PowerPoint's "shrink text
    /// on overflow"). Its sizes stay what they are; only the drawing shrinks.
    pub shrink: bool,
    /// Whether its lines end only where the writer ended them: a longer one goes past the sides of the box
    /// (PowerPoint's "wrap text in shape", switched off).
    pub no_wrap: bool,
    /// Whether its words are bold only where they say so, in a placeholder that makes them all bold.
    pub not_bold: bool,
}

impl TextBody {
    /// A body of paragraphs of plain text, one for each line given.
    pub fn plain(lines: &[&str]) -> TextBody {
        TextBody { paragraphs: lines.iter().map(|line| Paragraph::plain(line)).collect(), ..TextBody::default() }
    }

    /// The number of each paragraph in its list; `None` for one without a number. Each level counts on until a
    /// paragraph of a level above it, a bullet of its own level or a text outside the list. An empty paragraph
    /// outside the list is only room: the count goes on after it.
    ///
    /// ```
    /// use decker_slides::{Paragraph, TextBody};
    ///
    /// let point = |level, numbers: Option<&str>| Paragraph {
    ///     bullet: Some(level),
    ///     numbers: numbers.map(String::from),
    ///     ..Paragraph::plain("A point")
    /// };
    /// let paragraphs = vec![point(0, Some("1.")), point(1, None), point(0, Some("1.")), point(1, Some("a)"))];
    /// let body = TextBody { paragraphs, ..TextBody::default() };
    /// assert_eq!(body.counts(), [Some(1), None, Some(2), Some(1)]);
    /// ```
    pub fn counts(&self) -> Vec<Option<u32>> {
        // The list each level is in: how it is numbered, and its last number.
        let mut lists: Vec<Option<(&str, u32)>> = Vec::new();
        let mut counts = Vec::new();
        for paragraph in &self.paragraphs {
            let Some(level) = paragraph.bullet.map(usize::from) else {
                if !paragraph.text.is_empty() {
                    lists.clear();
                }
                counts.push(None);
                continue;
            };
            lists.resize(level + 1, None);
            let before = lists[level];
            lists[level] = paragraph.numbers.as_deref().map(|numbers| {
                let next = before.filter(|(same, _)| *same == numbers).map_or(1, |(_, last)| last.saturating_add(1));
                (numbers, paragraph.start.unwrap_or(next))
            });
            counts.push(lists[level].map(|(_, number)| number));
        }
        counts
    }

    /// The text of all the paragraphs, without styles, one line each: for a label in a
    /// list, a search, a test.
    pub fn to_plain(&self) -> String {
        let lines: Vec<String> = self.paragraphs.iter().map(|paragraph| paragraph.text.to_plain()).collect();
        lines.join("\n")
    }
}
