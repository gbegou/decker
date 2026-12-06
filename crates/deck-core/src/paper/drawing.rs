//! A drawing made with decker's shapes, used as a figure of a written
//! document: a file `figures/name.fig.json` of the document's folder. It
//! holds what a slide holds (shapes, text boxes, formulas, pictures) on a
//! canvas of its own size, and is drawn by the slide renderer.

use serde::{Deserialize, Serialize};

use super::Paper;
use crate::model::{Color, Deck, Element, Slide, Theme};

/// The extension of a drawing's file.
pub const DRAWING_EXTENSION: &str = ".fig.json";

/// The version of the drawing format this code writes.
pub const DRAWING_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub version: u32,
    /// The canvas, in points: at a figure width of 100 %, `width` is the
    /// width of the text.
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Color>,
    #[serde(default)]
    pub elements: Vec<Element>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self { version: DRAWING_VERSION, width: 360.0, height: 200.0, background: None, elements: vec![] }
    }
}

/// Whether a figure's file is a drawing.
pub fn is_drawing(src: &str) -> bool {
    src.to_lowercase().ends_with(DRAWING_EXTENSION)
}

/// The virtual picture of a drawing: `figures/a.fig.json` is drawn as
/// `figures/a.fig.svg`.
pub fn drawing_picture(src: &str) -> String {
    let stem = &src[..src.len().saturating_sub(".json".len())];
    format!("{stem}.svg")
}

impl Drawing {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let drawing: Drawing = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if drawing.version > DRAWING_VERSION {
            return Err(format!(
                "this drawing was made by a newer decker (format {}, this one reads {DRAWING_VERSION})",
                drawing.version
            ));
        }
        if !(drawing.width > 0.0 && drawing.height > 0.0 && drawing.width.is_finite() && drawing.height.is_finite()) {
            return Err("the drawing has no size".into());
        }
        Ok(drawing)
    }

    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
        text.push('\n');
        text
    }

    /// The drawing as a deck of one slide, for everything that draws or
    /// edits slides. `paper` gives what its text takes from the document:
    /// the font, the size and the notations of its formulas.
    pub fn to_deck(&self, paper: Option<&Paper>) -> Deck {
        let mut deck = Deck { width: self.width, height: self.height, ..Default::default() };
        if let Some(paper) = paper {
            deck.math_preamble = paper.math_preamble.clone();
            deck.notations = paper.notations.clone();
            // Without a font of its own, a document is in Typst's.
            let font = paper.layout.font.clone().unwrap_or_else(|| "Libertinus Serif".into());
            deck.theme = Theme { font: Some(font), size: Some(paper.layout.size), ..Default::default() };
        }
        deck.slides.push(Slide { background: self.background, elements: self.elements.clone(), ..Default::default() });
        deck
    }

    /// The drawing a one-slide deck holds (see [`Self::to_deck`]).
    pub fn from_deck(deck: &Deck) -> Self {
        let slide = deck.slides.first();
        Self {
            version: DRAWING_VERSION,
            width: deck.width,
            height: deck.height,
            background: slide.and_then(|s| s.background),
            elements: slide.map(|s| s.elements.clone()).unwrap_or_default(),
        }
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(BASE64[(n >> 18) as usize & 63] as char);
        out.push(BASE64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { BASE64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { BASE64[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A slide's SVG with the pictures it refers to by a path held in it, so
/// that it stands alone: `read` gives a file of the document's folder.
pub fn inline_pictures(svg: &str, read: impl Fn(&str) -> Option<Vec<u8>>) -> String {
    const MARKER: &str = "xlink:href=\"";
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find(MARKER) {
        let after = &rest[i + MARKER.len()..];
        let Some(end) = after.find('"') else { break };
        let src = &after[..end];
        out.push_str(&rest[..i + MARKER.len()]);
        let mime = match src.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
            Some("png") => Some("image/png"),
            Some("jpg" | "jpeg") => Some("image/jpeg"),
            Some("gif") => Some("image/gif"),
            Some("svg") => Some("image/svg+xml"),
            Some("webp") => Some("image/webp"),
            _ => None,
        };
        let local = !src.starts_with("data:") && !src.contains("://") && !src.starts_with('#');
        let found = match mime {
            Some(mime) if local => read(src).map(|bytes| (mime, bytes)),
            _ => None,
        };
        match found {
            Some((mime, bytes)) => {
                out.push_str("data:");
                out.push_str(mime);
                out.push_str(";base64,");
                out.push_str(&base64(&bytes));
            }
            None => out.push_str(src),
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Rect, Shape};

    #[test]
    fn a_drawing_is_a_slide_of_its_own_size() {
        let mut drawing = Drawing { width: 300.0, height: 120.0, ..Default::default() };
        drawing
            .elements
            .push(Element::Shape(Shape { rect: Rect { x: 10.0, y: 10.0, w: 100.0, h: 50.0 }, ..Default::default() }));
        let text = drawing.to_json();
        assert!(text.starts_with("{\n  \"version\": 1,\n  \"width\": 300.0,") && text.ends_with("}\n"), "{text}");
        assert_eq!(Drawing::from_json(&text).unwrap(), drawing);
        // As a deck: one slide, the document's font and notations.
        let mut paper = Paper::default();
        paper.layout.font = Some("Libertinus Serif".into());
        paper.layout.size = 10.0;
        paper.math_preamble = "#let u = $bold(u)$".into();
        let deck = drawing.to_deck(Some(&paper));
        assert_eq!((deck.width, deck.height, deck.slides.len()), (300.0, 120.0, 1));
        assert_eq!(deck.theme_of(&deck.slides[0]).defaults().size, Some(10.0));
        assert_eq!(deck.math_preamble, paper.math_preamble);
        assert_eq!(Drawing::from_deck(&deck), drawing);
        let svg = crate::svg::render_slide(&deck, &deck.slides[0]);
        assert!(svg.contains("viewBox=\"0 0 300 120\""), "{svg}");
        // What cannot be a drawing.
        assert!(Drawing::from_json("{}").is_err());
        assert!(Drawing::from_json(r#"{"version": 9, "width": 1, "height": 1}"#).unwrap_err().contains("newer"));
        assert!(Drawing::from_json(r#"{"version": 1, "width": 0, "height": 1}"#).is_err());
    }

    #[test]
    fn names_and_pictures() {
        assert!(is_drawing("figures/a.fig.json") && is_drawing("figures/A.FIG.JSON") && !is_drawing("figures/a.json"));
        assert_eq!(drawing_picture("figures/a.fig.json"), "figures/a.fig.svg");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        let svg = r##"<image xlink:href="assets/a.png"/><use xlink:href="#g1"/><image xlink:href="assets/none.png"/>"##;
        let out = inline_pictures(svg, |path| (path == "assets/a.png").then(|| b"Man".to_vec()));
        assert_eq!(
            out,
            r##"<image xlink:href="data:image/png;base64,TWFu"/><use xlink:href="#g1"/><image xlink:href="assets/none.png"/>"##
        );
    }
}
