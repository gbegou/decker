//! The formulas of a document, as LaTeX.
//!
//! A formula of a decker document is Typst math; `crate::math::latex` writes it as
//! LaTeX math. This file is the one place of the exporter that calls it, and says
//! which names are the document's notations.

use decker_science::notations::NotationSet;

use crate::math::latex::of_language;

/// A formula written as LaTeX math.
pub(super) struct Formula {
    /// The source, without delimiters.
    pub latex: String,
    /// The environment a displayed formula of several lines goes in, inside its
    /// equation: `aligned` when its lines are aligned at a point, `gathered` when they
    /// are only one under the other; `None` for a formula of one line.
    pub inside: Option<&'static str>,
    /// The packages it needs.
    pub packages: Vec<&'static str>,
}

/// Writes a formula of a text in `language` as LaTeX math. The names of `notations` become the commands that
/// `notations.tex` defines.
///
/// # Errors
///
/// A sentence saying what LaTeX cannot be told, or which name is unknown.
pub(super) fn formula(source: &str, language: &str, notations: Option<&NotationSet>) -> Result<Formula, String> {
    // How many arguments a notation takes; `None` for a name that is not a notation.
    let arguments = |name: &str| {
        let found = notations?.notations.iter().find(|notation| notation.name == name)?;
        Some(usize::from(found.arguments))
    };
    match crate::math::latex::convert(&of_language(source, language), &arguments) {
        Ok(done) => {
            let inside = match (done.aligned, done.multiline) {
                (true, _) => Some("aligned"),
                (false, true) => Some("gathered"),
                (false, false) => None,
            };
            Ok(Formula { latex: done.latex, inside, packages: done.packages })
        }
        Err(error) => Err(error.to_string()),
    }
}
