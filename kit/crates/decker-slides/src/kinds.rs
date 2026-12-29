//! The kinds of elements, but shapes (`shape.rs`): one structure each.
//!
//! Tables and pictures hold the structures of documents ([`decker_doc::Table`],
//! [`decker_doc::Picture`]), with what a slide adds around them.

use decker_doc::{Picture, Table};
use decker_text::Paint;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::Element;
use crate::shape::PathNode;
use crate::style::Stroke;
use crate::text::TextBody;

/// A box of text.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TextBox {
    /// The placeholder of the slide's layout this box fills (`title`, `body2`), by name;
    /// `None` for a box of its own. A box that fills a placeholder takes its style (size,
    /// font, bullets…) from it, wherever its paragraphs set none.
    pub placeholder: Option<String>,
    /// The text.
    pub body: TextBody,
    /// The color inside the box; `None` for none.
    pub fill: Option<Paint>,
    /// The line around the box; `None` for none.
    pub stroke: Option<Stroke>,
}

/// The shape a picture is cut to.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Mask {
    /// Its rectangle: nothing is cut.
    #[default]
    Rectangle,
    /// The ellipse inside its rectangle.
    Ellipse,
    /// Its rectangle with rounded corners, the radius a fraction (0 to 0.5) of the shorter
    /// side.
    Rounded(f64),
    /// A closed path of its own, in fractions of its rectangle: a star, an arrow, an outline drawn by hand.
    Path(Vec<PathNode>),
}

/// A picture placed on a slide.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PictureBox {
    /// The picture, as in a figure of a document: its file, its description, what is cut
    /// off it. Its caption, when there is one, is printed under it; its label is not used.
    pub picture: Picture,
    /// The shape it is cut to.
    pub mask: Mask,
    /// Drawn flipped, left to right.
    pub flip_horizontal: bool,
    /// Drawn flipped, top to bottom.
    pub flip_vertical: bool,
    /// Whether a white plate is behind it, for a figure made for a white page whose axes are not seen
    /// on a dark slide. `None`: there is one when the slide is dark (see [`PictureBox::has_plate`]).
    pub plate: Option<bool>,
    /// How much of it is seen, from 0 (nothing) to 1; `None` for all of it.
    pub opacity: Option<f64>,
}

impl PictureBox {
    /// Whether the picture stands on a white plate, on a slide that is dark or not. A logo of a theme or a
    /// layout was made for its background: it has one only when asked.
    pub fn has_plate(&self, dark: bool, of_layout: bool) -> bool {
        self.plate.unwrap_or(dark && !of_layout)
    }
}

/// When a video starts playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Play {
    /// As soon as it is shown.
    #[default]
    WhenShown,
    /// When the presenter clicks the button drawn over it.
    OnClick,
}

/// A video (`mp4`, `webm`), or an animated picture (`gif`), played on the slide.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Video {
    /// The file, relative to the presentation's folder.
    pub source: String,
    /// A still picture shown before it plays, and wherever it cannot play (a PDF, a
    /// thumbnail); `None` for none.
    pub poster: Option<String>,
    /// When it starts playing.
    pub play: Play,
    /// Whether it starts again at the end, rather than stopping on its last picture.
    pub looping: bool,
    /// Its length in seconds, when known.
    pub duration: Option<f64>,
    /// Whether its sound is heard.
    pub sound: bool,
}

/// The color of the cells of a table that have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct CellFill {
    /// The row, from 0.
    pub row: usize,
    /// The column, from 0.
    pub column: usize,
    /// The color inside the cell.
    pub color: Paint,
}

/// A table placed on a slide.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TableBox {
    /// The table, as in a document: its grid of texts, its columns, its header rows, its
    /// merged cells. The table fills the element's rectangle.
    pub table: Table,
    /// The cells that have a color of their own.
    pub fills: Vec<CellFill>,
    /// The lines between the cells; `None` for a table without rules.
    pub stroke: Option<Stroke>,
    /// The size of the text of the cells, in points; `None` for the theme's.
    pub size: Option<f64>,
    /// The height of each row, as a share of the table's; empty for rows as high as one another. A row whose text
    /// needs more takes it.
    #[serde(default)]
    pub heights: Vec<f64>,
    /// Whether its first column is at the right, as in a text in Arabic or Hebrew.
    #[serde(default)]
    pub rtl: bool,
}

impl TableBox {
    /// The color of a cell, if it has one.
    pub fn fill(&self, row: usize, column: usize) -> Option<Paint> {
        let fill = self.fills.iter().find(|fill| fill.row == row && fill.column == column)?;
        Some(fill.color)
    }

    /// Makes the heights shares of a whole again, one a row, or none when they say nothing. Gives what they came to.
    pub fn settle_heights(&mut self) -> f64 {
        let total: f64 = self.heights.iter().sum();
        let is_sound = self.heights.len() == self.table.rows.len()
            && total.is_finite()
            && total > 0.0
            && self.heights.iter().all(|height| *height >= 0.0);
        if !is_sound {
            self.heights.clear();
            return 1.0;
        }
        // Shares that are a whole but for the last figures stay as they are written.
        if (total - 1.0).abs() > 1e-6 {
            self.heights.iter_mut().for_each(|height| *height /= total);
        }
        total
    }
}

/// A displayed formula.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Formula {
    /// The formula, in Typst's math (`E = m c^2`), with the presentation's notations.
    pub source: String,
    /// Its size, in points; `None` for the theme's size of text.
    pub size: Option<f64>,
    /// Its color; `None` for the theme's color of text.
    pub color: Option<Paint>,
    /// What it says, in words, for people who listen to the PDF; empty for the words decker
    /// makes from the formula.
    #[serde(default)]
    pub alt: String,
}

/// Typst markup typeset into the element's rectangle: a drawing, a plot, anything Typst
/// and its packages make.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TypstBox {
    /// The markup.
    pub source: String,
}

impl TypstBox {
    /// Whether it is a chart whose numbers the panel shows in a table: one read from an Office
    /// file, or inserted by the command Chart. Its first line says so.
    ///
    /// ```
    /// use decker_slides::TypstBox;
    ///
    /// assert!(TypstBox { source: "// A chart. Its numbers are below".into() }.is_chart());
    /// assert!(!TypstBox { source: "#circle()".into() }.is_chart());
    /// ```
    pub fn is_chart(&self) -> bool {
        self.source.starts_with("// A chart")
    }
}

/// The sections of the presentation as a list, the one the slide belongs to stressed and
/// its subsections under it: an "outline" slide that comes back at each section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Outline {
    /// The size of its text, in points; `None` for the theme's.
    pub size: Option<f64>,
    /// The color of the other sections; `None` for gray.
    pub color: Option<Paint>,
    /// The color of the current section; `None` for the theme's accent.
    pub highlight: Option<Paint>,
    /// Whether the subsections of the current section are listed under it.
    pub subsections: bool,
}

impl Default for Outline {
    /// An outline with the subsections of the current section.
    fn default() -> Outline {
        Outline { size: None, color: None, highlight: None, subsections: true }
    }
}

/// The list of the entries the presentation cites, in its citation style: the
/// "References" slide. Typst prints the list once, so only the first such element of the
/// presentation shows it; the list holds only the entries cited somewhere.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct References {
    /// The size of its text, in points; `None` for a size that suits a slide (18).
    pub size: Option<f64>,
}

/// The credits of the pictures of the presentation, those that no slide prints included: the last slide of
/// a talk.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Credits {
    /// The size of its text, in points; `None` for a size that suits a slide (18).
    pub size: Option<f64>,
}

/// The notations the slides use, with what each stands for and its units, group by group: the
/// "Symbols" slide of a talk. What it lists is in the `notations.toml` of the presentation.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SymbolList {
    /// The size of its text, in points; `None` for a size that suits a slide (18).
    pub size: Option<f64>,
}

/// Elements moved, resized and built together.
///
/// The rectangles of its elements are fractions of the group's rectangle, so that moving
/// or resizing the group is one change, of the group only.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Group {
    /// Its elements, the first at the back.
    pub elements: Vec<Element>,
}
