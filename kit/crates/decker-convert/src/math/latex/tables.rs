//! The names of Typst's `math` module that are not symbols (operators, spaces,
//! functions), the accents, and the delimiters LaTeX can scale.

use super::symbols::plain;

/// What LaTeX scales with `\left` and `\right`.
pub(super) const DELIMITERS: &[&str] = &[
    "(",
    ")",
    "[",
    "]",
    "\\{",
    "\\}",
    "|",
    "\\|",
    "/",
    ".",
    "\\backslash",
    "\\langle",
    "\\rangle",
    "\\lfloor",
    "\\rfloor",
    "\\lceil",
    "\\rceil",
    "\\ulcorner",
    "\\urcorner",
    "\\llcorner",
    "\\lrcorner",
    "\\uparrow",
    "\\downarrow",
    "\\updownarrow",
    "\\Uparrow",
    "\\Downarrow",
    "\\Updownarrow",
];

/// The names of Typst's `math` module that are not symbols: operators, spaces and
/// differentials, with their LaTeX.
pub(super) fn builtin(name: &str) -> Option<&'static str> {
    spacing(name).or_else(|| operator(name))
}

/// The spaces and the differentials.
fn spacing(name: &str) -> Option<&'static str> {
    Some(match name {
        "thin" => "\\,",
        "med" => "\\:",
        "thick" => "\\;",
        "quad" => "\\quad",
        "wide" => "\\qquad",
        "dif" => "\\mathrm{d}",
        "Dif" => "\\mathrm{D}",
        _ => return None,
    })
}

/// The operators written in upright letters. Those amsmath lacks are made with
/// `\operatorname`; the starred form takes limits, as Typst's `lcm` does.
fn operator(name: &str) -> Option<&'static str> {
    Some(match name {
        "arccos" => "\\arccos",
        "arcsin" => "\\arcsin",
        "arctan" => "\\arctan",
        "arg" => "\\arg",
        "cos" => "\\cos",
        "cosh" => "\\cosh",
        "cot" => "\\cot",
        "coth" => "\\coth",
        "csc" => "\\csc",
        "csch" => "\\operatorname{csch}",
        "ctg" => "\\operatorname{ctg}",
        "deg" => "\\deg",
        "det" => "\\det",
        "dim" => "\\dim",
        "exp" => "\\exp",
        "gcd" => "\\gcd",
        "lcm" => "\\operatorname*{lcm}",
        "hom" => "\\hom",
        "id" => "\\operatorname{id}",
        "im" => "\\operatorname{im}",
        "inf" => "\\inf",
        "ker" => "\\ker",
        "lg" => "\\lg",
        "lim" => "\\lim",
        "liminf" => "\\liminf",
        "limsup" => "\\limsup",
        "ln" => "\\ln",
        "log" => "\\log",
        "max" => "\\max",
        "min" => "\\min",
        "mod" => "\\bmod",
        "Pr" => "\\Pr",
        "sec" => "\\sec",
        "sech" => "\\operatorname{sech}",
        "sin" => "\\sin",
        "sinc" => "\\operatorname{sinc}",
        "sinh" => "\\sinh",
        "sup" => "\\sup",
        "tan" => "\\tan",
        "tanh" => "\\tanh",
        "tg" => "\\operatorname{tg}",
        "tr" => "\\operatorname{tr}",
        _ => return None,
    })
}

/// The functions of Typst's `math` module, which mean nothing without their arguments.
pub(super) const FUNCTIONS: &[&str] = &[
    "frac",
    "binom",
    "sqrt",
    "root",
    "abs",
    "norm",
    "round",
    "lr",
    "mid",
    "mat",
    "vec",
    "cases",
    "op",
    "limits",
    "scripts",
    "stretch",
    "bold",
    "upright",
    "italic",
    "sans",
    "mono",
    "cal",
    "bb",
    "frak",
    "scr",
    "serif",
    "display",
    "text",
    "inline",
    "script",
    "sscript",
    "underline",
    "overline",
    "underbrace",
    "overbrace",
    "underbracket",
    "overbracket",
    "underparen",
    "overparen",
    "undershell",
    "overshell",
    "cancel",
    "accent",
    "class",
    "attach",
];

/// The LaTeX accents of a symbol called as a function (`hat(x)`, `arrow(x)`): the one
/// for a single symbol, and the one for more.
pub(super) fn accent_commands(value: &str) -> Option<(&'static str, &'static str)> {
    Some(match plain(value) {
        "^" | "\u{0302}" | "ˆ" => ("\\hat", "\\widehat"),
        "~" | "∼" | "\u{0303}" | "˜" => ("\\tilde", "\\widetilde"),
        "¯" | "\u{0304}" => ("\\bar", "\\overline"),
        "–" | "-" | "−" | "‾" | "\u{0305}" => ("\\overline", "\\overline"),
        "⋅" | "." | "˙" | "\u{0307}" => ("\\dot", "\\dot"),
        "¨" | "\u{0308}" => ("\\ddot", "\\ddot"),
        "\u{20db}" => ("\\dddot", "\\dddot"),
        "\u{20dc}" => ("\\ddddot", "\\ddddot"),
        "´" | "\u{0301}" => ("\\acute", "\\acute"),
        "`" | "\u{0300}" => ("\\grave", "\\grave"),
        "˘" | "\u{0306}" => ("\\breve", "\\breve"),
        "ˇ" | "\u{030c}" => ("\\check", "\\check"),
        "○" | "∘" | "\u{030a}" => ("\\mathring", "\\mathring"),
        "→" | "⟶" | "\u{20d7}" => ("\\vec", "\\overrightarrow"),
        "←" | "\u{20d6}" => ("\\overleftarrow", "\\overleftarrow"),
        "↔" | "⟷" | "\u{20e1}" => ("\\overleftrightarrow", "\\overleftrightarrow"),
        _ => return None,
    })
}
