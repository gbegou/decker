//! Figures: pictures with their captions.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A figure: one picture, or several side by side as panels (a), (b)…, with a caption for
/// the whole.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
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
}

/// What is cut off the edges of a picture, in points (1/72 of an inch) of its natural
/// size.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS)]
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
