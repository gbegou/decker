//! The formulas of a LaTeX document, as Typst math.
//!
//! This file is the one place of the importer that calls the conversion of formulas.

use decker_tex::{Math, Node};

use crate::math::from_latex::{math_with, FormulaLine};

use super::Importer;

/// A formula read from LaTeX.
pub(super) struct Formula {
    /// The formula in Typst's math.
    pub typst: String,
    /// Whether it has a number, when it is on a line of its own.
    pub numbered: bool,
    /// The label LaTeX gives it, if it has one.
    pub label: Option<String>,
    /// Its lines, when each is an equation of its own in decker (`\begin{align}`): empty otherwise, and the
    /// label is then that of the whole.
    pub lines: Vec<FormulaLine>,
}

impl Importer<'_> {
    /// Converts a formula of the source. `node` is the node of the formula, for the
    /// place of what cannot be converted. Each problem is reported, with the name of
    /// the command when it is one that is not known (once for each name).
    pub(super) fn formula(&mut self, math: &Math, node: &Node) -> Formula {
        let converted = math_with(math, self.symbols.names());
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
                _ => self.report(problem.code, span, problem.message),
            }
        }
        if !converted.lines.is_empty() {
            return Formula { typst: converted.typst, numbered: true, label: None, lines: converted.lines };
        }
        // A formula of several lines may label each; decker numbers the formula as a
        // whole, so the first label names it and the others stand for it.
        let mut labels = converted.labels.into_iter().filter(|label| !label.is_empty());
        let label = labels.next();
        if let Some(first) = &label {
            for other in labels.filter(|other| other != first) {
                self.report(
                    "latex.label-of-a-line",
                    node.span,
                    format!(
                        "The label \"{other}\" is on one line of a formula, which has a single number: \
                         cross-references to it lead to the whole formula."
                    ),
                );
                self.aliases.insert(other, first.clone());
            }
        }
        Formula { typst: converted.typst, numbered: converted.numbered, label, lines: Vec::new() }
    }
}
