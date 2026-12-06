//! Office maths (OMML, Word's equations) to Typst maths: the reverse of
//! [`crate::typst_omml`].
//!
//! Each element of `m:oMath` has its Typst form: `m:f` is `frac(a, b)`,
//! `m:sSup` an attachment, `m:rad` a root, `m:d` delimiters, `m:nary` a
//! big operator with its limits, `m:acc` an accent, `m:m` a matrix,
//! `m:eqArr` lines with their alignment points. The text of `m:r` is its
//! characters: Typst reads most symbols as they are; the letters of a word
//! are spaced (`x y`, not the variable `xy`), unless the word is an
//! operator (`sin`) or upright text (`"max flow"`).

use roxmltree::Node;
use unicode_normalization::UnicodeNormalization;

pub const NS_M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
pub const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// The operators Typst writes upright by name.
const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "csch", "ctg", "deg", "det", "dim",
    "exp", "gcd", "lcm", "hom", "id", "im", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "mod", "Pr", "sec", "sech", "sin", "sinc", "sinh", "sup", "tan", "tanh", "tg", "tr",
];

fn m(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(NS_M) && node.tag_name().name() == name
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| m(*c, name))
}

/// The `m:val` of a property (`m:chr m:val="∑"`); `""` for one given
/// without a value.
fn value<'a>(props: Option<Node<'a, '_>>, name: &str) -> Option<&'a str> {
    let p = child(props?, name)?;
    Some(p.attributes().find(|a| a.name() == "val").map(|a| a.value()).unwrap_or(""))
}

/// A Typst name for a big operator.
fn nary(chr: &str) -> String {
    match chr {
        "∑" => "sum".into(),
        "∏" => "product".into(),
        "∐" => "product.co".into(),
        "∫" => "integral".into(),
        "∬" => "integral.double".into(),
        "∭" => "integral.triple".into(),
        "∮" => "integral.cont".into(),
        "⋃" => "union.big".into(),
        "⋂" => "inter.big".into(),
        "⋁" => "or.big".into(),
        "⋀" => "and.big".into(),
        "⨁" => "plus.circle.big".into(),
        "⨂" => "times.circle.big".into(),
        other => other.to_string(),
    }
}

/// A Typst function for an accent character.
fn accent(chr: &str) -> &'static str {
    match chr {
        "\u{303}" | "~" | "˜" => "tilde",
        "\u{304}" | "\u{305}" | "¯" | "‾" => "macron",
        "\u{307}" | "˙" => "dot",
        "\u{308}" | "¨" => "dot.double",
        "\u{20DB}" => "dot.triple",
        "\u{20D7}" | "→" => "arrow",
        "\u{20D6}" | "←" => "arrow.l",
        "\u{301}" | "´" => "acute",
        "\u{300}" | "`" => "grave",
        "\u{306}" | "˘" => "breve",
        "\u{30C}" | "ˇ" => "caron",
        "\u{30A}" | "˚" => "circle",
        _ => "hat",
    }
}

/// What a delimiter character is in Typst.
fn delimiter(chr: &str) -> String {
    match chr {
        "{" => "\\{".into(),
        "}" => "\\}".into(),
        "[" | "]" | "(" | ")" | "|" => chr.into(),
        "‖" | "∥" => "‖".into(),
        "⟨" | "〈" => "⟨".into(),
        "⟩" | "〉" => "⟩".into(),
        "⌊" | "⌋" | "⌈" | "⌉" => chr.into(),
        other => other.into(),
    }
}

pub struct Converter {
    /// Inside `m:eqArr`: `&` is an alignment point.
    aligning: bool,
}

impl Converter {
    /// The Typst of an `m:oMath`, or of a whole `m:oMathPara` (its
    /// formulas, one per line).
    pub fn formula(node: Node) -> String {
        let mut c = Converter { aligning: false };
        let text = if m(node, "oMathPara") {
            node.children().filter(|n| m(*n, "oMath")).map(|n| c.children(n)).collect::<Vec<_>>().join(" \\\n")
        } else {
            c.children(node)
        };
        tidy(&text)
    }

    /// The elements under `node` in a row.
    fn children(&mut self, node: Node) -> String {
        let mut out = String::new();
        for n in node.children().filter(|n| n.is_element()) {
            let piece = self.element(n);
            join(&mut out, &piece);
        }
        out
    }

    /// An argument (`m:e`, `m:num`…), as one Typst argument.
    fn argument(&mut self, node: Option<Node>) -> String {
        node.map(|n| self.children(n)).unwrap_or_default().trim().to_string()
    }

    fn element(&mut self, n: Node) -> String {
        if n.tag_name().namespace() == Some(NS_W) {
            // Text of the document inside a formula.
            return match n.tag_name().name() {
                "r" => {
                    let text: String =
                        n.descendants().filter(|t| t.has_tag_name((NS_W, "t"))).filter_map(|t| t.text()).collect();
                    if text.trim().is_empty() {
                        String::new()
                    } else {
                        format!("\"{}\"", quote(&text))
                    }
                }
                _ => String::new(),
            };
        }
        if n.tag_name().namespace() != Some(NS_M) {
            return String::new();
        }
        let props = |name: &str| child(n, name);
        match n.tag_name().name() {
            "r" => self.run(n),
            "f" => {
                let (num, den) = (self.argument(child(n, "num")), self.argument(child(n, "den")));
                match value(props("fPr"), "type") {
                    Some("noBar") => format!("binom({num}, {den})"),
                    Some("lin") => format!("{} \\/ {}", group(&num), group(&den)),
                    _ => format!("frac({num}, {den})"),
                }
            }
            "sSup" => {
                let base = self.argument(child(n, "e"));
                attach(&base, "", &self.argument(child(n, "sup")))
            }
            "sSub" => {
                let base = self.argument(child(n, "e"));
                attach(&base, &self.argument(child(n, "sub")), "")
            }
            "sSubSup" => {
                let base = self.argument(child(n, "e"));
                let (sub, sup) = (self.argument(child(n, "sub")), self.argument(child(n, "sup")));
                attach(&base, &sub, &sup)
            }
            "sPre" => {
                let base = self.argument(child(n, "e"));
                let (sub, sup) = (self.argument(child(n, "sub")), self.argument(child(n, "sup")));
                format!("attach({}, tl: {}, bl: {})", or_none(&base), or_none(&sup), or_none(&sub))
            }
            "rad" => {
                let e = self.argument(child(n, "e"));
                let hidden = value(props("radPr"), "degHide").is_some_and(|v| v != "0" && v != "off" && v != "false");
                let degree = self.argument(child(n, "deg"));
                if hidden || degree.is_empty() {
                    format!("sqrt({})", or_none(&e))
                } else {
                    format!("root({degree}, {})", or_none(&e))
                }
            }
            "d" => self.delimited(n),
            "nary" => {
                let pr = props("naryPr");
                let chr = value(pr, "chr").map(|c| if c.is_empty() { "∫" } else { c }).unwrap_or("∫");
                let hidden = |name: &str| value(pr, name).is_some_and(|v| v != "0" && v != "off" && v != "false");
                let mut out = nary(chr);
                let (sub, sup) = (self.argument(child(n, "sub")), self.argument(child(n, "sup")));
                if !sub.is_empty() && !hidden("subHide") {
                    out += &format!("_{}", script(&sub));
                }
                if !sup.is_empty() && !hidden("supHide") {
                    out += &format!("^{}", script(&sup));
                }
                let e = self.argument(child(n, "e"));
                if e.is_empty() {
                    out
                } else {
                    format!("{out} {e}")
                }
            }
            "acc" => {
                let chr = value(props("accPr"), "chr").unwrap_or("\u{302}");
                format!("{}({})", accent(chr), or_none(&self.argument(child(n, "e"))))
            }
            "bar" => {
                let e = or_none(&self.argument(child(n, "e")));
                match value(props("barPr"), "pos") {
                    Some("top") => format!("overline({e})"),
                    _ => format!("underline({e})"),
                }
            }
            "groupChr" => {
                let e = or_none(&self.argument(child(n, "e")));
                let pr = props("groupChrPr");
                match value(pr, "chr").unwrap_or("⏟") {
                    "⏞" => format!("overbrace({e})"),
                    "⏟" | "" => format!("underbrace({e})"),
                    "→" if value(pr, "pos") == Some("top") => format!("arrow({e})"),
                    _ => e,
                }
            }
            "limLow" | "limUpp" => {
                let e = self.argument(child(n, "e"));
                let lim = self.argument(child(n, "lim"));
                let mark = if n.tag_name().name() == "limLow" { "_" } else { "^" };
                // `lim`, `max`…: limits below by themselves.
                let base = if OPERATORS.contains(&e.as_str()) { e } else { format!("limits({})", or_none(&e)) };
                format!("{base}{mark}{}", script(&lim))
            }
            "func" => {
                let name = self.argument(child(n, "fName"));
                let e = self.argument(child(n, "e"));
                if e.is_empty() {
                    name
                } else {
                    format!("{name} {e}")
                }
            }
            "m" => self.aligned(n).unwrap_or_else(|| format!("mat(delim: #none, {})", self.matrix(n))),
            "eqArr" => {
                let was = std::mem::replace(&mut self.aligning, true);
                let rows: Vec<String> =
                    n.children().filter(|c| m(*c, "e")).map(|c| self.children(c).trim().to_string()).collect();
                self.aligning = was;
                rows.join(" \\\n")
            }
            "box" | "borderBox" | "phant" | "e" | "oMath" => self.children(child(n, "e").unwrap_or(n)),
            // Properties of the enclosing element, read where it is.
            name if name.ends_with("Pr") => String::new(),
            _ => self.children(n),
        }
    }

    /// A matrix alone in a formula, whose every other column starts with
    /// a relation (`= b`), as pandoc writes LaTeX's `align`: aligned lines.
    fn aligned(&mut self, n: Node) -> Option<String> {
        let parent = n.parent()?;
        let alone = m(parent, "oMath")
            && parent.children().filter(|c| c.is_element() && !c.tag_name().name().ends_with("Pr")).count() == 1;
        if !alone {
            return None;
        }
        let rows: Vec<Vec<String>> = n
            .children()
            .filter(|r| m(*r, "mr"))
            .map(|r| r.children().filter(|c| m(*c, "e")).map(|c| self.children(c).trim().to_string()).collect())
            .collect();
        let relation =
            |cell: &str| cell.is_empty() || cell.starts_with(['=', '<', '>', '≤', '≥', '≈', '≡', '∼', '→', '≠', '∝']);
        let columns = rows.first()?.len();
        if columns < 2 || columns % 2 != 0 || !rows.iter().all(|row| row.iter().skip(1).step_by(2).all(|c| relation(c)))
        {
            return None;
        }
        Some(rows.iter().map(|row| row.join(" & ")).collect::<Vec<_>>().join(" \\\n"))
    }

    /// The cells of a matrix: `a, b; c, d`.
    fn matrix(&mut self, n: Node) -> String {
        let rows: Vec<String> = n
            .children()
            .filter(|r| m(*r, "mr"))
            .map(|r| {
                r.children()
                    .filter(|c| m(*c, "e"))
                    .map(|c| protect(&self.children(c)))
                    .map(|c| if c.trim().is_empty() { "#none".to_string() } else { c })
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .collect();
        rows.join("; ")
    }

    /// `m:d`: what is between delimiters, separated by `m:sepChr`.
    fn delimited(&mut self, n: Node) -> String {
        let pr = child(n, "dPr");
        let open = value(pr, "begChr").unwrap_or("(");
        let close = value(pr, "endChr").unwrap_or(")");
        let separator = value(pr, "sepChr").unwrap_or("|");
        let parts: Vec<Node> = n.children().filter(|c| m(*c, "e")).collect();
        // A matrix in its delimiters is a matrix with them.
        if let [only] = parts.as_slice() {
            let inner: Vec<Node> = only.children().filter(|c| c.is_element()).collect();
            if let [matrix] = inner.as_slice() {
                if m(*matrix, "m") {
                    let delim = match (open, close) {
                        ("(", ")") => String::new(),
                        ("[", "]") => "delim: \"[\", ".into(),
                        ("{", "}") => "delim: \"{\", ".into(),
                        ("|", "|") => "delim: \"|\", ".into(),
                        ("‖", "‖") => "delim: \"||\", ".into(),
                        _ => "delim: #none, ".into(),
                    };
                    return format!("mat({delim}{})", self.matrix(*matrix));
                }
                // A brace on the left only: cases.
                if open == "{" && close.is_empty() {
                    if let [array] = inner.as_slice() {
                        if m(*array, "eqArr") {
                            let rows: Vec<String> = array
                                .children()
                                .filter(|c| m(*c, "e"))
                                .map(|c| {
                                    let was = std::mem::replace(&mut self.aligning, true);
                                    let row = self.children(c);
                                    self.aligning = was;
                                    protect(&row)
                                })
                                .collect();
                            return format!("cases({})", rows.join(", "));
                        }
                    }
                }
            }
        }
        let inside: Vec<String> = parts.iter().map(|p| self.children(*p).trim().to_string()).collect();
        let inside = inside.join(&format!(" {} ", delimiter(separator)));
        match (open, close) {
            ("|", "|") => format!("abs({})", or_none(&inside)),
            ("‖", "‖") => format!("norm({})", or_none(&inside)),
            ("⌊", "⌋") => format!("floor({})", or_none(&inside)),
            ("⌈", "⌉") => format!("ceil({})", or_none(&inside)),
            // Typst sizes matched parentheses and brackets itself.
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

    /// The text of `m:r`, as Typst.
    fn run(&mut self, n: Node) -> String {
        let text: String = n
            .children()
            .filter(|c| m(*c, "t") || c.has_tag_name((NS_W, "t")))
            .filter_map(|t| t.text())
            .collect::<String>()
            .nfkc()
            .collect();
        if text.is_empty() {
            return String::new();
        }
        let props = child(n, "rPr");
        let plain = props.is_some_and(|p| child(p, "nor").is_some());
        let upright = value(props, "sty").is_some_and(|s| s == "p");
        if plain {
            return format!("\"{}\"", quote(&text));
        }
        let mut out = String::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_alphabetic() {
                let start = i;
                while i < chars.len() && chars[i].is_alphabetic() {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let piece = if word.chars().count() == 1 {
                    if upright && word.chars().all(|c| c.is_ascii_alphabetic()) {
                        format!("upright({word})")
                    } else {
                        word
                    }
                } else if OPERATORS.contains(&word.as_str()) {
                    word
                } else if upright {
                    format!("\"{word}\"")
                } else {
                    word.chars().map(String::from).collect::<Vec<_>>().join(" ")
                };
                join(&mut out, &piece);
                continue;
            }
            if c.is_ascii_digit() {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_digit()
                        || chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
                {
                    i += 1;
                }
                let number: String = chars[start..i].iter().collect();
                join(&mut out, &number);
                continue;
            }
            i += 1;
            let piece = match c {
                ' ' | '\u{2009}' | '\u{200A}' | '\u{205F}' => " ".to_string(),
                '&' if self.aligning => " & ".into(),
                '"' => "\\\"".into(),
                '_' | '^' | '/' | '\\' | '$' | '#' | '&' | '@' => format!(" \\{c} "),
                '\'' | '′' => "'".into(),
                '{' => "\\{".into(),
                '}' => "\\}".into(),
                '−' => "-".into(),
                '∗' => "*".into(),
                '·' | '⋅' => "dot.c".into(),
                '×' => "times".into(),
                '…' => "dots".into(),
                '⋯' => "dots.c".into(),
                '\u{2061}' | '\u{2062}' | '\u{2063}' | '\u{200B}' => String::new(),
                '(' | ')' | '[' | ']' | '|' | '!' | '.' => c.to_string(),
                ',' | ';' | ':' => format!("{c} "),
                // Operators and relations, spaced.
                other => format!(" {other} "),
            };
            let piece = match piece.as_str() {
                "-" | "times" | "dot.c" | "*" | "dots" | "dots.c" => format!(" {piece} "),
                _ => piece,
            };
            join(&mut out, &piece);
        }
        out
    }
}

/// Appends `piece` to `out`, with a space where Typst would read the two
/// as one name.
fn join(out: &mut String, piece: &str) {
    if piece.is_empty() {
        return;
    }
    let last = out.chars().last();
    let first = piece.chars().next();
    let wordy = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '"' || c == ')' || c == '.');
    let opens = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '"');
    if wordy(last)
        && opens(first)
        && !(last.is_some_and(|l| l.is_ascii_digit()) && first.is_some_and(|f| f.is_ascii_digit()))
    {
        out.push(' ');
    }
    out.push_str(piece);
}

/// A script: in parentheses when it is more than one thing.
fn script(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        "()".into()
    } else if text.chars().count() == 1 || text.chars().all(|c| c.is_ascii_digit()) {
        text.to_string()
    } else {
        format!("({text})")
    }
}

/// Scripts on a base: `x_i^2`, or `attach(a + b, t: 2)` when the base is
/// more than one thing (Typst would attach to its last one).
fn attach(base: &str, sub: &str, sup: &str) -> String {
    let base = base.trim();
    // A script on nothing (`s$^{-1}$`): on an empty text.
    let base = if base.is_empty() { "\"\"" } else { base };
    let simple = base.chars().count() == 1
        || base.chars().all(char::is_alphanumeric)
        || base.ends_with(')') && balanced_call(base)
        || base.starts_with('"') && base.ends_with('"') && base[1..base.len() - 1].find('"').is_none();
    if simple {
        let mut out = base.to_string();
        if !sub.trim().is_empty() {
            out += &format!("_{}", script(sub));
        }
        if !sup.trim().is_empty() {
            out += &format!("^{}", script(sup));
        }
        out
    } else {
        let mut out = format!("attach({}", or_none(base));
        if !sub.trim().is_empty() {
            out += &format!(", b: {}", sub.trim());
        }
        if !sup.trim().is_empty() {
            out += &format!(", t: {}", sup.trim());
        }
        out + ")"
    }
}

/// `name(…)` or `(…)` whose closing parenthesis closes the first one.
fn balanced_call(text: &str) -> bool {
    let Some(open) = text.find('(') else { return false };
    if !text[..open].chars().all(|c| c.is_alphanumeric() || c == '.') {
        return false;
    }
    let mut depth = 0;
    for (i, c) in text.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i == text.len() - 1;
                }
            }
            _ => {}
        }
    }
    false
}

/// A group for `\/`.
fn group(text: &str) -> String {
    if text.chars().count() <= 1 {
        text.to_string()
    } else {
        format!("({text})")
    }
}

fn or_none(text: &str) -> String {
    if text.trim().is_empty() {
        "\"\"".into()
    } else {
        text.trim().to_string()
    }
}

/// Commas and semicolons of a cell that would end it.
fn protect(cell: &str) -> String {
    let mut out = String::new();
    let (mut depth, mut string) = (0usize, false);
    for c in cell.chars() {
        match c {
            '"' => string = !string,
            '(' | '[' if !string => depth += 1,
            ')' | ']' if !string => depth = depth.saturating_sub(1),
            ',' | ';' if !string && depth == 0 => {
                out.push_str(&format!("\"{c}\""));
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

fn quote(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Spaces as a hand would write them.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.trim().chars() {
        if c == ' ' {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typst(omml: &str) -> String {
        let xml = format!("<m:oMath xmlns:m=\"{NS_M}\" xmlns:w=\"{NS_W}\">{omml}</m:oMath>");
        let doc = roxmltree::Document::parse(&xml).unwrap();
        Converter::formula(doc.root_element())
    }

    fn r(text: &str) -> String {
        format!("<m:r><m:t>{text}</m:t></m:r>")
    }

    #[test]
    fn aligned_lines_and_empty_bases() {
        let cell = |t: &str| format!("<m:e>{}</m:e>", r(t));
        let row = |a: &str, b: &str| format!("<m:mr>{}{}</m:mr>", cell(a), cell(b));
        let lines = format!("<m:m>{}{}</m:m>", row("a", "=b+c"), row("", "=d"));
        assert_eq!(typst(&lines), "a & = b + c \\\n & = d");
        // Not alone, or not relations: a matrix.
        assert!(typst(&format!("{}{lines}", r("x"))).contains("mat(delim: #none"));
        assert!(typst(&format!("<m:m>{}</m:m>", row("a", "b"))).starts_with("mat("));
        let script = format!("<m:sSup><m:e></m:e><m:sup>{}</m:sup></m:sSup>", r("-1"));
        assert_eq!(typst(&script), "\"\"^(- 1)");
    }

    #[test]
    fn letters_symbols_and_words() {
        assert_eq!(typst(&r("xy+2.5=α")), "x y + 2.5 = α");
        assert_eq!(typst(&r("a/b_c")), "a \\/ b \\_ c");
        assert_eq!(typst("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>max flow</m:t></m:r>"), "max \"flow\"");
        assert_eq!(typst("<m:r><m:rPr><m:nor/></m:rPr><m:t>if x</m:t></m:r>"), "\"if x\"");
        // Mathematical italic letters are letters.
        assert_eq!(typst(&r("𝑥𝑦")), "x y");
    }

    #[test]
    fn structures() {
        let frac = format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", r("a+b"), r("2"));
        assert_eq!(typst(&frac), "frac(a + b, 2)");
        let sup = format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", r("x"), r("n+1"));
        assert_eq!(typst(&sup), "x^(n + 1)");
        let subsup =
            format!("<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>", r("u"), r("i"), r("2"));
        assert_eq!(typst(&subsup), "u_i^2");
        let root = format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>", r("gh"));
        assert_eq!(typst(&root), "sqrt(g h)");
        let cube = format!("<m:rad><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>", r("3"), r("x"));
        assert_eq!(typst(&cube), "root(3, x)");
        let sum = format!(
            "<m:nary><m:naryPr><m:chr m:val=\"∑\"/></m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
            r("i=1"),
            r("n"),
            r("i")
        );
        assert_eq!(typst(&sum), "sum_(i = 1)^n i");
        let integral =
            format!("<m:nary><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>", r("0"), r("1"), r("f"));
        assert_eq!(typst(&integral), "integral_0^1 f");
        let hat = format!("<m:acc><m:e>{}</m:e></m:acc>", r("u"));
        assert_eq!(typst(&hat), "hat(u)");
        let vector = format!("<m:acc><m:accPr><m:chr m:val=\"\u{20D7}\"/></m:accPr><m:e>{}</m:e></m:acc>", r("v"));
        assert_eq!(typst(&vector), "arrow(v)");
        let paren = format!("<m:d><m:e>{}</m:e></m:d>", r("a+b"));
        assert_eq!(typst(&paren), "(a + b)");
        let abs =
            format!("<m:d><m:dPr><m:begChr m:val=\"|\"/><m:endChr m:val=\"|\"/></m:dPr><m:e>{}</m:e></m:d>", r("x"));
        assert_eq!(typst(&abs), "abs(x)");
        let sin = format!(
            "<m:func><m:fName>{}</m:fName><m:e>{}</m:e></m:func>",
            "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r>",
            r("x")
        );
        assert_eq!(typst(&sin), "sin x");
        let lim = format!(
            "<m:func><m:fName><m:limLow><m:e>{}</m:e><m:lim>{}</m:lim></m:limLow></m:fName><m:e>{}</m:e></m:func>",
            "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>lim</m:t></m:r>",
            r("x→0"),
            r("f")
        );
        assert_eq!(typst(&lim), "lim_(x → 0) f");
        let base = format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", paren, r("2"));
        assert_eq!(typst(&base), "(a + b)^2");
    }

    #[test]
    fn matrices_cases_and_lines() {
        let cell = |t: &str| format!("<m:e>{}</m:e>", r(t));
        let matrix = format!(
            "<m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\"]\"/></m:dPr><m:e><m:m><m:mr>{}{}</m:mr><m:mr>{}{}</m:mr></m:m></m:e></m:d>",
            cell("a"),
            cell("b"),
            cell("c"),
            cell("d")
        );
        assert_eq!(typst(&matrix), "mat(delim: \"[\", a, b; c, d)");
        let cases = format!(
            "<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:eqArr>{}{}</m:eqArr></m:e></m:d>",
            cell("1&amp;x>0"),
            cell("0&amp;x≤0")
        );
        assert_eq!(typst(&cases), "cases(1 & x > 0, 0 & x ≤ 0)");
        let lines = format!("<m:eqArr>{}{}</m:eqArr>", cell("a&amp;=b"), cell("&amp;=c"));
        assert_eq!(typst(&lines), "a & = b \\\n& = c");
    }

    /// Every formula above is Typst that typesets.
    #[test]
    fn what_is_written_is_valid_typst() {
        let none = |_: &str| -> Option<usize> { None };
        for source in [
            "x y + 2.5 = α",
            "a \\/ b \\_ c",
            "max \"flow\"",
            "(a + b)^2",
            "sum_(i = 1)^n i",
            "lim_(x → 0) f",
            "mat(delim: \"[\", a, b; c, d)",
            "cases(1 & x > 0, 0 & x ≤ 0)",
            "attach(a + b, t: 2)",
            "abs(x)",
            "integral_0^1 f",
            "limits(x)_(n)",
        ] {
            assert!(
                crate::typst_math::convert(source, &none).is_ok(),
                "{source}: {:?}",
                crate::typst_math::convert(source, &none)
            );
        }
    }
}
