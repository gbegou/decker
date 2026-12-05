//! Typst maths to LaTeX maths, for the LaTeX export of written documents.

/// The LaTeX source of a formula written in Typst math syntax (what is
/// between the `$`), without delimiters.
pub fn to_latex(_source: &str) -> Result<String, String> {
    Err("converting Typst maths to LaTeX is not written yet".into())
}
