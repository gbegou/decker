//! Formulas: whether Typst can read one before it is put in the source.
//!
//! It promises that a formula with a mistake costs only itself: put in as it is, it could stop the
//! whole document from being typeset. What reads well and still means nothing is found later, by
//! compiling (see [`super::Options::refused`]).

use std::borrow::Cow;
use std::ops::Range;

use decker_science::values::{For, Values};
use decker_text::nesting::formula_is_too_deep;
use typst::syntax::{parse_math, LinkedNode, SyntaxKind, SyntaxNode};

use crate::said::said_at;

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
    !root.erroneous() && !has_kind(&root, &ENDS)
}

/// What ends a formula early in the source: a dollar, a comment.
const ENDS: [SyntaxKind; 3] = [SyntaxKind::Dollar, SyntaxKind::LineComment, SyntaxKind::BlockComment];

/// Why a formula cannot be put between dollars as it is, in words that follow a colon; `None` when it can.
///
/// ```
/// assert_eq!(decker_typeset::formula_problem("x^2"), None);
/// assert_eq!(decker_typeset::formula_problem("a = #f(1 2)").as_deref(), Some("expected comma after “#f(1”"));
/// ```
pub fn formula_problem(source: &str) -> Option<String> {
    if is_sound(source) {
        return None;
    }
    if source.trim().is_empty() {
        return Some(String::from("it is empty"));
    }
    if formula_is_too_deep(source) {
        return Some(String::from("its brackets are nested too deeply"));
    }
    let root = parse_math(source);
    let Some((message, at)) = first_error(&LinkedNode::new(&root)) else {
        return Some(String::from("it has a comment, which would hide what follows"));
    };
    Some(said_at(&message, source, at))
}

/// The first mistake of a formula, and where it is.
fn first_error(node: &LinkedNode) -> Option<(String, Range<usize>)> {
    if node.kind() == SyntaxKind::Error {
        let error = node.errors().into_iter().next()?;
        return Some((error.message.to_string(), node.range()));
    }
    node.children().filter(|child| child.erroneous()).find_map(|child| first_error(&child))
}

/// The functions of one argument in which a comma can only be the mark of a decimal: `sqrt(0,2)`.
const OF_ONE_NUMBER: [&str; 7] = ["sqrt", "abs", "norm", "floor", "ceil", "round", "exp"];

/// A formula as it is given to Typst. With `comma`, in a language that writes one half as `0,5`,
/// each such number is handed to the template (`decker.decimal("0,5")`): Typst takes the comma for
/// the one of a list, and puts a space after it.
///
/// See [`decimal_commas`] for what counts as such a number. The names of the values have their numbers in their
/// place.
pub(crate) fn printed<'a>(source: &'a str, comma: bool, values: &Values) -> Cow<'a, str> {
    let valued = values.in_formula(source, For::Pages { comma });
    if !comma {
        return valued;
    }
    let write = |number: &str| format!("{CALL}{number}\")");
    match valued {
        Cow::Borrowed(source) => decimal_commas(source, write),
        Cow::Owned(source) => Cow::Owned(decimal_commas(&source, write).into_owned()),
    }
}

/// A formula written for Typst, as it was typed: `decker.decimal("0,5")` is `0,5` again.
///
/// ```
/// assert_eq!(decker_typeset::formula_as_typed("x < decker.decimal(\"0,5\") y"), "x < 0,5 y");
/// ```
pub fn formula_as_typed(printed: &str) -> String {
    let mut parts = printed.split(CALL);
    let mut typed = parts.next().unwrap_or_default().to_string();
    for part in parts {
        typed.push_str(&part.replacen("\")", "", 1));
    }
    typed
}

/// The start of what [`printed`] writes for a number.
const CALL: &str = "decker.decimal(\"";

/// A formula with each number written with a decimal comma replaced by what `write` makes of it.
///
/// Digits, one comma and digits are such a number, with no space between them. A list is written
/// with spaces (`1, 2`), and so read when it has more than one comma (`i = 0,1,2`). A comma that
/// separates the arguments of a function (`vec(1,2)`) or follows an index (`u_1,2`) stays one.
///
/// ```
/// use decker_typeset::decimal_commas;
///
/// let shown = |source| decimal_commas(source, |number| format!("<{number}>")).into_owned();
/// assert_eq!(shown("x < 0,25"), "x < <0,25>");
/// assert_eq!(shown("sqrt(0,2) / 3,5"), "sqrt(<0,2>) / <3,5>");
/// assert_eq!(shown("vec(1,2) + (1, 2) + u_1,2"), "vec(1,2) + (1, 2) + u_1,2");
/// ```
///
/// *Written for Typst 0.14 (`typst::syntax::parse_math`).*
pub fn decimal_commas(source: &str, write: impl Fn(&str) -> String) -> Cow<'_, str> {
    // Most formulas have none: they are not read at all.
    let digit = |at: Option<usize>| at.and_then(|at| source.as_bytes().get(at)).is_some_and(u8::is_ascii_digit);
    let between_digits = |(at, _): (usize, &str)| digit(at.checked_sub(1)) && digit(Some(at + 1));
    if !source.match_indices(',').any(between_digits) || formula_is_too_deep(source) {
        return Cow::Borrowed(source);
    }
    let (mut leaves, mut at) = (Vec::new(), 0);
    let root = parse_math(source);
    leaves_of(&root, true, false, &mut at, &mut leaves);
    // The numbers, from the last to the first, so that what is replaced moves none of the others.
    let mut out = source.to_string();
    for rank in (1..leaves.len().saturating_sub(1)).rev() {
        let (whole, comma, decimals) = (&leaves[rank - 1], &leaves[rank], &leaves[rank + 1]);
        let is_number = |leaf: &Leaf| leaf.free && leaf.text.bytes().all(|byte| byte.is_ascii_digit());
        if !comma.free || comma.text != "," || !is_number(whole) || !is_number(decimals) {
            continue;
        }
        // `0,1,2`: another comma on either side.
        let is_comma =
            |rank: Option<usize>| rank.and_then(|rank| leaves.get(rank)).is_some_and(|leaf| leaf.text == ",");
        if is_comma(rank.checked_sub(2)) || is_comma(Some(rank + 2)) {
            continue;
        }
        let range = whole.start..decimals.start + decimals.text.len();
        let number = write(&source[range.clone()]);
        out.replace_range(range, &number);
    }
    Cow::Owned(out)
}

/// A piece of a formula that has no pieces: a number, a sign, a name, a space.
struct Leaf<'a> {
    /// Its first byte.
    start: usize,
    /// Its characters.
    text: &'a str,
    /// Whether it can be a part of a number: not when it separates arguments or is in an index.
    free: bool,
}

/// Adds the leaves of a node to `leaves`, in order. `free` is for them, and `one` says that the node
/// holds the only argument of its function. `at` is where the node starts, and is moved to its end.
fn leaves_of<'a>(node: &'a SyntaxNode, free: bool, one: bool, at: &mut usize, leaves: &mut Vec<Leaf<'a>>) {
    if node.children().len() == 0 {
        leaves.push(Leaf { start: *at, text: node.text(), free });
        *at += node.len();
        return;
    }
    let callee = node.children().next().map(|callee| callee.text().as_str());
    let mut raised = false;
    for (rank, child) in node.children().enumerate() {
        let after_hat = raised;
        // What an index or a power is attached to comes first: the rest is the index.
        let in_index = node.kind() == SyntaxKind::MathAttach && rank > 0;
        // A comma between arguments is a piece of a kind of its own.
        let separates = child.kind() == SyntaxKind::Comma && !one;
        // Brackets after `^` hold a power, `x^(0,5)`; those after `_` are more often two indices, `a_(1,2)`.
        raised = child.kind() == SyntaxKind::Hat || raised && child.kind() == SyntaxKind::Space;
        let bracketed = in_index && after_hat && matches!(child.kind(), SyntaxKind::Math | SyntaxKind::MathDelimited);
        let one = child.kind() == SyntaxKind::Args && callee.is_some_and(|name| OF_ONE_NUMBER.contains(&name));
        leaves_of(child, (free && !in_index || bracketed) && !separates, one, at, leaves);
    }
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
    fn a_number_with_a_decimal_comma_is_told_from_a_list() {
        let shown = |source: &str| decimal_commas(source, |number| format!("<{number}>")).into_owned();
        assert_eq!(shown("0,2"), "<0,2>");
        assert_eq!(shown("0,2^2 + 1,5/3"), "<0,2>^2 + <1,5>/3");
        assert_eq!(shown("x^(0,5) + f(0,5)"), "x^(<0,5>) + f(<0,5>)");
        assert_eq!(shown("sqrt(12,25)"), "sqrt(<12,25>)");
        for list in ["i = 1,2,3", "x_1,2", "a_(1,2)", "vec(1,2)", "mat(1,2;3,4)", "1, 2", "x,2", "a,b", "\"0,2\""] {
            assert_eq!(shown(list), list);
        }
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

    #[test]
    fn a_formula_that_cannot_be_read_says_why() {
        let why = |source: &str| formula_problem(source).unwrap_or_default();
        assert_eq!(why("sqrt(a + b"), "unclosed delimiter “(”");
        assert_eq!(why("a\n+ #f(1 2)"), "expected comma after “#f(1”, line 2");
        assert_eq!(why("a $ b"), "unexpected dollar sign “$”");
        assert_eq!(why("a // b"), "it has a comment, which would hide what follows");
        assert_eq!((why(" "), why("a^2")), (String::from("it is empty"), String::new()));
    }
}
