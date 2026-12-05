//! The layout of a written document: everything about its look that is
//! not its content. Typst renders it (`deck_typst::paper::layout`); it is
//! exported to and imported from Typst templates and LaTeX preambles, and
//! may name the LaTeX class the LaTeX export uses as it is (a journal's,
//! an institution's).

use serde::{Deserialize, Serialize};

/// Page margins, in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl Margins {
    pub fn all(v: f64) -> Self {
        Self { top: v, bottom: v, left: v, right: v }
    }
}

/// The LaTeX class a layout stands for: the LaTeX export uses it, and the
/// on-screen look only approximates it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LatexClass {
    /// `article`, `report`, `jfm`, `elsarticle`…
    pub name: String,
    /// The class options (`12pt`, `twocolumn`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Lines for the preamble, after the class (packages, settings).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preamble: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The layout's name (`A4 article`, `JFM`).
    #[serde(default)]
    pub name: String,
    /// The page, in points.
    pub width: f64,
    pub height: f64,
    pub margins: Margins,
    /// One or two columns of text.
    #[serde(default = "one")]
    pub columns: u8,
    /// The gap between two columns, in points.
    #[serde(default = "gutter")]
    pub gutter: f64,
    /// The text font; the engine's serif default when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The text size, in points.
    pub size: f64,
    /// The space between lines, as a multiple of the text size (0.65 is
    /// Typst's default leading).
    #[serde(default = "leading")]
    pub leading: f64,
    #[serde(default = "yes")]
    pub justify: bool,
    /// The first line of a paragraph is indented by this many points
    /// (0: paragraphs are spaced instead).
    #[serde(default)]
    pub indent: f64,
    /// Headings are numbered (1, 1.1…).
    #[serde(default = "yes")]
    pub heading_numbers: bool,
    /// The font of the headings; the text font when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_font: Option<String>,
    /// The size of level 1, 2 and 3 headings, in points.
    #[serde(default = "heading_sizes")]
    pub heading_sizes: [f64; 3],
    /// Pages are numbered at the foot.
    #[serde(default = "yes")]
    pub page_numbers: bool,
    /// The LaTeX class it stands for, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex_class: Option<LatexClass>,
    /// A Typst template of the document's `typst/` folder applied as it
    /// is (`template.typ`, whose `template` function wraps the document),
    /// instead of the settings above, for display and PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typst_template: Option<String>,
}

fn one() -> u8 {
    1
}
fn gutter() -> f64 {
    18.0
}
fn leading() -> f64 {
    0.65
}
fn yes() -> bool {
    true
}
fn heading_sizes() -> [f64; 3] {
    [14.0, 12.0, 11.0]
}

impl Default for Layout {
    /// A4, 25 mm margins, 11 pt, one column.
    fn default() -> Self {
        Self {
            name: "A4 article".into(),
            width: 595.28,
            height: 841.89,
            margins: Margins::all(70.87),
            columns: 1,
            gutter: gutter(),
            font: None,
            size: 11.0,
            leading: leading(),
            justify: true,
            indent: 0.0,
            heading_numbers: true,
            heading_font: None,
            heading_sizes: heading_sizes(),
            page_numbers: true,
            latex_class: None,
            typst_template: None,
        }
    }
}
