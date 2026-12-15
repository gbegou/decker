//! The text of a text box or a shape: paragraphs of rich text.
//!
//! The characters, their styles and the atoms (formulas, citations, notes) are a
//! [`decker_text::Text`], exactly as in a document. What a slide adds is per paragraph: its
//! alignment, its bullet, its size and font. A size and a font belong to the paragraph and
//! not to the characters, because [`decker_text::CharStyle`] is shared with documents,
//! whose sizes and fonts come from the layout.

use decker_doc::Align;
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
    /// How its lines are aligned.
    pub align: Align,
    /// Its bullet: `None` for none, `Some(0)` for a first-level bullet, `Some(1)` for a
    /// bullet under it, and so on.
    pub bullet: Option<u8>,
    /// The size of its characters, in points; `None` for the size of the theme.
    pub size: Option<f64>,
    /// The font of its characters; `None` for the font of the theme.
    pub font: Option<String>,
}

impl Paragraph {
    /// A paragraph of plain text, with nothing of its own.
    pub fn plain(text: &str) -> Paragraph {
        Paragraph { text: Text::plain(text), ..Paragraph::default() }
    }
}

/// The text of a text box or of a shape, with how it fits its box.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TextBody {
    /// The paragraphs, in order. An empty box has none.
    pub paragraphs: Vec<Paragraph>,
    /// Where the text sits in the box.
    pub align: VerticalAlign,
    /// Whether the text is drawn smaller when it does not fit (PowerPoint's "shrink text
    /// on overflow"). Its sizes stay what they are; only the drawing shrinks.
    pub shrink: bool,
}

impl TextBody {
    /// A body of paragraphs of plain text, one for each line given.
    pub fn plain(lines: &[&str]) -> TextBody {
        TextBody { paragraphs: lines.iter().map(|line| Paragraph::plain(line)).collect(), ..TextBody::default() }
    }

    /// The text of all the paragraphs, without styles, one line each: for a label in a
    /// list, a search, a test.
    pub fn to_plain(&self) -> String {
        let lines: Vec<String> = self.paragraphs.iter().map(|paragraph| paragraph.text.to_plain()).collect();
        lines.join("\n")
    }
}
