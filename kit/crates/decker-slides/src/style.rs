//! The look shared by many elements: lines around shapes, and the fonts and colours a
//! theme gives the text.

use decker_text::Color;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A line drawn around a shape, a text box or the cells of a table.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Stroke {
    /// Its colour.
    pub color: Color,
    /// Its width, in points.
    pub width: f64,
}

/// The fonts and colours of text that sets none of its own, and the colours offered to
/// choose from.
///
/// Every field may be left unset, so that a layout says only what it changes in its theme
/// (see [`Style::over`]).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Style {
    /// The font of the text; `None` for decker's.
    pub font: Option<String>,
    /// The size of the text, in points; `None` for decker's.
    pub size: Option<f64>,
    /// The colour of the text; `None` for black.
    pub color: Option<Color>,
    /// The accent: the colour of what stands out (the current section of a plan, the
    /// header of a table).
    pub accent: Option<Color>,
    /// The colours offered by the colour pickers, the accent first.
    pub palette: Vec<Color>,
}

impl Style {
    /// This style, with what it leaves unset taken from `fallback`.
    ///
    /// ```
    /// use decker_slides::Style;
    ///
    /// let theme = Style { font: Some("Fira Sans".into()), size: Some(20.0), ..Style::default() };
    /// let layout = Style { size: Some(28.0), ..Style::default() };
    /// let both = layout.over(&theme);
    /// assert_eq!((both.font.as_deref(), both.size), (Some("Fira Sans"), Some(28.0)));
    /// ```
    pub fn over(&self, fallback: &Style) -> Style {
        Style {
            // `or_else` runs its closure only when the value is `None`: the clone of the
            // fallback's font is made only when needed.
            font: self.font.clone().or_else(|| fallback.font.clone()),
            size: self.size.or(fallback.size),
            color: self.color.or(fallback.color),
            accent: self.accent.or(fallback.accent),
            palette: if self.palette.is_empty() { fallback.palette.clone() } else { self.palette.clone() },
        }
    }
}
