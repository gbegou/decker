//! Formulas: whether Typst can read one before it is put in the source.
//!
//! It promises that a formula with a mistake costs only itself: put in as it is, it could stop the
//! whole document from being typeset. What reads well and still means nothing is found later, by
//! compiling (see [`super::Options::refused`]).

use decker_text::nesting::formula_is_too_deep;
use typst::syntax::{parse_math, SyntaxKind, SyntaxNode};

/// Whether a formula can be put between dollars as it is.
///
/// A formula with a mistake in it would stop the whole document from being typeset; one
/// that is not sound is shown as its source instead. A dollar or a comment in a formula
/// would end it early in the source, so they make it unsound too.
/// So does nesting without end, which would fill the stack of whoever reads it.
///
/// *Written for Typst 0.14 (`typst::syntax::parse_math`).*
pub(crate) fn is_sound(source: &str) -> bool {
    if source.trim().is_empty() || formula_is_too_deep(source) {
        return false;
    }
    let root = parse_math(source);
    !root.erroneous() && !has_kind(&root, &[SyntaxKind::Dollar, SyntaxKind::LineComment, SyntaxKind::BlockComment])
}

/// Whether a node of the syntax tree, or one inside it, is of one of the kinds.
fn has_kind(node: &SyntaxNode, kinds: &[SyntaxKind]) -> bool {
    kinds.contains(&node.kind()) || node.children().any(|child| has_kind(child, kinds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_typst_can_read_are_sound() {
        assert!(is_sound("x^2 + y^2 = z^2"));
        assert!(is_sound("sum_(i=0)^n i = (n(n+1))/2"));
        assert!(is_sound("\"speed\" = d/t"));
    }

    #[test]
    fn what_would_break_the_source_is_not() {
        assert!(!is_sound(""));
        assert!(is_sound("(a + b"), "an open bracket alone is drawn as it is");
        assert!(!is_sound("sqrt(a + b"), "a call that is not closed");
        assert!(!is_sound("a $ b"), "a dollar");
        assert!(!is_sound("a // b"), "a comment");
        assert!(!is_sound("\"open"), "an open string");
    }
}
