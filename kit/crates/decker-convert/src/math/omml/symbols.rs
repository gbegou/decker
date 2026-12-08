//! The names a formula may use besides Typst's symbols (which are in `math/symbols.rs`):
//! its named operators, its spaces and accents, and the characters that change how a
//! formula is read.

/// The big operators: they take what follows them as their operand (`m:nary`).
pub(super) const NARY: &str = "∑∏∐∫∬∭∮∯∰⋃⋂⋁⋀⨁⨂⨀⨄⨆";

/// The integrals, whose limits stand at their side rather than above and below.
pub(super) const INTEGRALS: &str = "∫∬∭∮∯∰";

/// What ends the operand of a big operator: a relation, a sum, a separator.
pub(super) const STOPS: &str = "=<>≤≥≠≈≡∼≃≅≪≫→←↔⇒⇐⇔↦∈∉⊂⊃⊆⊇+−-±∓,;";

/// The named operators of Typst's `math` module, set upright (`m:func`).
pub(super) const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "csch", "ctg", "deg", "det", "dim",
    "exp", "gcd", "lcm", "hom", "id", "im", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "mod", "Pr", "sec", "sech", "sin", "sinc", "sinh", "sup", "tan", "tanh", "tg", "tr",
];

/// The operators whose subscript goes under them, as in `lim_(x -> 0)`.
pub(super) const LIMITS: &[&str] = &["lim", "liminf", "limsup", "max", "min", "sup", "inf", "det", "gcd", "lcm", "Pr"];

/// The first character of Unicode's private area, which stands for the first argument
/// of a notation (`#1`) while its definition is parsed; the next ones for `#2`, `#3`…
pub(super) const PLACEHOLDER: u32 = 0xE000;

/// How many arguments a notation may have: the placeholders `#1` to `#16`.
pub(super) const MOST_ARGUMENTS: u32 = 16;

/// The character of one of Typst's named spaces.
pub(super) fn space(name: &str) -> Option<&'static str> {
    Some(match name {
        "thin" => "\u{2009}",
        "med" => "\u{205f}",
        "thick" => "\u{2004}",
        "quad" => "\u{2003}",
        "wide" => "\u{2003}\u{2003}",
        _ => return None,
    })
}

/// The combining character of an accent, from the symbol called (`hat` is `^`).
///
/// Word draws an accent from a combining character only, so the several symbols Typst
/// accepts for the same accent all lead to one.
pub(super) fn accent(value: &str) -> Option<&'static str> {
    Some(match value.trim_end_matches(['\u{fe0e}', '\u{fe0f}']) {
        "^" | "\u{0302}" | "ˆ" => "\u{0302}",
        "~" | "∼" | "\u{0303}" | "˜" => "\u{0303}",
        "¯" | "\u{0304}" => "\u{0304}",
        "–" | "-" | "−" | "‾" | "\u{0305}" => "\u{0305}",
        "⋅" | "." | "˙" | "\u{0307}" => "\u{0307}",
        "¨" | "\u{0308}" => "\u{0308}",
        "\u{20db}" => "\u{20db}",
        "\u{20dc}" => "\u{20dc}",
        "´" | "\u{0301}" => "\u{0301}",
        "`" | "\u{0300}" => "\u{0300}",
        "˘" | "\u{0306}" => "\u{0306}",
        "ˇ" | "\u{030c}" => "\u{030c}",
        "○" | "∘" | "\u{030a}" => "\u{030a}",
        "→" | "⟶" | "\u{20d7}" => "\u{20d7}",
        "←" | "\u{20d6}" => "\u{20d6}",
        "↔" | "⟷" | "\u{20e1}" => "\u{20e1}",
        "⇀" | "\u{20d1}" => "\u{20d1}",
        "↼" | "\u{20d0}" => "\u{20d0}",
        _ => return None,
    })
}
