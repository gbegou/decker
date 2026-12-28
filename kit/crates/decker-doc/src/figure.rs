//! Figures: pictures with their captions.
//!
//! A picture is a file of the document's folder: an image (`figures/tank.png`), or a
//! **drawing** made with decker's canvas. A drawing is a folder whose name ends in
//! `.drawing` (`figures/pump.drawing/`), holding a presentation of one slide in the file
//! of presentations, `presentation.toml`; the slide has the size of the drawing. The
//! figure names the folder as it would name an image: `![The pump.](figures/pump.drawing)`.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::picture_info::CreditPlace;

/// A figure: one picture, or several side by side as panels (a), (b)…, with a caption for
/// the whole.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Figure {
    /// The pictures. One for an ordinary figure; several make panels.
    pub pictures: Vec<Picture>,
    /// The caption of the whole figure.
    pub caption: Text,
    /// Its width as a fraction of the width of the text, from 0 to 1; `None` for the
    /// layout's default.
    pub width: Option<f64>,
}

/// One picture of a figure.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Picture {
    /// The file, relative to the document's folder: an image, a decker drawing, a Typst
    /// source.
    pub source: String,
    /// Its own caption when it is a panel of several; empty otherwise.
    pub caption: Text,
    /// Its own label when it is a panel (`fig:tank-a`); `None` otherwise.
    pub label: Option<String>,
    /// What the picture shows, for those who cannot see it: read out by screen readers,
    /// kept in tagged PDF, Word and HTML.
    pub alt: String,
    /// What is cut off the picture; `None` shows all of it.
    pub crop: Option<Crop>,
    /// Where its credit is printed here. The credit itself is the picture's, wherever it is used:
    /// see [`crate::PictureInfo`].
    #[serde(default)]
    pub credit: CreditPlace,
    /// The attributes decker does not know, as they are written, of a picture among several. Those of a figure of one
    /// picture are the figure's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<String>,
}

/// The ending of the name of a drawing's folder.
pub const DRAWING_ENDING: &str = ".drawing";

/// The file inside a drawing's folder that holds the drawing: a presentation of one slide.
pub const DRAWING_FILE: &str = "presentation.toml";

impl Picture {
    /// Whether the picture is a drawing made with decker's canvas, not an image: its
    /// file is a folder whose name ends in `.drawing`.
    ///
    /// ```
    /// use decker_doc::Picture;
    ///
    /// let drawing = Picture { source: "figures/pump.drawing".into(), ..Picture::default() };
    /// assert!(drawing.is_drawing());
    /// assert!(!Picture { source: "figures/pump.png".into(), ..Picture::default() }.is_drawing());
    /// ```
    pub fn is_drawing(&self) -> bool {
        is_drawing(&self.source)
    }
}

/// Whether a path names a drawing: a folder whose name ends in `.drawing`.
pub fn is_drawing(source: &str) -> bool {
    let name = source.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    name.len() > DRAWING_ENDING.len() && name.ends_with(DRAWING_ENDING)
}

/// The file that holds a drawing, from the drawing's path: `figures/pump.drawing` gives
/// `figures/pump.drawing/presentation.toml`.
pub fn drawing_file(source: &str) -> String {
    format!("{}/{DRAWING_FILE}", source.trim_end_matches('/'))
}

/// The name of the picture a drawing is turned into where a drawing cannot go as it is
/// (the pages, an export): beside its folder, with the ending of the picture's format.
/// `figures/pump.drawing` with `svg` gives `figures/pump.drawing.svg`.
pub fn drawing_picture(source: &str, extension: &str) -> String {
    format!("{}.{extension}", source.trim_end_matches('/'))
}

/// What is cut off the edges of a picture, in points (1/72 of an inch) of its natural
/// size.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Crop {
    /// Cut off the left edge.
    pub left: f64,
    /// Cut off the bottom edge.
    pub bottom: f64,
    /// Cut off the right edge.
    pub right: f64,
    /// Cut off the top edge.
    pub top: f64,
}
