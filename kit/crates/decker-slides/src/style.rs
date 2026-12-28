//! The style shared by many elements: lines around shapes, and the fonts and colors a
//! theme gives the text.

use decker_text::{Color, Paint};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A line drawn around a shape, a text box or the cells of a table.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Stroke {
    /// Its color.
    pub color: Paint,
    /// Its width, in points.
    pub width: f64,
    /// Whether it is broken into dashes or dots.
    #[serde(default)]
    pub dash: Dash,
}

impl Stroke {
    /// A line in one piece.
    pub fn new(color: impl Into<Paint>, width: f64) -> Stroke {
        Stroke { color: color.into(), width, dash: Dash::Solid }
    }
}

/// How a line is broken. The dashes and the dots are as long as the line is wide says, as in PowerPoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Dash {
    /// In one piece.
    #[default]
    Solid,
    /// Dashes: `- - -`.
    Dashed,
    /// Round dots: `. . .`.
    Dotted,
    /// A dash, a dot: `- . -`.
    DashDotted,
}

/// The fonts and colors of text that sets none of its own, and the colors offered to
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
    /// The color of the text; `None` for black.
    pub color: Option<Color>,
    /// The accent: the color of what stands out (the current section of an outline, the
    /// header of a table).
    pub accent: Option<Color>,
    /// What is said quietly (the foot, a subtitle); `None` for a gray.
    pub quiet: Option<Color>,
    /// Other colors that go together, five at most: the roles `color1` to `color5` of what is
    /// painted with the theme's colors (see [`crate::Colors`]).
    pub palette: Vec<Color>,
}

/// The text of a table, as a share of that of the slide.
const OF_TABLES: f64 = 0.75;

impl Style {
    /// The size of the text of a table with none of its own: smaller than that of the slide, as
    /// a table holds more in the same room.
    ///
    /// ```
    /// use decker_slides::Style;
    ///
    /// assert_eq!(Style { size: Some(24.0), ..Style::default() }.table_size(), Some(18.0));
    /// ```
    pub fn table_size(&self) -> Option<f64> {
        self.size.map(|size| size * OF_TABLES)
    }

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
            quiet: self.quiet.or(fallback.quiet),
            palette: if self.palette.is_empty() { fallback.palette.clone() } else { self.palette.clone() },
        }
    }
}
