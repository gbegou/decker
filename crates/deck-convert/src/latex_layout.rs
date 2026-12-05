//! A layout to and from LaTeX: the class and preamble that set it up, and
//! the layout a LaTeX document's preamble describes.

use deck_core::paper::Layout;

/// The start of a LaTeX document for a layout: `\documentclass` (the
/// layout's class, else `article`) and the settings the class does not
/// make (page, margins, columns, fonts, spacing).
pub fn to_latex(_layout: &Layout) -> String {
    String::new()
}

/// The layout a LaTeX source describes (a document or a template: what is
/// before `\begin{document}`), with what was not understood.
pub fn from_latex(_source: &str) -> Result<(Layout, Vec<String>), String> {
    Err("reading a LaTeX layout is not written yet".into())
}
