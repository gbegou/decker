//! What a formula says of its look: its color, and whether it is set as a displayed formula.
//!
//! Both are Typst functions around it: `text(fill: #rgb("C00000"), x)` and `display(sum_i x_i)`.

use decker_text::Color;
use typst_syntax::{ast, SyntaxKind, SyntaxNode};

use super::from_omml::{as_argument, in_each_cell};

/// The colors that have a name in Typst.
const NAMED: [(&str, &str); 18] = [
    ("aqua", "#7fdbff"),
    ("black", "#000000"),
    ("blue", "#0074d9"),
    ("eastern", "#239dad"),
    ("fuchsia", "#f012be"),
    ("gray", "#aaaaaa"),
    ("green", "#2ecc40"),
    ("lime", "#01ff70"),
    ("maroon", "#85144b"),
    ("navy", "#001f3f"),
    ("olive", "#3d9970"),
    ("orange", "#ff851b"),
    ("purple", "#b10dc9"),
    ("red", "#ff4136"),
    ("silver", "#dddddd"),
    ("teal", "#39cccc"),
    ("white", "#ffffff"),
    ("yellow", "#ffdc00"),
];

/// A formula in a color.
pub(crate) fn painted(source: &str, color: Color) -> String {
    let color = color.to_hex();
    in_each_cell(source, |cell| format!("text(fill: #rgb(\"{color}\"), {})", as_argument(cell)))
}

/// A formula set as one of its own is, wherever it stands: large, with its limits over and under.
pub(crate) fn displayed(source: &str) -> String {
    in_each_cell(source, |cell| format!("display({})", as_argument(cell)))
}

/// Whether all of a formula is set as [`displayed`] does.
pub(crate) fn is_displayed(source: &str) -> bool {
    let root = typst_syntax::parse_math(source);
    let mut calls = 0;
    let layout = |kind| matches!(kind, SyntaxKind::Space | SyntaxKind::Linebreak | SyntaxKind::MathAlignPoint);
    let all = root.children().filter(|node| !layout(node.kind())).all(|node| {
        calls += 1;
        is_display(node)
    });
    all && calls > 0
}

/// Whether a node is a call of `display`, in a color or not.
fn is_display(node: &SyntaxNode) -> bool {
    let (SyntaxKind::FuncCall, Some(name)) = (node.kind(), node.children().next()) else { return false };
    let last = || node.children().last().and_then(|arguments| arguments.children().rev().nth(1));
    match name.text().as_str() {
        "display" => true,
        "text" => last().is_some_and(is_display),
        _ => false,
    }
}

/// The color that the value of an argument says: `#rgb("c00000")` or `#red`.
pub(crate) fn color(value: &SyntaxNode) -> Option<Color> {
    if let Some(call) = value.cast::<ast::FuncCall>() {
        let mut values = call.args().items();
        let (Some(ast::Arg::Pos(ast::Expr::Str(digits))), None) = (values.next(), values.next()) else { return None };
        let ast::Expr::Ident(name) = call.callee() else { return None };
        return Color::from_hex(&format!("#{}", digits.get().trim_start_matches('#')))
            .filter(|_| name.as_str() == "rgb");
    }
    let name = value.cast::<ast::Ident>()?;
    let (_, hex) = NAMED.iter().find(|(known, _)| *known == name.as_str())?;
    Color::from_hex(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_is_displayed_when_all_of_it_is() {
        assert_eq!(displayed("f(x), g: a &= b \\ &= c"), "display(f(x)\\, g: a) & display(= b) \\\n & display(= c)");
        assert!(is_displayed("display(a) & display(= b) \\\n & display(= c)"));
        assert!(is_displayed("text(fill: #red, display(a))") && !is_displayed("text(fill: #red, a)"));
        assert!(!is_displayed("display(a) + b") && !is_displayed("") && !is_displayed("a"));
    }

    #[test]
    fn what_would_end_an_argument_is_escaped() {
        assert_eq!(as_argument("a, b; (c, d) \",\" e"), "a\\, b\\; (c, d) \",\" e");
        assert_eq!(as_argument("t : x"), "t \\: x");
        assert_eq!(as_argument("a) + (b"), "a\\) + \\(b");
    }
}
