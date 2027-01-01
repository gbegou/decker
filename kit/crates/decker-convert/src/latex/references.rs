//! Cross-references as commands of LaTeX, with the words the pages have.
//!
//! The words are written out around the command that prints the number: `\hyperref[fig:tank]{Figure~\ref*{fig:tank}}`.
//! `\autoref` would print a word of its own, neither that of the layout nor that of the sentence.

use decker_doc::{BlockKind, Piece, Says, Target};
use decker_layout::Counted;

use super::blocks::bookmark;
use super::{escape, Writer};

impl Writer<'_> {
    /// A cross-reference: the words its sentence says it with, and what each of its labels prints.
    pub(super) fn reference(&self, pieces: &[Piece]) -> String {
        pieces.iter().map(|piece| self.piece(piece)).collect()
    }

    /// A piece of a reference.
    fn piece(&self, piece: &Piece) -> String {
        let (label, before, shown, after) = match piece {
            Piece::Words(words) => return escape(words),
            Piece::Place { label, before, shown, after } => (label.as_str(), escape(before), *shown, escape(after)),
        };
        // The star: without the link that `hyperref` makes of a number.
        let star = if self.layout.references.links { "" } else { "*" };
        // A class that numbers no heading has only the title of one to say.
        let is_bare = self.layout.latex_class.journal().latex.bare_headings > 0;
        match (shown, self.numbers.labels.get(label)) {
            (Says::Page, _) => format!("{before}\\pageref{star}{{{label}}}{after}"),
            (Says::Title, Some(target)) => self.title_of(target, label, is_bare),
            (Says::Number, Some(target)) if is_bare && self.is_heading(target) => self.title_of(target, label, true),
            (Says::Number, Some(target)) => self.number_of(target, label, &before, &after),
            (_, None) => format!("{before}\\ref{star}{{{label}}}{after}"),
        }
    }

    /// The title of a heading, as a reference to it. `is_unknown` when the class does not give it to `\nameref`.
    fn title_of(&self, target: &Target, label: &str, is_unknown: bool) -> String {
        let title = match self.document.block(target.block).map(|block| &block.kind) {
            // The words are enough: a title may itself hold a cross-reference.
            Some(BlockKind::Heading(heading)) => escape(&bookmark(&heading.text)),
            _ => escape(&target.title),
        };
        match (self.layout.references.links, is_unknown) {
            (true, false) => format!("\\nameref{{{label}}}"),
            (true, true) => format!("\\hyperref[{label}]{{{title}}}"),
            (false, _) => title,
        }
    }

    /// The number of a thing, between the words around it.
    fn number_of(&self, target: &Target, label: &str, before: &str, after: &str) -> String {
        let links = self.layout.references.links;
        let kind = target.number.kind;
        if kind == Counted::Equation && links && (before, after) == ("(", ")") && self.equation_margin().is_empty() {
            // The parentheses stay upright in a slanted text, too.
            return format!("\\eqref{{{label}}}");
        }
        // The number that some classes give to an appendix has its word already.
        let says_appendix = kind == Counted::Appendix && self.layout.latex_class.journal().latex.says_appendix;
        let before = if says_appendix { "" } else { before };
        match (links, before.is_empty() && after.is_empty()) {
            (true, true) => format!("\\ref{{{label}}}"),
            (true, false) => format!("\\hyperref[{label}]{{{before}\\ref*{{{label}}}{after}}}"),
            (false, _) => format!("{before}\\ref*{{{label}}}{after}"),
        }
    }

    /// Whether a thing is a heading.
    fn is_heading(&self, target: &Target) -> bool {
        self.document.block(target.block).is_some_and(|block| matches!(block.kind, BlockKind::Heading(_)))
    }
}
