//! The names a formula may use: Typst's symbols, its named operators, its spaces and
//! accents, and the characters that change how a formula is read.
//!
//! Typst's symbols (`alpha`, `arrow.r.long`) live in the crate `codex`, which this crate
//! does not depend on. Their table is copied in `symbols.txt` (one line per variant) and
//! read once, the first time a name is looked up. Should `codex` become a dependency,
//! [`resolve`] is the one function to change.

use std::collections::HashMap;
use std::sync::OnceLock;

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

/// The table of `symbols.txt`, compiled into the program as text.
const TABLE: &str = include_str!("symbols.txt");

/// One variant of a symbol: its modifiers (`r.long` of `arrow.r.long`) and its character.
type Variant = (Vec<&'static str>, String);

/// The character of a symbol of Typst (`alpha.alt`, `arrow.r.long`), its modifiers in
/// any order.
///
/// As in Typst, the variant chosen is the one with all the modifiers asked and the
/// fewest others: `arrow` alone is `→`, the variant of `arrow` without a modifier.
/// (`&'static str` is text that lives as long as the program, here in the table, so the
/// result does not borrow `name`.)
pub(super) fn resolve(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("sym.").unwrap_or(name);
    let (base, modifiers) = name.split_once('.').unwrap_or((name, ""));
    let asked: Vec<&str> =
        if modifiers.split('.').any(str::is_empty) { vec![] } else { modifiers.split('.').collect() };
    let variants = symbols().get(base)?;
    // `min_by_key` keeps the first of equals, which is the order of `codex`.
    variants
        .iter()
        .filter(|(has, _)| asked.iter().all(|modifier| has.contains(modifier)))
        .min_by_key(|(has, _)| has.len())
        .map(|(_, character)| character.as_str())
}

/// The symbols by base name, read from [`TABLE`] the first time they are needed.
///
/// A `static` lives as long as the program; `OnceLock` fills it once, on first use, and
/// gives the same table to every later call (and to every thread).
fn symbols() -> &'static HashMap<&'static str, Vec<Variant>> {
    static SYMBOLS: OnceLock<HashMap<&'static str, Vec<Variant>>> = OnceLock::new();
    SYMBOLS.get_or_init(|| {
        let mut symbols: HashMap<&'static str, Vec<Variant>> = HashMap::new();
        for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
            let Some((name, value)) = line.split_once(' ') else { continue };
            let (base, modifiers) = name.split_once('.').unwrap_or((name, ""));
            let modifiers = modifiers.split('.').filter(|modifier| !modifier.is_empty()).collect();
            symbols.entry(base).or_default().push((modifiers, unescape(value)));
        }
        symbols
    })
}

/// A value of the table, its invisible characters written `\u{XXXX}`.
fn unescape(value: &str) -> String {
    if !value.starts_with("\\u{") {
        return value.to_string();
    }
    value
        .split("\\u{")
        .filter_map(|code| u32::from_str_radix(code.trim_end_matches('}'), 16).ok())
        .filter_map(char::from_u32)
        .collect()
}
