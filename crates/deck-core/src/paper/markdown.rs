//! The document as Markdown: its save format, `paper.md`.
//!
//! Readable and diff-friendly, in Markdown's clothes rather than
//! rule-abiding Markdown: maths is in Typst syntax.

use super::Paper;

/// The document's Markdown text.
pub fn to_markdown(_paper: &Paper) -> String {
    String::new()
}

/// Reads a document from its Markdown text.
pub fn from_markdown(_text: &str) -> Result<Paper, String> {
    Err("reading Markdown is not written yet".into())
}
