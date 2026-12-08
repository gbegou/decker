//! The formulas of a LaTeX document, as Typst math.
//!
//! This file is the one place of the importer that calls the conversion of formulas.

use decker_tex::{Math, Node};

use crate::math::from_latex::math_to_typst;

use super::Importer;

/// A formula read from LaTeX.
pub(super) struct Formula {
    /// The formula in Typst's math.
    pub typst: String,
    /// Whether it has a number, when it is on a line of its own.
    pub numbered: bool,
    /// The label LaTeX gives it, if it has one.
    pub label: Option<String>,
}

impl Importer<'_> {
    /// Converts a formula of the source. `node` is the node of the formula, for the
    /// place of what cannot be converted. Each problem is reported, with the name of
    /// the command when it is one that is not known (once for each name).
    pub(super) fn formula(&mut self, math: &Math, node: &Node) -> Formula {
        let converted = math_to_typst(math);
        for problem in converted.problems {
            // The place the conversion gives is in the source when the formula was
            // written there, and nowhere when it comes from a macro: the formula
            // itself is then the place.
            let span = if problem.span.end <= self.source.len() && problem.span.start < problem.span.end {
                problem.span
            } else {
                node.span
            };
            match problem.name {
                Some(name) if !self.unknown.insert(format!("math {name}")) => {}
                _ => self.remark(problem.code, span, problem.message),
            }
        }
        Formula { typst: converted.typst, numbered: converted.numbered, label: converted.labels.into_iter().next() }
    }
}
