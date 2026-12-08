//! The formulas of a LaTeX document, as Typst math.
//!
//! This file is the one place of the importer that calls the conversion of formulas.

use decker_tex::{Math, Node};

use super::Importer;

/// A formula read from LaTeX.
pub(super) struct Formula {
    /// The formula in Typst's math.
    pub typst: String,
}

impl Importer<'_> {
    /// Converts a formula of the source. `node` is the node of the formula, for the
    /// place of what cannot be converted.
    // TODO(stage 7): call `crate::math::from_latex` once that module is merged; until
    // then the LaTeX source stands in.
    pub(super) fn formula(&mut self, math: &Math, node: &Node) -> Formula {
        let _ = node;
        Formula { typst: decker_tex::text_of(&math.body).trim().to_string() }
    }
}
