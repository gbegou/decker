//! The OMML elements that hold others: fractions, scripts, roots, delimiters, big
//! operators, accents, limits and matrices.
//!
//! One function for each element of the table in `mod.rs`, which calls them. Each takes the XML
//! element, reads its parts as Typst (`m:num`, `m:den`, `m:e`…) and gives the Typst text of the
//! whole. The settings of an element are in its properties (`m:fPr`, `m:dPr`…), and one that is
//! missing has the value Word gives it: a big operator without a character is an integral. The first
//! functions are tables from Word's characters to Typst's names.

use roxmltree::Node;

use super::text::{as_argument, attach, or_empty, script};
use super::{child, is, switched, value, Reader};

/// The operators Typst writes upright by their name.
pub(super) const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "csch", "ctg", "deg", "det", "dim",
    "exp", "gcd", "lcm", "hom", "id", "im", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "mod", "Pr", "sec", "sech", "sin", "sinc", "sinh", "sup", "tan", "tanh", "tg", "tr",
];

/// The Typst name of a big operator, from its character.
fn big_operator(character: &str) -> &str {
    match character {
        "∑" => "sum",
        "∏" => "product",
        "∐" => "product.co",
        "∫" => "integral",
        "∬" => "integral.double",
        "∭" => "integral.triple",
        "∮" => "integral.cont",
        "∯" => "integral.surf",
        "∰" => "integral.vol",
        "⋃" => "union.big",
        "⋂" => "inter.big",
        "⋁" => "or.big",
        "⋀" => "and.big",
        "⨁" => "plus.circle.big",
        "⨂" => "times.circle.big",
        "⨀" => "dot.circle.big",
        other => other,
    }
}

/// The Typst accent of a character, combining or not (`\u{302}` is `hat`).
fn accent_name(character: &str) -> &'static str {
    match character {
        "\u{303}" | "~" | "˜" => "tilde",
        "\u{304}" | "¯" | "‾" => "macron",
        // Office draws it as wide as what is under it.
        "\u{305}" => "overline",
        "\u{332}" => "underline",
        "\u{307}" | "˙" => "dot",
        "\u{308}" | "¨" => "dot.double",
        "\u{20db}" => "dot.triple",
        "\u{20dc}" => "dot.quad",
        "\u{20d7}" | "→" => "arrow",
        "\u{20d6}" | "←" => "arrow.l",
        "\u{20e1}" | "↔" => "arrow.l.r",
        "\u{20d1}" => "harpoon",
        "\u{20d0}" => "harpoon.lt",
        "\u{301}" | "´" => "acute",
        "\u{300}" | "`" => "grave",
        "\u{306}" | "˘" => "breve",
        "\u{30c}" | "ˇ" => "caron",
        "\u{30a}" | "˚" => "circle",
        _ => "hat",
    }
}

/// The Typst function of a brace, bracket, parenthesis or shell over or under a base.
fn group_name(character: &str, top: bool) -> &'static str {
    match character {
        "⏞" => "overbrace",
        "⏟" | "" => "underbrace",
        "⎴" => "overbracket",
        "⎵" => "underbracket",
        "⏜" => "overparen",
        "⏝" => "underparen",
        "⏠" => "overshell",
        "⏡" => "undershell",
        _ if top => "overbrace",
        _ => "underbrace",
    }
}

/// A delimiter character as Typst writes it: braces are escaped.
fn delimiter(character: &str) -> String {
    match character {
        "{" => String::from("\\{"),
        "}" => String::from("\\}"),
        "∥" => String::from("‖"),
        "〈" => String::from("⟨"),
        "〉" => String::from("⟩"),
        other => other.to_string(),
    }
}

impl Reader<'_> {
    /// A fraction (`m:f`): with a bar, without (a binomial coefficient), or written on
    /// the line (`a \/ b`).
    pub(super) fn fraction(&mut self, node: Node<'_, '_>) -> String {
        let numerator = self.argument(child(node, "num"));
        let denominator = self.argument(child(node, "den"));
        match value(child(node, "fPr"), "type") {
            Some("noBar") => format!("binom({}, {})", or_empty(&numerator), or_empty(&denominator)),
            Some("lin") => format!("{} \\/ {}", grouped(&numerator), grouped(&denominator)),
            _ => format!("frac({}, {})", or_empty(&numerator), or_empty(&denominator)),
        }
    }

    /// A base with a subscript, a superscript or both.
    pub(super) fn scripts(&mut self, node: Node<'_, '_>) -> String {
        let base = self.argument(child(node, "e"));
        let bottom = self.argument(child(node, "sub"));
        let top = self.argument(child(node, "sup"));
        attach(&base, &bottom, &top)
    }

    /// A base with scripts before it (`m:sPre`).
    pub(super) fn prescripts(&mut self, node: Node<'_, '_>) -> String {
        let base = self.argument(child(node, "e"));
        let bottom = self.argument(child(node, "sub"));
        let top = self.argument(child(node, "sup"));
        format!("attach({}, tl: {}, bl: {})", or_empty(&base), or_empty(&top), or_empty(&bottom))
    }

    /// A root: square when its degree is hidden or empty.
    pub(super) fn radical(&mut self, node: Node<'_, '_>) -> String {
        let radicand = or_empty(&self.argument(child(node, "e")));
        let degree = self.argument(child(node, "deg"));
        if switched(child(node, "radPr"), "degHide") || degree.is_empty() {
            format!("sqrt({radicand})")
        } else {
            format!("root({}, {radicand})", as_argument(&degree))
        }
    }

    /// A big operator with its limits and its operand. Word's default character is the
    /// integral.
    pub(super) fn nary(&mut self, node: Node<'_, '_>) -> String {
        let properties = child(node, "naryPr");
        let character = value(properties, "chr").filter(|character| !character.is_empty()).unwrap_or("∫");
        let mut out = big_operator(character).to_string();
        let bottom = self.argument(child(node, "sub"));
        let top = self.argument(child(node, "sup"));
        if !bottom.is_empty() && !switched(properties, "subHide") {
            out.push_str(&format!("_{}", script(&bottom)));
        }
        if !top.is_empty() && !switched(properties, "supHide") {
            out.push_str(&format!("^{}", script(&top)));
        }
        let operand = self.argument(child(node, "e"));
        if operand.is_empty() {
            out
        } else {
            format!("{out} {operand}")
        }
    }

    /// An accent over a base.
    pub(super) fn accent(&mut self, node: Node<'_, '_>) -> String {
        let character = value(child(node, "accPr"), "chr").unwrap_or("\u{302}");
        format!("{}({})", accent_name(character), or_empty(&self.argument(child(node, "e"))))
    }

    /// A brace (or bracket, parenthesis, shell) over or under a base, with the note
    /// beyond it when there is one.
    pub(super) fn group_character(&mut self, node: Node<'_, '_>, note: Option<String>) -> String {
        let properties = child(node, "groupChrPr");
        let body = or_empty(&self.argument(child(node, "e")));
        let top = value(properties, "pos") == Some("top");
        let name = group_name(value(properties, "chr").unwrap_or(""), top);
        match note {
            Some(note) => format!("{name}({body}, {})", or_empty(&note)),
            None => format!("{name}({body})"),
        }
    }

    /// What goes under (`m:limLow`) or over (`m:limUpp`) a base: the limit of `lim`, the
    /// note of a brace, or limits put on anything.
    pub(super) fn limits(&mut self, node: Node<'_, '_>) -> String {
        let base = child(node, "e");
        let limit = self.argument(child(node, "lim"));
        // A brace with its note: `underbrace(a + b, "sum")`.
        let inner: Vec<Node> = base.map(|base| base.children().filter(Node::is_element).collect()).unwrap_or_default();
        if let [group] = inner.as_slice() {
            if is(*group, "groupChr") {
                return self.group_character(*group, Some(limit));
            }
        }
        let body = self.argument(base);
        let mark = if node.tag_name().name() == "limLow" { "_" } else { "^" };
        // `lim`, `max`… take their limits below by themselves.
        let base = if OPERATORS.contains(&body.as_str()) { body } else { format!("limits({})", or_empty(&body)) };
        format!("{base}{mark}{}", script(&limit))
    }

    /// Delimiters (`m:d`) around their parts, separated by `m:sepChr`. A matrix inside is
    /// a matrix with these delimiters; lines or a matrix after a lone left brace are cases.
    pub(super) fn delimited(&mut self, node: Node<'_, '_>) -> String {
        let properties = child(node, "dPr");
        let open = value(properties, "begChr").unwrap_or("(");
        let close = value(properties, "endChr").unwrap_or(")");
        let separator = value(properties, "sepChr").unwrap_or("|");
        let parts: Vec<Node> = node.children().filter(|part| is(*part, "e")).collect();
        if let [only] = parts.as_slice() {
            let inner: Vec<Node> = only.children().filter(Node::is_element).collect();
            if let [single] = inner.as_slice() {
                if let Some(written) = self.fenced_table(*single, open, close) {
                    return written;
                }
            }
        }
        let inside: Vec<String> = parts.iter().map(|part| self.row(*part).trim().to_string()).collect();
        let inside = inside.join(&format!(" {} ", delimiter(separator)));
        match (open, close) {
            ("|", "|") => format!("abs({})", or_empty(&inside)),
            ("‖", "‖") => format!("norm({})", or_empty(&inside)),
            ("⌊", "⌋") => format!("floor({})", or_empty(&inside)),
            ("⌈", "⌉") => format!("ceil({})", or_empty(&inside)),
            // Typst sizes matched parentheses and brackets by itself.
            ("(", ")") | ("[", "]") => format!("{open}{inside}{close}"),
            _ => {
                let (open, close) = (delimiter(open), delimiter(close));
                if open.is_empty() || close.is_empty() {
                    format!("{open}{inside}{close}")
                } else {
                    format!("lr({open}{inside}{close})")
                }
            }
        }
    }

    /// A matrix or lines between delimiters: `mat(delim: "[", …)` or `cases(…)`; `None`
    /// for anything else.
    fn fenced_table(&mut self, node: Node<'_, '_>, open: &str, close: &str) -> Option<String> {
        if open == "{" && close.is_empty() && (is(node, "eqArr") || is(node, "m")) {
            let rows = self.cells(node, true);
            let rows: Vec<String> = rows.iter().map(|row| as_argument(&row.join(" & "))).collect();
            return Some(format!("cases({})", rows.join(", ")));
        }
        if !is(node, "m") {
            return None;
        }
        let delim = match (open, close) {
            ("(", ")") => "",
            ("[", "]") => "delim: \"[\", ",
            ("{", "}") => "delim: \"{\", ",
            ("|", "|") => "delim: \"|\", ",
            ("‖", "‖") => "delim: \"||\", ",
            _ => "delim: #none, ",
        };
        Some(format!("mat({delim}{})", self.matrix(node)))
    }

    /// The cells of a matrix (`m:mr` rows of `m:e`) or the lines of an `m:eqArr` (one
    /// cell each, which may hold `&`), row by row.
    fn cells(&mut self, node: Node<'_, '_>, aligning: bool) -> Vec<Vec<String>> {
        let before = std::mem::replace(&mut self.aligning, aligning);
        let rows = if is(node, "eqArr") {
            node.children().filter(|line| is(*line, "e")).map(|line| vec![self.row(line).trim().to_string()]).collect()
        } else {
            let rows: Vec<Node> = node.children().filter(|row| is(*row, "mr")).collect();
            rows.into_iter()
                .map(|row| {
                    let cells: Vec<Node> = row.children().filter(|cell| is(*cell, "e")).collect();
                    cells.into_iter().map(|cell| self.row(cell).trim().to_string()).collect()
                })
                .collect()
        };
        self.aligning = before;
        rows
    }

    /// The cells of a matrix as Typst writes them: `a, b; c, d`.
    pub(super) fn matrix(&mut self, node: Node<'_, '_>) -> String {
        let rows = self.cells(node, false);
        let rows: Vec<String> = rows
            .iter()
            .map(|row| {
                let cells: Vec<String> = row
                    .iter()
                    .map(|cell| if cell.is_empty() { String::from("\"\"") } else { as_argument(cell) })
                    .collect();
                cells.join(", ")
            })
            .collect();
        rows.join("; ")
    }

    /// A matrix alone in its formula whose every other column starts with a relation
    /// (`= b`), as pandoc writes LaTeX's `align`: lines aligned at `&`. `None` for a
    /// real matrix.
    pub(super) fn aligned(&mut self, node: Node<'_, '_>) -> Option<String> {
        let parent = node.parent()?;
        let content = parent.children().filter(|other| other.is_element() && !other.tag_name().name().ends_with("Pr"));
        if !is(parent, "oMath") || content.count() != 1 {
            return None;
        }
        let rows = self.cells(node, false);
        let relation = |cell: &String| {
            cell.is_empty() || cell.starts_with(['=', '<', '>', '≤', '≥', '≈', '≡', '∼', '→', '≠', '∝'])
        };
        let columns = rows.first()?.len();
        let relations = rows.iter().all(|row| row.iter().skip(1).step_by(2).all(relation));
        if columns < 2 || columns % 2 != 0 || !relations {
            return None;
        }
        let lines: Vec<String> = rows.iter().map(|row| row.join(" & ")).collect();
        Some(lines.join(" \\\n"))
    }
}

/// A side of a fraction written on the line, in parentheses when it is more than one
/// character.
fn grouped(text: &str) -> String {
    if text.chars().count() <= 1 {
        text.to_string()
    } else {
        format!("({text})")
    }
}
