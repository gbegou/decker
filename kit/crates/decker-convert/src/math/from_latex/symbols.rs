//! The commands of LaTeX that stand for one symbol, an operator name or a space, and
//! their Typst.
//!
//! Most of the table is not written here: it is the table of the opposite conversion
//! (`math/latex/symbols.rs`, Typst name → LaTeX command) read backwards. When several
//! Typst names give the same command, the first one listed there wins (`\cdot` is
//! `dot.op`). This file adds only what that table cannot give: the aliases of LaTeX
//! (`\le`, `\to`, `\land`), the shorthands Typst writers prefer (`<=` for `\leq`), the
//! spaces, the operators written in upright letters, and the delimiters.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::math::latex::SYMBOLS;

/// Commands written differently from what the reversed table gives: a shorthand rather
/// than a name, or an alias LaTeX has and the table does not.
pub(super) const PREFERRED: &[(&str, &str)] = &[
    // The arrows and relations a Typst writer types as shorthands.
    ("to", "->"),
    ("AA", "angstrom"),
    ("shortrightarrow", "arrow.r"),
    ("shortleftarrow", "arrow.l"),
    ("rightarrow", "->"),
    ("gets", "<-"),
    ("leftarrow", "<-"),
    ("leftrightarrow", "<->"),
    ("Rightarrow", "=>"),
    ("Leftrightarrow", "<=>"),
    ("longrightarrow", "-->"),
    ("longleftarrow", "<--"),
    ("Longrightarrow", "==>"),
    ("implies", "==>"),
    ("Longleftarrow", "<=="),
    ("impliedby", "<=="),
    ("Longleftrightarrow", "<==>"),
    ("iff", "<==>"),
    ("mapsto", "|->"),
    ("leq", "<="),
    ("le", "<="),
    ("geq", ">="),
    ("ge", ">="),
    ("neq", "!="),
    ("ne", "!="),
    ("ll", "<<"),
    ("gg", ">>"),
    // Aliases of LaTeX and of its packages.
    ("land", "and"),
    ("lor", "or"),
    ("lnot", "not"),
    ("owns", "in.rev"),
    ("colon", "colon"),
    ("ast", "ast.op"),
    ("smallsetminus", "without"),
    ("dag", "dagger"),
    ("ddag", "dagger.double"),
    ("varpropto", "prop"),
    ("varnothing", "nothing"),
    ("blacksquare", "square.filled"),
    ("Box", "square.stroked"),
    ("lhd", "lt.tri"),
    ("rhd", "gt.tri"),
    ("unlhd", "lt.tri.eq"),
    ("unrhd", "gt.tri.eq"),
    ("bigtriangleup", "triangle.stroked.t"),
    ("bigtriangledown", "triangle.stroked.b"),
    ("restriction", "harpoon.tr"),
    ("dots", "dots.h"),
    ("dotsc", "dots.h"),
    ("dotso", "dots.h"),
    ("dotsb", "dots.h.c"),
    ("dotsm", "dots.h.c"),
    ("dotsi", "dots.h.c"),
    ("cdotp", "dot.c"),
    ("hslash", "planck.reduce"),
    // The table names `⊤` and `⊥` as tacks first.
    ("top", "top"),
    ("bot", "bot"),
    ("_", "\\_"),
];

/// The spaces of LaTeX and the Typst ones nearest; an empty text for the negative
/// spaces, which Typst math has no name for and which only tighten the layout.
pub(super) const SPACES: &[(&str, &str)] = &[
    (",", "thin"),
    ("thinspace", "thin"),
    (":", "med"),
    (">", "med"),
    ("medspace", "med"),
    (";", "thick"),
    ("thickspace", "thick"),
    (" ", "space"),
    // Half a quad; Typst's `space.en` would be exact, but has no way back to LaTeX.
    ("enspace", "thick"),
    ("quad", "quad"),
    ("qquad", "wide"),
    ("!", ""),
    ("negthinspace", ""),
    ("negmedspace", ""),
    ("negthickspace", ""),
];

/// The operators of LaTeX written in upright letters that Typst has under the same name
/// (`\sin` is `sin`).
pub(super) const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "deg", "det", "dim", "exp", "gcd", "hom",
    "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min", "Pr", "sec", "sin", "sinh", "sup", "tan",
    "tanh",
];

/// The delimiters a command stands for, as Typst writes them: a bracket as itself, the
/// others by name.
const DELIMITER_COMMANDS: &[(&str, &str)] = &[
    ("{", "{"),
    ("}", "}"),
    ("lbrace", "{"),
    ("rbrace", "}"),
    ("lbrack", "["),
    ("rbrack", "]"),
    ("|", "||"),
    ("Vert", "||"),
    ("lVert", "||"),
    ("rVert", "||"),
    ("vert", "|"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("langle", "chevron.l"),
    ("rangle", "chevron.r"),
    ("lfloor", "floor.l"),
    ("rfloor", "floor.r"),
    ("lceil", "ceil.l"),
    ("rceil", "ceil.r"),
    ("ulcorner", "corner.l.t"),
    ("urcorner", "corner.r.t"),
    ("llcorner", "corner.l.b"),
    ("lrcorner", "corner.r.b"),
    ("backslash", "backslash"),
];

/// The Typst of a command that stands for one symbol (`alpha` for `\alpha`, `->` for
/// `\to`), by its name without the backslash; `None` when it is not one.
pub(super) fn symbol(command: &str) -> Option<&'static str> {
    reversed().get(command).copied()
}

/// The Typst of a delimiter given as a command (`\langle`, `\{`, `\vert`), as
/// [`DELIMITER_COMMANDS`] writes it.
pub(super) fn delimiter_command(command: &str) -> Option<&'static str> {
    DELIMITER_COMMANDS.iter().find(|(name, _)| *name == command).map(|(_, typst)| *typst)
}

/// The Typst of a delimiter given as a character (`(`, `|`, `<`), or `None` when the
/// character is not one. `.` is the empty delimiter of `\left.`.
pub(super) fn delimiter_character(character: char) -> Option<&'static str> {
    Some(match character {
        '(' => "(",
        ')' => ")",
        '[' => "[",
        ']' => "]",
        '|' => "|",
        '/' => "slash",
        '<' => "chevron.l",
        '>' => "chevron.r",
        '.' => "",
        _ => return None,
    })
}

/// The table of [`symbol`]: [`SYMBOLS`] read backwards, then [`PREFERRED`].
///
/// It is built once, the first time it is needed: a `OnceLock` is a box filled at most
/// once and readable from any thread afterwards.
fn reversed() -> &'static HashMap<&'static str, &'static str> {
    /// The table, once built.
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for (typst, tex) in SYMBOLS {
            // Only the entries that are one command (`\alpha`, `\{`) can be read back;
            // `\not\equiv` or `\mathbb{A}` are made of several.
            if let Some(command) = tex.strip_prefix('\\').filter(|command| is_one_command(command)) {
                map.entry(command).or_insert(*typst);
            }
        }
        map.extend(PREFERRED.iter().copied());
        map
    })
}

/// Whether the text after a backslash is the name of one command: letters only, or one
/// character that is not a letter.
fn is_one_command(name: &str) -> bool {
    let mut characters = name.chars();
    match (characters.next(), characters.next()) {
        (Some(first), None) => !first.is_ascii_alphabetic(),
        (Some(_), Some(_)) => name.chars().all(|character| character.is_ascii_alphabetic()),
        _ => false,
    }
}
