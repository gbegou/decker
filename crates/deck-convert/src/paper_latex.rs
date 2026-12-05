//! A written document as a LaTeX project, with the class of its layout.

use std::path::Path;

use deck_core::paper::Paper;

/// What an export wrote and what it could not carry.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LatexExport {
    /// The files written, relative to the output folder.
    pub files: Vec<String>,
    pub warnings: Vec<String>,
}

/// Writes the document of `paper_dir` as a LaTeX project in `out_dir`:
/// `main.tex`, the bibliography, the notations, the figures.
pub fn export_latex(_paper: &Paper, _paper_dir: &Path, _out_dir: &Path) -> Result<LatexExport, String> {
    Err("the LaTeX export is not written yet".into())
}
