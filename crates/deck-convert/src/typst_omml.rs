//! Typst maths to Office maths (OMML), for the Word export of written
//! documents: the formulas stay formulas, which Word edits.
//!
//! A formula is parsed with Typst's own parser of math mode, as for the
//! LaTeX export ([`crate::typst_math`]), and its syntax tree is written as
//! the elements of `m:oMath`:
//!
//! - the symbols are their characters, which is what Word wants;
//! - attachments are `m:sSub`, `m:sSup` and `m:sSubSup`; fractions `m:f`;
//!   roots `m:rad`; delimiters `m:d`; accents `m:acc`; matrices `m:m`;
//! - a big operator (`sum`, `integral`…) takes what follows it, up to the
//!   next relation or sum, as its operand (`m:nary`); a named operator
//!   (`sin`, `lim`…) takes the next term (`m:func`);
//! - a notation is replaced by its definition, with its arguments.
//!
//! A formula of several lines is an `m:eqArr`, its alignment points kept.

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

use crate::typst_math::{resolve, Arguments};

/// What a notation stands for.
#[derive(Debug, Clone, Default)]
pub struct Definition {
    /// How many arguments it takes.
    pub arguments: usize,
    /// Its Typst math source, `#1`, `#2`… standing for the arguments.
    pub source: String,
    /// The style applied to it: a notation of one argument.
    pub style: Option<String>,
}

/// Finds a notation by its name.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<Definition>;

/// The OMML of a formula: the content of an `m:oMath` element.
pub fn to_omml(source: &str, notation: Lookup) -> Result<String, String> {
    let root = parse(source)?;
    let mut converter =
        Converter { notation, style: Style::default(), arguments: vec![], depth: 0, aligning: false, unknown: vec![] };
    let children: Vec<&SyntaxNode> = root.children().collect();
    let lines: Vec<&[&SyntaxNode]> = children.split(|node| node.kind() == SyntaxKind::Linebreak).collect();
    let lines: Vec<&[&SyntaxNode]> =
        lines.into_iter().filter(|line| line.iter().any(|node| node.kind() != SyntaxKind::Space)).collect();
    let out = if lines.len() > 1 {
        let mut rows = String::new();
        for line in lines {
            converter.aligning = true;
            rows += &format!("<m:e>{}</m:e>", converter.sequence(line)?);
        }
        format!("<m:eqArr>{rows}</m:eqArr>")
    } else {
        converter.sequence(&children)?
    };
    if !converter.unknown.is_empty() {
        return Err(format!("unknown names, neither Typst's nor notations: {}", converter.unknown.join(", ")));
    }
    Ok(out)
}

fn parse(source: &str) -> Result<SyntaxNode, String> {
    let root = typst_syntax::parse_math(source);
    match root.errors().first() {
        Some(error) => Err(format!("the formula is not valid Typst: {}", error.message)),
        None => Ok(root),
    }
}

/// Text for XML.
pub fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// How the letters of a run are set.
#[derive(Clone, Copy, Default, PartialEq)]
struct Style {
    /// `p` upright, `b` bold, `bi` bold italic, `i` italic.
    sty: Option<&'static str>,
    /// `double-struck`, `script`, `fraktur`, `sans-serif`, `monospace`.
    scr: Option<&'static str>,
}

struct Converter<'a> {
    notation: Lookup<'a>,
    style: Style,
    /// The arguments of the notations being replaced, innermost last.
    arguments: Vec<Vec<String>>,
    depth: usize,
    /// In the lines of a formula: the alignment points are kept.
    aligning: bool,
    unknown: Vec<String>,
}

/// The first private character standing for an argument (`#1`).
const PLACEHOLDER: u32 = 0xE000;

const NARY: &str = "∑∏∐∫∬∭∮∯∰⋃⋂⋁⋀⨁⨂⨀⨄⨆";
const INTEGRALS: &str = "∫∬∭∮∯∰";
/// What ends the operand of a big operator.
const STOPS: &str = "=<>≤≥≠≈≡∼≃≅≪≫→←↔⇒⇐⇔↦∈∉⊂⊃⊆⊇+−-±∓,;";

const OPERATORS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "csch", "ctg", "deg", "det", "dim",
    "exp", "gcd", "lcm", "hom", "id", "im", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "mod", "Pr", "sec", "sech", "sin", "sinc", "sinh", "sup", "tan", "tanh", "tg", "tr",
];
/// The operators whose subscript goes under them.
const LIMITS: &[&str] = &["lim", "liminf", "limsup", "max", "min", "sup", "inf", "det", "gcd", "lcm", "Pr"];

fn space(name: &str) -> Option<&'static str> {
    Some(match name {
        "thin" => "\u{2009}",
        "med" => "\u{205f}",
        "thick" => "\u{2004}",
        "quad" => "\u{2003}",
        "wide" => "\u{2003}\u{2003}",
        _ => return None,
    })
}

/// The combining character of an accent, from the symbol called.
fn accent(value: &str) -> Option<&'static str> {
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

fn is_space(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::Space
}

/// The name of an identifier or of what is called.
fn name_of(node: &SyntaxNode) -> Option<String> {
    match node.kind() {
        SyntaxKind::MathIdent | SyntaxKind::FieldAccess => Some(node.clone().into_text().to_string()),
        SyntaxKind::FuncCall => node.children().next().map(|callee| callee.clone().into_text().to_string()),
        _ => None,
    }
}

/// A node without the groups that only hold it.
fn sole(node: &SyntaxNode) -> &SyntaxNode {
    let mut node = node;
    while node.kind() == SyntaxKind::Math {
        let mut content = node.children().filter(|child| {
            !matches!(child.kind(), SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen)
        });
        match (content.next(), content.next()) {
            (Some(only), None) => node = only,
            _ => break,
        }
    }
    node
}

impl Converter<'_> {
    fn run(&self, text: &str) -> String {
        self.run_as(text, self.style)
    }

    fn run_as(&self, text: &str, style: Style) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut properties = String::new();
        if let Some(scr) = style.scr {
            properties += &format!("<m:scr m:val=\"{scr}\"/>");
        }
        if let Some(sty) = style.sty {
            properties += &format!("<m:sty m:val=\"{sty}\"/>");
        }
        if !properties.is_empty() {
            properties = format!("<m:rPr>{properties}</m:rPr>");
        }
        format!("<m:r>{properties}<m:t xml:space=\"preserve\">{}</m:t></m:r>", xml(text))
    }

    fn upright(&self, text: &str) -> String {
        self.run_as(text, Style { sty: Some(if self.style.sty == Some("b") { "b" } else { "p" }), scr: None })
    }

    /// Text that is not maths.
    fn text(&self, text: &str) -> String {
        format!("<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>", xml(text))
    }

    fn unknown(&mut self, name: &str) {
        if !self.unknown.iter().any(|known| known == name) {
            self.unknown.push(name.to_string());
        }
    }

    fn group(&mut self, node: &SyntaxNode) -> Result<String, String> {
        match node.kind() {
            SyntaxKind::Math => {
                let children: Vec<&SyntaxNode> = node.children().collect();
                self.sequence(&children)
            }
            _ => self.sequence(&[node]),
        }
    }

    /// With a style for the letters.
    fn styled(&mut self, style: Style, node: &SyntaxNode) -> Result<String, String> {
        let before = std::mem::replace(&mut self.style, style);
        let out = self.group(node);
        self.style = before;
        out
    }

    /// The character of a node that is one symbol.
    fn symbol_of(&self, node: &SyntaxNode) -> Option<String> {
        let node = sole(node);
        match node.kind() {
            SyntaxKind::MathText | SyntaxKind::Text => Some(node.text().to_string()),
            SyntaxKind::MathShorthand => node.cast::<ast::MathShorthand>().map(|s| s.get().to_string()),
            SyntaxKind::Escape => node.cast::<ast::Escape>().map(|e| e.get().to_string()),
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => {
                let name = node.clone().into_text();
                if (self.notation)(&name).is_some() {
                    return None;
                }
                resolve(&name).map(str::to_string)
            }
            SyntaxKind::Str => node.cast::<ast::Str>().map(|s| s.get().to_string()),
            _ => None,
        }
    }

    /// The big operator a node is, alone or with its limits.
    fn nary(&self, node: &SyntaxNode) -> Option<String> {
        let base = match node.kind() {
            SyntaxKind::MathAttach => node.cast::<ast::MathAttach>()?.base().to_untyped(),
            _ => node,
        };
        let symbol = self.symbol_of(base)?;
        let mut chars = symbol.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if NARY.contains(c) => Some(symbol),
            _ => None,
        }
    }

    /// The named operator a node is, alone or with scripts.
    fn operator(&self, node: &SyntaxNode) -> Option<String> {
        let base = match node.kind() {
            SyntaxKind::MathAttach => node.cast::<ast::MathAttach>()?.base().to_untyped(),
            _ => node,
        };
        let base = sole(base);
        if !matches!(base.kind(), SyntaxKind::MathIdent) {
            return None;
        }
        let name = base.clone().into_text().to_string();
        ((self.notation)(&name).is_none() && OPERATORS.contains(&name.as_str())).then_some(name)
    }

    /// Whether a node ends the operand of a big operator.
    fn stops(&self, node: &SyntaxNode) -> bool {
        match node.kind() {
            SyntaxKind::MathAlignPoint | SyntaxKind::Linebreak => true,
            SyntaxKind::MathText | SyntaxKind::MathShorthand | SyntaxKind::MathIdent | SyntaxKind::FieldAccess => {
                self.symbol_of(node).is_some_and(|s| {
                    let mut chars = s.chars();
                    matches!((chars.next(), chars.next()), (Some(c), None) if STOPS.contains(c))
                })
            }
            _ => false,
        }
    }

    fn sequence(&mut self, nodes: &[&SyntaxNode]) -> Result<String, String> {
        let mut out = String::new();
        let mut i = 0;
        while i < nodes.len() {
            let node = nodes[i];
            i += 1;
            match node.kind() {
                SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen => continue,
                SyntaxKind::Str => {
                    // Typst keeps the space of the source around a text.
                    let text = node.cast::<ast::Str>().map(|s| s.get().to_string()).unwrap_or_default();
                    let before = i >= 2 && is_space(nodes[i - 2]) && !out.is_empty() && !text.starts_with(' ');
                    let after =
                        nodes.get(i).is_some_and(|n| is_space(n)) && nodes.get(i + 1).is_some() && !text.ends_with(' ');
                    out +=
                        &self.text(&format!("{}{text}{}", if before { " " } else { "" }, if after { " " } else { "" }));
                    continue;
                }
                _ => {}
            }
            if let Some(symbol) = self.nary(node) {
                // The operand: what follows, up to the next relation or sum.
                let start = i;
                while i < nodes.len() && !self.stops(nodes[i]) {
                    i += 1;
                }
                let operand = self.sequence(&nodes[start..i])?;
                out += &self.big(node, &symbol, &operand)?;
                continue;
            }
            if let Some(name) = self.operator(node) {
                let mut next = i;
                while next < nodes.len() && is_space(nodes[next]) {
                    next += 1;
                }
                let takes = nodes.get(next).is_some_and(|n| {
                    !self.stops(n) && self.nary(n).is_none() && !matches!(n.kind(), SyntaxKind::MathPrimes)
                });
                let function = self.function_name(node, &name)?;
                if takes {
                    let operand = self.sequence(&nodes[next..next + 1])?;
                    i = next + 1;
                    out += &format!("<m:func><m:fName>{function}</m:fName><m:e>{operand}</m:e></m:func>");
                } else {
                    out += &function;
                }
                continue;
            }
            out += &self.node(node)?;
        }
        Ok(out)
    }

    /// A big operator with its limits and its operand.
    fn big(&mut self, node: &SyntaxNode, symbol: &str, operand: &str) -> Result<String, String> {
        let (mut bottom, mut top) = (None, None);
        if let Some(attach) = node.cast::<ast::MathAttach>() {
            if let Some(b) = attach.bottom() {
                bottom = Some(self.group(b.to_untyped())?);
            }
            if let Some(t) = attach.top() {
                top = Some(self.group(t.to_untyped())?);
            }
        }
        let place = if symbol.chars().all(|c| INTEGRALS.contains(c)) { "subSup" } else { "undOvr" };
        let hide = |part: &Option<String>, name: &str| {
            if part.is_none() {
                format!("<m:{name}Hide m:val=\"1\"/>")
            } else {
                String::new()
            }
        };
        Ok(format!(
            "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{place}\"/>{}{}</m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{operand}</m:e></m:nary>",
            xml(symbol),
            hide(&bottom, "sub"),
            hide(&top, "sup"),
            bottom.unwrap_or_default(),
            top.unwrap_or_default(),
        ))
    }

    /// The name of an operator, with its limits or scripts.
    fn function_name(&mut self, node: &SyntaxNode, name: &str) -> Result<String, String> {
        let shown = match name {
            "liminf" => "lim inf",
            "limsup" => "lim sup",
            name => name,
        };
        let base = self.upright(shown);
        let Some(attach) = node.cast::<ast::MathAttach>() else { return Ok(base) };
        let bottom = attach.bottom().map(|b| self.group(b.to_untyped())).transpose()?;
        let top = attach.top().map(|t| self.group(t.to_untyped())).transpose()?;
        if LIMITS.contains(&name) {
            let mut out = base;
            if let Some(bottom) = bottom {
                out = format!("<m:limLow><m:e>{out}</m:e><m:lim>{bottom}</m:lim></m:limLow>");
            }
            if let Some(top) = top {
                out = format!("<m:limUpp><m:e>{out}</m:e><m:lim>{top}</m:lim></m:limUpp>");
            }
            return Ok(out);
        }
        Ok(scripts(&base, bottom.as_deref(), top.as_deref()))
    }

    fn node(&mut self, node: &SyntaxNode) -> Result<String, String> {
        Ok(match node.kind() {
            SyntaxKind::Math => self.group(node)?,
            SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen => String::new(),
            SyntaxKind::MathText | SyntaxKind::Text => {
                let text = node.text();
                let mut out = String::new();
                let mut plain = String::new();
                for c in text.chars() {
                    match (c as u32).checked_sub(PLACEHOLDER).filter(|i| *i < 16) {
                        Some(index) => {
                            out += &self.run(&plain);
                            plain.clear();
                            let argument = self.arguments.last().and_then(|a| a.get(index as usize)).cloned();
                            out += &argument.ok_or("an argument of a notation is missing")?;
                        }
                        None => plain.push(if c == '-' { '−' } else { c }),
                    }
                }
                out + &self.run(&plain)
            }
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => self.name(&node.clone().into_text())?,
            SyntaxKind::MathShorthand => {
                let shorthand: ast::MathShorthand = node.cast().ok_or("a shorthand was expected")?;
                self.run(&shorthand.get().to_string())
            }
            SyntaxKind::Escape => {
                let escape: ast::Escape = node.cast().ok_or("an escape was expected")?;
                self.run(&escape.get().to_string())
            }
            SyntaxKind::Str => self.text(&node.cast::<ast::Str>().map(|s| s.get().to_string()).unwrap_or_default()),
            SyntaxKind::MathAlignPoint => {
                if self.aligning {
                    "<m:r><m:t>&amp;</m:t></m:r>".to_string()
                } else {
                    String::new()
                }
            }
            SyntaxKind::Linebreak => String::new(),
            SyntaxKind::MathPrimes => self.run(&"′".repeat(node.children().count())),
            SyntaxKind::MathDelimited => self.delimited(node)?,
            SyntaxKind::MathAttach => self.attach(node)?,
            SyntaxKind::MathFrac => {
                let frac: ast::MathFrac = node.cast().ok_or("a fraction was expected")?;
                let num = self.group(frac.num().to_untyped())?;
                let den = self.group(frac.denom().to_untyped())?;
                fraction(&num, &den, true)
            }
            SyntaxKind::MathRoot => {
                let root: ast::MathRoot = node.cast().ok_or("a root was expected")?;
                let radicand = self.group(root.radicand().to_untyped())?;
                let index = root.index().map(|i| self.run(&i.to_string()));
                radical(index.as_deref(), &radicand)
            }
            SyntaxKind::FuncCall => self.call(node)?,
            SyntaxKind::Hash => return Err("embedded code (#…) cannot be converted for Word".into()),
            kind => return Err(format!("{} cannot be converted for Word", kind.name())),
        })
    }

    /// A name alone: a notation, an operator, a space or a symbol.
    fn name(&mut self, name: &str) -> Result<String, String> {
        if let Some(definition) = (self.notation)(name) {
            if definition.arguments > 0 {
                return Err(format!("the notation {name} takes {} argument(s)", definition.arguments));
            }
            return self.expand(name, &definition, vec![]);
        }
        if let Some(space) = space(name) {
            return Ok(self.run(space));
        }
        if name == "dif" || name == "Dif" {
            return Ok(self.upright(if name == "dif" { "d" } else { "D" }));
        }
        if OPERATORS.contains(&name) {
            return self.function_name(&SyntaxNode::default(), name);
        }
        match resolve(name) {
            Some(value) => Ok(self.run(value)),
            None => {
                self.unknown(name);
                Ok(self.run(name))
            }
        }
    }

    /// A notation replaced by its definition.
    fn expand(&mut self, name: &str, definition: &Definition, arguments: Vec<String>) -> Result<String, String> {
        if self.depth > 16 {
            return Err(format!("the notation {name} is defined by itself"));
        }
        // `#1` becomes a character the parser takes as a letter.
        let mut source = String::new();
        let mut chars = definition.source.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek().and_then(|d| d.to_digit(10))) {
                ('#', Some(digit)) if digit >= 1 => {
                    chars.next();
                    source.push(' ');
                    source.push(char::from_u32(PLACEHOLDER + digit - 1).unwrap_or(' '));
                    source.push(' ');
                }
                _ => source.push(c),
            }
        }
        let root = parse(&source).map_err(|e| format!("the notation {name}: {e}"))?;
        self.depth += 1;
        self.arguments.push(arguments);
        let aligning = std::mem::replace(&mut self.aligning, false);
        let body = self.group(&root);
        self.aligning = aligning;
        self.arguments.pop();
        self.depth -= 1;
        let body = body?;
        match definition.style.as_deref().and_then(|style| Some((style, (self.notation)(style)?))) {
            Some((style, definition)) => self.expand(style, &definition, vec![body]),
            None => Ok(body),
        }
    }

    fn delimiter(&self, node: &SyntaxNode) -> String {
        self.symbol_of(node).unwrap_or_else(|| node.clone().into_text().to_string())
    }

    fn delimited(&mut self, node: &SyntaxNode) -> Result<String, String> {
        let children: Vec<&SyntaxNode> = node.children().filter(|child| !is_space(child)).collect();
        let [open, body @ .., close] = children.as_slice() else {
            return Err("delimiters without content".into());
        };
        let all: Vec<&SyntaxNode> = node.children().collect();
        // The body with its spaces, for the texts in it.
        let inner = if all.len() >= 2 { &all[1..all.len() - 1] } else { body };
        let content = self.sequence(inner)?;
        Ok(fence(&self.delimiter(open), &[content], &self.delimiter(close), ""))
    }

    fn attach(&mut self, node: &SyntaxNode) -> Result<String, String> {
        let attach: ast::MathAttach = node.cast().ok_or("an attachment was expected")?;
        let base_node = attach.base().to_untyped();
        let primes: usize = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::MathPrimes)
            .map(|primes| primes.children().count())
            .sum();
        let bottom = attach.bottom().map(|b| self.group(b.to_untyped())).transpose()?;
        let top = attach.top().map(|t| self.group(t.to_untyped())).transpose()?;

        // `limits(x)_a^b` and `scripts(x)_a^b`.
        let sole_base = sole(base_node);
        if sole_base.kind() == SyntaxKind::FuncCall {
            let name = name_of(sole_base).unwrap_or_default();
            if (name == "limits" || name == "scripts") && (self.notation)(&name).is_none() {
                let arguments = sole_base.children().nth(1).ok_or("a call without arguments")?;
                let arguments = Arguments::read(&name, arguments)?;
                let mut out = self.group(arguments.exactly(&name, 1)?[0])?;
                if name == "scripts" {
                    return Ok(scripts(&out, bottom.as_deref(), top.as_deref()));
                }
                if let Some(bottom) = bottom {
                    out = format!("<m:limLow><m:e>{out}</m:e><m:lim>{bottom}</m:lim></m:limLow>");
                }
                if let Some(top) = top {
                    out = format!("<m:limUpp><m:e>{out}</m:e><m:lim>{top}</m:lim></m:limUpp>");
                }
                return Ok(out);
            }
        }
        if let Some(symbol) = self.nary(node) {
            return self.big(node, &symbol, "");
        }
        if let Some(name) = self.operator(node) {
            return self.function_name(node, &name);
        }
        let mut base = self.group(base_node)?;
        base += &self.run(&"′".repeat(primes));
        Ok(scripts(&base, bottom.as_deref(), top.as_deref()))
    }

    /// The arguments of a call in parentheses, after what is called.
    fn applied(&mut self, arguments: &Arguments) -> Result<String, String> {
        let mut cells = vec![];
        for argument in &arguments.positional {
            cells.push(self.group(argument)?);
        }
        for row in &arguments.rows {
            for cell in row.iter().flatten() {
                cells.push(self.group(cell)?);
            }
        }
        Ok(fence("(", &cells, ")", ","))
    }

    fn call(&mut self, node: &SyntaxNode) -> Result<String, String> {
        let mut children = node.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else {
            return Err("a call without arguments".into());
        };
        let name = callee.clone().into_text().to_string();
        let name = name.as_str();
        let arguments = Arguments::read(name, arguments)?;

        if let Some(definition) = (self.notation)(name) {
            if definition.arguments == 0 {
                return Ok(self.expand(name, &definition, vec![])? + &self.applied(&arguments)?);
            }
            if definition.arguments != arguments.positional.len() || !arguments.rows.is_empty() {
                return Err(format!("the notation {name} takes {} argument(s)", definition.arguments));
            }
            let mut values = vec![];
            for argument in &arguments.positional {
                values.push(self.group(argument)?);
            }
            return self.expand(name, &definition, values);
        }

        let one = |converter: &mut Self| -> Result<String, String> { converter.group(arguments.exactly(name, 1)?[0]) };
        let letters = |converter: &mut Self, style: Style| -> Result<String, String> {
            converter.styled(style, arguments.exactly(name, 1)?[0])
        };
        let current = self.style;
        Ok(match name {
            "frac" | "binom" => {
                let (upper, lower) = match arguments.positional.as_slice() {
                    [upper, lower @ ..] if !lower.is_empty() && (name == "binom" || lower.len() == 1) => (upper, lower),
                    _ => return Err(format!("{name} takes 2 arguments")),
                };
                let upper = self.group(upper)?;
                let mut parts = vec![];
                for part in lower {
                    parts.push(self.group(part)?);
                }
                let lower = parts.join(&self.run(","));
                if name == "frac" {
                    fraction(&upper, &lower, true)
                } else {
                    fence("(", &[fraction(&upper, &lower, false)], ")", "")
                }
            }
            "sqrt" => radical(None, &one(self)?),
            "root" => {
                let [index, radicand] = arguments.exactly(name, 2)? else { unreachable!() };
                let (index, radicand) = (self.group(index)?, self.group(radicand)?);
                radical(Some(&index), &radicand)
            }
            "abs" => fence("|", &[one(self)?], "|", ""),
            "norm" => fence("‖", &[one(self)?], "‖", ""),
            "floor" => fence("⌊", &[one(self)?], "⌋", ""),
            "ceil" => fence("⌈", &[one(self)?], "⌉", ""),
            "round" => fence("⌊", &[one(self)?], "⌉", ""),
            "lr" | "stretch" | "display" | "inline" | "script" | "sscript" | "mid" => {
                let mut out = String::new();
                for argument in &arguments.positional {
                    out += &self.group(argument)?;
                }
                out
            }
            "class" => match arguments.positional.as_slice() {
                [_, body] => self.group(body)?,
                _ => return Err("class takes 2 arguments".into()),
            },
            "mat" | "vec" | "cases" => self.table(name, &arguments)?,
            "op" => {
                let body = arguments.exactly(name, 1)?[0];
                match body.cast::<ast::Str>() {
                    Some(text) => self.upright(&text.get()),
                    None => letters(self, Style { sty: Some("p"), scr: None })?,
                }
            }
            "limits" | "scripts" => one(self)?,
            "upright" => letters(self, Style { sty: Some(if current.sty == Some("b") { "b" } else { "p" }), ..current })?,
            "italic" => letters(self, Style { sty: Some(if current.sty == Some("b") { "bi" } else { "i" }), ..current })?,
            "bold" => letters(self, Style { sty: Some(if current.sty == Some("p") { "b" } else { "bi" }), ..current })?,
            "bb" => letters(self, Style { sty: None, scr: Some("double-struck") })?,
            "cal" | "scr" => letters(self, Style { sty: None, scr: Some("script") })?,
            "frak" => letters(self, Style { sty: None, scr: Some("fraktur") })?,
            "sans" => letters(self, Style { scr: Some("sans-serif"), ..current })?,
            "mono" => letters(self, Style { scr: Some("monospace"), ..current })?,
            "serif" => letters(self, Style { scr: None, ..current })?,
            "overline" | "underline" => {
                let position = if name == "overline" { "top" } else { "bot" };
                format!("<m:bar><m:barPr><m:pos m:val=\"{position}\"/></m:barPr><m:e>{}</m:e></m:bar>", one(self)?)
            }
            "overbrace" | "underbrace" | "overbracket" | "underbracket" | "overparen" | "underparen" | "overshell"
            | "undershell" => {
                let (body, note) = match arguments.positional.as_slice() {
                    [body] => (self.group(body)?, None),
                    [body, note] => (self.group(body)?, Some(self.group(note)?)),
                    _ => return Err(format!("{name} takes 1 or 2 arguments")),
                };
                let over = name.starts_with("over");
                let character = match name.trim_start_matches("over").trim_start_matches("under") {
                    "brace" if over => "⏞",
                    "brace" => "⏟",
                    "bracket" if over => "⎴",
                    "bracket" => "⎵",
                    "paren" if over => "⏜",
                    "paren" => "⏝",
                    _ if over => "⏠",
                    _ => "⏡",
                };
                let (position, align) = if over { ("top", "bot") } else { ("bot", "top") };
                let group = format!(
                    "<m:groupChr><m:groupChrPr><m:chr m:val=\"{character}\"/><m:pos m:val=\"{position}\"/><m:vertJc m:val=\"{align}\"/></m:groupChrPr><m:e>{body}</m:e></m:groupChr>"
                );
                match note {
                    Some(note) if over => format!("<m:limUpp><m:e>{group}</m:e><m:lim>{note}</m:lim></m:limUpp>"),
                    Some(note) => format!("<m:limLow><m:e>{group}</m:e><m:lim>{note}</m:lim></m:limLow>"),
                    None => group,
                }
            }
            "cancel" => format!(
                "<m:borderBox><m:borderBoxPr><m:hideTop m:val=\"1\"/><m:hideBot m:val=\"1\"/><m:hideLeft m:val=\"1\"/><m:hideRight m:val=\"1\"/><m:strikeBLTR m:val=\"1\"/></m:borderBoxPr><m:e>{}</m:e></m:borderBox>",
                one(self)?
            ),
            "accent" => {
                let [base, mark] = arguments.exactly(name, 2)? else { unreachable!() };
                let mark = self.symbol_of(mark).and_then(|m| accent(&m)).ok_or("accent: an accent Word does not have")?;
                accented(mark, &self.group(base)?)
            }
            "attach" => {
                let base = self.group(arguments.exactly(name, 1)?[0])?;
                let mut part = |key: &str| arguments.named(key).map(|n| self.group(n)).transpose();
                let (top, bottom) = (part("t")?.or(part("tr")?), part("b")?.or(part("br")?));
                let (top_left, bottom_left) = (part("tl")?, part("bl")?);
                let out = scripts(&base, bottom.as_deref(), top.as_deref());
                if top_left.is_some() || bottom_left.is_some() {
                    format!(
                        "<m:sPre><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{out}</m:e></m:sPre>",
                        bottom_left.unwrap_or_default(),
                        top_left.unwrap_or_default()
                    )
                } else {
                    out
                }
            }
            _ => {
                // A symbol or an operator applied: `sin(x)`, `Gamma(z)`, `hat(x)`.
                if OPERATORS.contains(&name) {
                    let function = self.function_name(&SyntaxNode::default(), name)?;
                    let operand = self.applied(&arguments)?;
                    return Ok(format!("<m:func><m:fName>{function}</m:fName><m:e>{operand}</m:e></m:func>"));
                }
                let Some(value) = resolve(name) else {
                    self.unknown(name);
                    return Ok(self.run(name) + &self.applied(&arguments)?);
                };
                match accent(value) {
                    Some(mark) if arguments.positional.len() == 1 && arguments.rows.is_empty() => {
                        accented(mark, &self.group(arguments.positional[0])?)
                    }
                    _ => self.run(value) + &self.applied(&arguments)?,
                }
            }
        })
    }

    /// `mat`, `vec` and `cases`.
    fn table(&mut self, name: &str, arguments: &Arguments) -> Result<String, String> {
        let mut rows: Vec<Vec<String>> = vec![];
        if arguments.rows.is_empty() {
            match name {
                // One row.
                "mat" => {
                    let mut row = vec![];
                    for cell in &arguments.positional {
                        row.push(self.group(cell)?);
                    }
                    rows.push(row);
                }
                // One per line; an alignment point parts the cells of a case.
                _ => {
                    for cell in &arguments.positional {
                        let children: Vec<&SyntaxNode> = match cell.kind() {
                            SyntaxKind::Math => cell.children().collect(),
                            _ => vec![cell],
                        };
                        let mut row = vec![];
                        for part in children.split(|n| n.kind() == SyntaxKind::MathAlignPoint) {
                            row.push(self.sequence(part)?);
                        }
                        rows.push(row);
                    }
                }
            }
        } else {
            for cells in &arguments.rows {
                let mut row = vec![];
                for cell in cells {
                    row.push(match cell {
                        Some(cell) => self.group(cell)?,
                        None => String::new(),
                    });
                }
                rows.push(row);
            }
        }
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let align = if name == "cases" { "left" } else { "center" };
        let mut matrix = format!(
            "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"{columns}\"/><m:mcJc m:val=\"{align}\"/></m:mcPr></m:mc></m:mcs></m:mPr>"
        );
        for row in &rows {
            matrix += "<m:mr>";
            for column in 0..columns {
                matrix += &format!("<m:e>{}</m:e>", row.get(column).map(String::as_str).unwrap_or(""));
            }
            matrix += "</m:mr>";
        }
        matrix += "</m:m>";
        let (open, close) = match arguments.named("delim").map(|d| self.delimiter(d)) {
            _ if name == "cases" => ("{".to_string(), String::new()),
            Some(open) => {
                let close = match open.as_str() {
                    "(" => ")",
                    "[" => "]",
                    "{" => "}",
                    "|" => "|",
                    "‖" => "‖",
                    "⟨" => "⟩",
                    _ => "",
                };
                if close.is_empty() {
                    (String::new(), String::new())
                } else {
                    (open, close.to_string())
                }
            }
            None => ("(".to_string(), ")".to_string()),
        };
        if open.is_empty() && close.is_empty() {
            return Ok(matrix);
        }
        Ok(fence(&open, &[matrix], &close, ""))
    }
}

/// Delimiters around their content, which they grow with.
fn fence(open: &str, content: &[String], close: &str, separator: &str) -> String {
    let mut properties = format!("<m:begChr m:val=\"{}\"/>", xml(open));
    if !separator.is_empty() {
        properties += &format!("<m:sepChr m:val=\"{}\"/>", xml(separator));
    }
    properties += &format!("<m:endChr m:val=\"{}\"/>", xml(close));
    let cells: String = content.iter().map(|c| format!("<m:e>{c}</m:e>")).collect();
    format!("<m:d><m:dPr>{properties}</m:dPr>{}</m:d>", if cells.is_empty() { "<m:e/>".to_string() } else { cells })
}

fn fraction(num: &str, den: &str, bar: bool) -> String {
    let properties = if bar { "" } else { "<m:fPr><m:type m:val=\"noBar\"/></m:fPr>" };
    format!("<m:f>{properties}<m:num>{num}</m:num><m:den>{den}</m:den></m:f>")
}

fn radical(index: Option<&str>, radicand: &str) -> String {
    match index {
        Some(index) => format!("<m:rad><m:deg>{index}</m:deg><m:e>{radicand}</m:e></m:rad>"),
        None => {
            format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{radicand}</m:e></m:rad>")
        }
    }
}

fn accented(mark: &str, base: &str) -> String {
    format!("<m:acc><m:accPr><m:chr m:val=\"{mark}\"/></m:accPr><m:e>{base}</m:e></m:acc>")
}

/// A base with its subscript and superscript.
fn scripts(base: &str, bottom: Option<&str>, top: Option<&str>) -> String {
    match (bottom, top) {
        (None, None) => base.to_string(),
        (Some(bottom), None) => format!("<m:sSub><m:e>{base}</m:e><m:sub>{bottom}</m:sub></m:sSub>"),
        (None, Some(top)) => format!("<m:sSup><m:e>{base}</m:e><m:sup>{top}</m:sup></m:sSup>"),
        (Some(bottom), Some(top)) => {
            format!("<m:sSubSup><m:e>{base}</m:e><m:sub>{bottom}</m:sub><m:sup>{top}</m:sup></m:sSubSup>")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn omml(source: &str) -> String {
        let none = |_: &str| None;
        let out = to_omml(source, &none).unwrap_or_else(|e| panic!("{source}: {e}"));
        let wrapped = format!("<m:oMath xmlns:m=\"m\">{out}</m:oMath>");
        roxmltree::Document::parse(&wrapped).unwrap_or_else(|e| panic!("{source}: {e}\n{out}"));
        out
    }

    fn run(text: &str) -> String {
        format!("<m:r><m:t xml:space=\"preserve\">{text}</m:t></m:r>")
    }

    #[test]
    fn scripts_fractions_and_roots() {
        assert_eq!(omml("x^2"), format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", run("x"), run("2")));
        assert!(omml("a_i^2").starts_with("<m:sSubSup>"));
        assert_eq!(omml("a/b"), format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", run("a"), run("b")));
        assert!(omml("sqrt(x)").contains("<m:degHide m:val=\"1\"/>"));
        assert!(omml("root(3, x)").starts_with(&format!("<m:rad><m:deg>{}</m:deg>", run("3"))));
        assert!(omml("binom(n, k)").contains("<m:type m:val=\"noBar\"/>"));
    }

    #[test]
    fn big_operators_take_their_operand() {
        let sum = omml("sum_(i=1)^n i^2");
        assert!(sum.starts_with("<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/>"), "{sum}");
        assert!(sum.ends_with("</m:sSup></m:e></m:nary>"), "{sum}");
        let integral = omml("integral_0^1 f(x) dif x");
        assert!(integral.contains("<m:limLoc m:val=\"subSup\"/>") && integral.ends_with("</m:e></m:nary>"));
        let limit = omml("lim_(x -> 0) f");
        assert!(limit.starts_with("<m:func><m:fName><m:limLow>") && limit.contains("→"), "{limit}");
        assert!(omml("sin(x)").starts_with("<m:func><m:fName><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr>"));
    }

    #[test]
    fn delimiters_matrices_and_cases() {
        assert!(omml("lr((a/b))")
            .starts_with("<m:d><m:dPr><m:begChr m:val=\"(\"/><m:endChr m:val=\")\"/></m:dPr><m:e><m:f>"));
        assert!(omml("abs(x)").contains("<m:begChr m:val=\"|\"/>") && omml("norm(y)").contains("‖"));
        let matrix = omml("mat(1, 2; 3, 4)");
        assert!(matrix.contains("<m:count m:val=\"2\"/>") && matrix.matches("<m:mr>").count() == 2, "{matrix}");
        assert_eq!(omml("vec(a, b)").matches("<m:mr>").count(), 2);
        let cases = omml("cases(1 \"if\" x > 0, 0 \"else\")");
        assert!(
            cases.contains("<m:begChr m:val=\"{\"/><m:endChr m:val=\"\"/>") && cases.contains("<m:nor/>"),
            "{cases}"
        );
        assert!(cases.contains("&gt;"));
    }

    #[test]
    fn accents_styles_and_symbols() {
        assert!(omml("hat(x)").starts_with("<m:acc><m:accPr><m:chr m:val=\"\u{302}\"/>"));
        assert!(omml("overline(y)").starts_with("<m:bar><m:barPr><m:pos m:val=\"top\"/>"));
        assert!(omml("bold(u)").contains("<m:sty m:val=\"bi\"/>"));
        assert!(omml("upright(d)").contains("<m:sty m:val=\"p\"/>"));
        assert!(omml("bb(R)").contains("<m:scr m:val=\"double-struck\"/>"));
        assert!(omml("cal(L)").contains("<m:scr m:val=\"script\"/>"));
        assert_eq!(omml("alpha <= beta"), format!("{}{}{}", run("α"), run("≤"), run("β")));
        assert!(omml("underbrace(a + b, \"sum\")").starts_with("<m:limLow><m:e><m:groupChr>"));
        assert!(omml("x'").contains("′"));
    }

    #[test]
    fn several_lines_are_an_array_with_its_alignment() {
        let lines = omml("a &= b \\ &= c");
        assert!(lines.starts_with("<m:eqArr><m:e>") && lines.matches("<m:e>").count() == 2, "{lines}");
        assert_eq!(lines.matches("&amp;").count(), 2);
    }

    #[test]
    fn notations_are_expanded() {
        let lookup = |name: &str| match name {
            "velocity" => Some(Definition { arguments: 0, source: "bold(u)".into(), style: None }),
            "dd" => Some(Definition { arguments: 2, source: "(dif #1)/(dif #2)".into(), style: None }),
            _ => None,
        };
        let out = to_omml("velocity + dd(f, x)", &lookup).unwrap();
        assert!(out.contains("<m:sty m:val=\"bi\"/>"), "{out}");
        assert!(out.contains("<m:f><m:num>") && out.contains(&run("f")) && out.contains(&run("x")), "{out}");
        assert!(!out.contains('\u{e000}') && !out.contains("#1"), "{out}");
    }
}
