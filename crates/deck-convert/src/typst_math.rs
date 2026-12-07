//! Typst maths to LaTeX maths, for the LaTeX export of written documents.
//!
//! A formula is parsed with Typst's own parser of math mode, and its syntax
//! tree is written again in LaTeX, for `amsmath`, `amssymb` and `bm`:
//!
//! - the symbols (`alpha`, `arrow.r`, `lt.eq`, the shorthands `<=`, `->`,
//!   the Unicode characters) are those of Typst's list, found by their
//!   character: every spelling Typst accepts gives the same LaTeX command;
//! - the attachments, fractions and roots drop their grouping parentheses
//!   exactly as Typst does, since the parser marks them;
//! - the functions of Typst's `math` module become the LaTeX commands or
//!   environments (`mat` a `pmatrix`, `cases` a `cases`, `bold` a `\bm`…);
//! - the names the caller declares as notations become the commands of the
//!   same name: `velocity` is `\velocity`, `blq.thickness` is
//!   `\blqthickness`, and the call `re(x)` is `\re{x}`.
//!
//! A name which is neither known to Typst nor a notation is an error, as is
//! what LaTeX cannot say (embedded code, a symbol without a command).
//!
//! Delimiters: Typst scales every matched pair to its content. Here a pair
//! takes `\left` and `\right` only when its content is taller than a line:
//! when it holds a fraction, a binomial, a matrix, a vector, cases, a big
//! operator (`\sum`, `\int`…), an operator with limits (`\lim_{…}`), a
//! brace with its annotation, or a `mid`. `(a + b)` and `(x^2)` stay plain.
//! `lr(…)` always scales; `abs`, `norm`, `floor`, `ceil` and `round` follow
//! the rule.
//!
//! Lines: an alignment point is `&` and a line break is `\\`, so that a
//! formula of several lines is the content of an `aligned` or `align`
//! environment (see [`Converted`]).

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

/// The packages every converted formula may need.
pub const PACKAGES: &[&str] = &["amsmath", "amssymb", "bm"];

/// A converted formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    /// The LaTeX source, without delimiters.
    pub latex: String,
    /// Whether the formula has several lines (`\\`): it then needs an
    /// environment of several lines, `aligned` inside an equation, or
    /// `align`, `gather` or `split`.
    pub multiline: bool,
    /// Whether the formula has alignment points (`&`): it then needs an
    /// environment that aligns, `aligned`, `align` or `split`.
    pub aligned: bool,
    /// The packages the formula needs: [`PACKAGES`], and `cancel` or
    /// `mathrsfs` when it uses them.
    pub packages: Vec<&'static str>,
}

/// The LaTeX source of a formula written in Typst math syntax (what is
/// between the `$`), without delimiters. No name is a notation.
pub fn to_latex(source: &str) -> Result<String, String> {
    to_latex_with(source, &|_| false)
}

/// As [`to_latex`], with the names that are notations (`velocity`,
/// `blq.thickness`): they become the LaTeX commands of the same name, and
/// their calls take one group per argument.
pub fn to_latex_with(source: &str, is_notation: &dyn Fn(&str) -> bool) -> Result<String, String> {
    run(source, &|name| is_notation(name).then_some(Arity::Any)).map(|converted| converted.latex)
}

/// As [`to_latex_with`], with the number of arguments of each notation,
/// and what the formula needs. A notation without arguments followed by
/// parentheses keeps them (`velocity(x)` is `\velocity(x)`, as in Typst),
/// and a call with the wrong number of arguments is an error.
pub fn convert(source: &str, notation: &dyn Fn(&str) -> Option<usize>) -> Result<Converted, String> {
    run(source, &|name| notation(name).map(Arity::Exactly))
}

/// How many arguments a notation takes.
#[derive(Clone, Copy)]
enum Arity {
    /// Unknown: a call gives every argument its group.
    Any,
    Exactly(usize),
}

type Notations<'a> = &'a dyn Fn(&str) -> Option<Arity>;

/// The names of Typst math that neither Typst nor the notations know,
/// all of them (where [`convert`] stops at its first error). `None` when
/// the math does not parse.
pub(crate) fn unknown_names(source: &str, notation: &dyn Fn(&str) -> Option<usize>) -> Option<Vec<String>> {
    fn walk(node: &typst_syntax::SyntaxNode, known: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
        match node.kind() {
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => {
                let name = node.clone().into_text().to_string();
                let name = name.trim();
                if !known(name) && !out.iter().any(|n| n == name) {
                    out.push(name.to_string());
                }
            }
            SyntaxKind::Str => {}
            _ => node.children().for_each(|child| walk(child, known, out)),
        }
    }
    let root = typst_syntax::parse_math(source);
    if !root.errors().is_empty() {
        return None;
    }
    let known = |name: &str| {
        notation(name).is_some() || builtin(name).is_some() || resolve(name).is_some() || FUNCTIONS.contains(&name)
    };
    let mut out = vec![];
    walk(&root, &known, &mut out);
    Some(out)
}

fn run(source: &str, notation: Notations) -> Result<Converted, String> {
    let root = typst_syntax::parse_math(source);
    if let Some(error) = root.errors().first() {
        return Err(format!("the formula is not valid Typst: {}", error.message));
    }
    let mut converter = Converter { notation, packages: BTreeSet::new(), unknown: Vec::new() };
    let mut out = converter.group(&root)?;
    if !converter.unknown.is_empty() {
        let names = converter.unknown.join(", ");
        return Err(format!("unknown names, neither Typst's nor notations: {names}"));
    }
    if out.mid {
        // `mid` outside of delimiters: nothing to scale to.
        out.tex = out.tex.replace("\\middle", "");
    }
    let has = |kind| root.children().any(|child| child.kind() == kind);
    let mut packages = PACKAGES.to_vec();
    packages.extend(converter.packages);
    Ok(Converted {
        latex: out.tex,
        multiline: has(SyntaxKind::Linebreak),
        aligned: has(SyntaxKind::MathAlignPoint),
        packages,
    })
}

/// A piece of LaTeX being written.
#[derive(Default)]
struct Out {
    tex: String,
    /// Whether the piece is taller than a line: delimiters around it scale.
    tall: bool,
    /// Whether the piece holds a `\middle`, which needs scaled delimiters.
    mid: bool,
}

impl Out {
    /// Adds LaTeX, separated from a command it would otherwise extend
    /// (`\alpha` then `x`).
    fn push(&mut self, tex: &str) {
        if tex.starts_with(|c: char| c.is_ascii_alphabetic()) && ends_with_command(&self.tex) {
            self.tex.push(' ');
        }
        self.tex.push_str(tex);
    }

    /// Adds the space of the source, once.
    fn space(&mut self) {
        if !self.tex.is_empty() && !self.tex.ends_with([' ', '\n']) {
            self.tex.push(' ');
        }
    }

    fn append(&mut self, other: Out) {
        self.push(&other.tex);
        self.tall |= other.tall;
        self.mid |= other.mid;
    }

    fn trimmed(mut self) -> Out {
        self.tex = self.tex.trim().to_string();
        self
    }
}

/// Whether the text ends with a command made of letters (`\alpha`).
fn ends_with_command(tex: &str) -> bool {
    let letters = tex.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    letters.len() < tex.len() && letters.ends_with('\\') && !letters.ends_with("\\\\")
}

/// Whether the text is one command made of letters (`\alpha`).
fn is_command(tex: &str) -> bool {
    tex.len() > 1 && tex.starts_with('\\') && tex[1..].chars().all(|c| c.is_ascii_alphabetic())
}

/// Whether the text is one symbol, styled or not (`x`, `\alpha`, `\bm{u}`):
/// an accent on it need not be wide.
fn is_single(tex: &str) -> bool {
    let mut tex = tex;
    while let Some(open) = tex.find('{') {
        if !tex.ends_with('}') || !is_command(&tex[..open]) {
            return false;
        }
        tex = &tex[open + 1..tex.len() - 1];
    }
    tex.chars().count() == 1 || is_command(tex)
}

/// What LaTeX scales with `\left` and `\right`.
fn is_delimiter(tex: &str) -> bool {
    const DELIMITERS: &[&str] = &[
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
    DELIMITERS.contains(&tex)
}

/// The operators LaTeX draws taller than a line.
fn is_big(tex: &str) -> bool {
    tex.starts_with("\\big")
        || matches!(tex, "\\sum" | "\\prod" | "\\coprod" | "\\int" | "\\iint" | "\\iiint" | "\\iiiint" | "\\oint")
}

/// The operators whose attachments go below and above in a displayed
/// formula.
fn has_limits(tex: &str) -> bool {
    const LIMITS: &[&str] =
        &["\\lim", "\\liminf", "\\limsup", "\\max", "\\min", "\\sup", "\\inf", "\\det", "\\gcd", "\\Pr"];
    LIMITS.contains(&tex) || tex.starts_with("\\operatorname*") || tex.ends_with("\\limits")
}

/// The operators written in upright letters (`\sin`, `\operatorname{tr}`).
fn is_operator(tex: &str) -> bool {
    tex.starts_with("\\operatorname") || (is_command(tex) && !matches!(tex, "\\quad" | "\\qquad" | "\\bmod"))
}

/// A text for `\text{…}` and its kin.
fn escape_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' | '}' | '$' | '&' | '#' | '_' | '%' => {
                out.push('\\');
                out.push(c);
            }
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\~{}"),
            '\u{a0}' => out.push('~'),
            _ => out.push(c),
        }
    }
    out
}

/// The arguments of a call.
#[derive(Default)]
pub(crate) struct Arguments<'a> {
    /// The positional ones, outside of rows.
    pub(crate) positional: Vec<&'a SyntaxNode>,
    /// The rows (`a, b; c, d`), with their cells, possibly empty.
    pub(crate) rows: Vec<Vec<Option<&'a SyntaxNode>>>,
    /// The named ones, with their value.
    pub(crate) named: Vec<(String, &'a SyntaxNode)>,
}

impl<'a> Arguments<'a> {
    pub(crate) fn read(function: &str, node: &'a SyntaxNode) -> Result<Self, String> {
        let mut arguments = Arguments::default();
        for child in node.children() {
            match child.kind() {
                SyntaxKind::LeftParen
                | SyntaxKind::RightParen
                | SyntaxKind::Space
                | SyntaxKind::Comma
                | SyntaxKind::Semicolon => {}
                SyntaxKind::Array => {
                    let mut cells = vec![None];
                    for cell in child.children() {
                        match cell.kind() {
                            SyntaxKind::Space => {}
                            SyntaxKind::Comma => cells.push(None),
                            _ => *cells.last_mut().unwrap() = Some(cell),
                        }
                    }
                    if cells.len() > 1 && cells.last() == Some(&None) {
                        cells.pop();
                    }
                    arguments.rows.push(cells);
                }
                SyntaxKind::Named => {
                    let name = child.children().next().map(|name| name.text().to_string()).unwrap_or_default();
                    let value = child.children().last().unwrap_or(child);
                    arguments.named.push((name, value));
                }
                SyntaxKind::Spread => return Err(format!("{function}: a spread argument (..) cannot be converted")),
                _ => arguments.positional.push(child),
            }
        }
        Ok(arguments)
    }

    /// Refuses the named arguments that would change the result.
    fn allow(&self, function: &str, allowed: &[&str]) -> Result<(), String> {
        match self.named.iter().find(|(name, _)| !allowed.contains(&name.as_str())) {
            Some((name, _)) => Err(format!("{function}: the argument `{name}` cannot be converted")),
            None => Ok(()),
        }
    }

    /// The positional arguments, which must be `count`.
    pub(crate) fn exactly(&self, function: &str, count: usize) -> Result<&[&'a SyntaxNode], String> {
        if self.positional.len() != count || !self.rows.is_empty() {
            return Err(format!("{function} takes {count} argument(s)"));
        }
        Ok(&self.positional)
    }

    pub(crate) fn named(&self, name: &str) -> Option<&'a SyntaxNode> {
        self.named.iter().find(|(key, _)| key == name).map(|(_, value)| *value)
    }

    /// Whether a named argument is `#true`.
    fn flag(&self, name: &str) -> bool {
        self.named(name).is_some_and(|value| value.kind() == SyntaxKind::Bool && value.text() == "true")
    }
}

struct Converter<'a> {
    notation: Notations<'a>,
    /// The packages needed beyond [`PACKAGES`].
    packages: BTreeSet<&'static str>,
    /// The names found that nothing defines.
    unknown: Vec<String>,
}

impl Converter<'_> {
    /// A node as a piece of its own: a group.
    fn group(&mut self, node: &SyntaxNode) -> Result<Out, String> {
        let mut out = Out::default();
        self.node(node, &mut out)?;
        Ok(out.trimmed())
    }

    /// Several nodes joined by a separator.
    fn joined<'n>(&mut self, nodes: impl IntoIterator<Item = &'n SyntaxNode>, separator: &str) -> Result<Out, String> {
        let mut out = Out::default();
        for (index, node) in nodes.into_iter().enumerate() {
            if index > 0 {
                out.tex.push_str(separator);
            }
            let piece = self.group(node)?;
            out.append(piece);
        }
        Ok(out)
    }

    fn sequence(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        let children: Vec<&SyntaxNode> = node.children().collect();
        for (index, child) in children.iter().enumerate() {
            match child.kind() {
                SyntaxKind::Space => out.space(),
                // The parentheses Typst drops around a group.
                SyntaxKind::LeftParen | SyntaxKind::RightParen => {}
                SyntaxKind::Str => {
                    // Typst keeps the space of the source between a text
                    // and what is neither an operator nor a relation.
                    let space = |at: Option<&&SyntaxNode>| at.is_some_and(|node| node.kind() == SyntaxKind::Space);
                    let ordinary = |at: Option<&&SyntaxNode>| at.is_some_and(|node| self.is_ordinary(node));
                    let before = index > 1 && space(children.get(index - 1)) && ordinary(children.get(index - 2));
                    let after = space(children.get(index + 1)) && ordinary(children.get(index + 2));
                    out.push(&text_command(child, before, after));
                }
                _ => self.node(child, out)?,
            }
        }
        Ok(())
    }

    fn node(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        match node.kind() {
            SyntaxKind::Math => self.sequence(node, out)?,
            SyntaxKind::Space => out.space(),
            SyntaxKind::MathText | SyntaxKind::Text => {
                let text = node.text();
                if text.starts_with(|c: char| c.is_numeric()) {
                    out.push(text);
                } else {
                    for c in text.chars() {
                        self.character(c, out)?;
                    }
                }
            }
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => self.name(&node.clone().into_text(), out)?,
            SyntaxKind::MathShorthand => {
                let shorthand: ast::MathShorthand = node.cast().ok_or("a shorthand was expected")?;
                self.character(shorthand.get(), out)?;
            }
            SyntaxKind::Escape => {
                let escape: ast::Escape = node.cast().ok_or("an escape was expected")?;
                self.character(escape.get(), out)?;
            }
            SyntaxKind::Str => out.push(&text_command(node, false, false)),
            SyntaxKind::MathAlignPoint => out.push("&"),
            SyntaxKind::Linebreak => {
                out.tex.truncate(out.tex.trim_end().len());
                out.tex.push_str(" \\\\\n");
            }
            SyntaxKind::MathPrimes => {
                if out.tex.is_empty() {
                    out.tex.push_str("{}");
                }
                out.tex.push_str(&"'".repeat(node.children().count()));
            }
            SyntaxKind::MathDelimited => self.delimited(node, out)?,
            SyntaxKind::MathAttach => self.attach(node, out)?,
            SyntaxKind::MathFrac => {
                let frac: ast::MathFrac = node.cast().ok_or("a fraction was expected")?;
                let num = self.group(frac.num().to_untyped())?;
                let denom = self.group(frac.denom().to_untyped())?;
                out.push(&format!("\\frac{{{}}}{{{}}}", num.tex, denom.tex));
                out.tall = true;
                out.mid |= num.mid | denom.mid;
            }
            SyntaxKind::MathRoot => {
                let root: ast::MathRoot = node.cast().ok_or("a root was expected")?;
                let radicand = self.group(root.radicand().to_untyped())?;
                match root.index() {
                    Some(index) => out.push(&format!("\\sqrt[{index}]{{{}}}", radicand.tex)),
                    None => out.push(&format!("\\sqrt{{{}}}", radicand.tex)),
                }
                out.tall |= radicand.tall;
            }
            SyntaxKind::FuncCall => self.call(node, out)?,
            SyntaxKind::Hash => return Err("embedded code (#…) cannot be converted to LaTeX".into()),
            SyntaxKind::LeftParen | SyntaxKind::RightParen => {}
            kind => return Err(format!("{} cannot be converted to LaTeX", kind.name())),
        }
        Ok(())
    }

    /// A character of the formula: itself, or the command of its symbol.
    fn character(&mut self, c: char, out: &mut Out) -> Result<(), String> {
        let mut buffer = [0; 4];
        match c {
            '{' | '}' | '%' | '#' | '$' | '&' | '_' => out.push(&format!("\\{c}")),
            '\\' => out.push("\\backslash"),
            '~' => out.push("\\sim"),
            '^' | '"' | '`' => return Err(format!("the character {c} has no LaTeX equivalent in maths")),
            c if c.is_ascii_graphic() => out.push(c.encode_utf8(&mut buffer)),
            c => match symbols().get(&*c.encode_utf8(&mut buffer)) {
                Some(tex) => self.symbol(tex, out),
                None => return Err(format!("the character {c} has no LaTeX equivalent")),
            },
        }
        Ok(())
    }

    fn symbol(&mut self, tex: &str, out: &mut Out) {
        out.push(tex);
        out.tall |= is_big(tex);
    }

    /// A name alone: a notation, or one of Typst's.
    fn name(&mut self, name: &str, out: &mut Out) -> Result<(), String> {
        match (self.notation)(name) {
            Some(Arity::Exactly(count)) if count > 0 => {
                return Err(format!("the notation {name} takes {count} argument(s)"));
            }
            Some(_) => {
                out.push(&notation_command(name));
                return Ok(());
            }
            None => {}
        }
        if let Some(tex) = builtin(name) {
            if name == "dif" || name == "Dif" {
                // The thin space Typst puts before a differential, unless
                // it starts the group or follows an operator.
                let before = out.tex.trim_end();
                let operators = ["\\cdot", "\\times", "\\\\", "\\,"];
                if !before.is_empty()
                    && !before.ends_with(['(', '[', '{', '&', '=', '+', '-', '/', ','])
                    && !operators.iter().any(|operator| before.ends_with(operator))
                {
                    out.tex.truncate(before.len());
                    out.tex.push_str(" \\,");
                }
            }
            self.symbol(tex, out);
        } else if let Some(value) = resolve(name) {
            match symbols().get(value) {
                Some(tex) => self.symbol(tex, out),
                None => return Err(format!("the symbol {name} ({value}) has no LaTeX equivalent")),
            }
        } else if FUNCTIONS.contains(&name) {
            return Err(format!("{name} is a function: it needs its arguments"));
        } else {
            self.unknown(name);
            out.push(&notation_command(name));
        }
        Ok(())
    }

    fn unknown(&mut self, name: &str) {
        if !self.unknown.iter().any(|known| known == name) {
            self.unknown.push(name.to_string());
        }
    }

    /// Whether the node is a notation, alone or called.
    fn is_notation(&self, node: &SyntaxNode) -> bool {
        let name = match node.kind() {
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => node.clone().into_text(),
            SyntaxKind::FuncCall => node.children().next().map(|callee| callee.clone().into_text()).unwrap_or_default(),
            _ => return false,
        };
        (self.notation)(&name).is_some()
    }

    /// Opening and closing delimiters around a body, scaled when the body
    /// is tall (or when `scale` says so) and LaTeX can scale them.
    fn fence(&mut self, open: &str, mut body: Out, close: &str, scale: bool, out: &mut Out) {
        if (scale || body.tall || body.mid) && is_delimiter(open) && is_delimiter(close) {
            let inside = if body.tex.is_empty() { " ".to_string() } else { format!(" {} ", body.tex) };
            out.push(&format!("\\left{open}{inside}\\right{close}"));
        } else {
            if body.mid {
                body.tex = body.tex.replace("\\middle", "");
            }
            out.push(open);
            out.push(&body.tex);
            if is_command(close) && !body.tex.is_empty() {
                out.space();
            }
            out.push(close);
        }
        out.tall |= body.tall;
    }

    fn delimited(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        let children: Vec<&SyntaxNode> = node.children().filter(|child| child.kind() != SyntaxKind::Space).collect();
        let [open, body @ .., close] = children.as_slice() else {
            return Err("delimiters without content".into());
        };
        let open = self.group(open)?;
        let close = self.group(close)?;
        let body = self.joined(body.iter().copied(), " ")?;
        self.fence(&open.tex, body, &close.tex, false, out);
        Ok(())
    }

    fn attach(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        let attach: ast::MathAttach = node.cast().ok_or("an attachment was expected")?;
        let base_node = attach.base().to_untyped();
        // The primes the parser leaves after the scripts, at the end of a
        // formula (`x_0'`), count as well.
        let primes: usize = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::MathPrimes)
            .map(|primes| primes.children().count())
            .sum();
        let (bottom, top) = (attach.bottom(), attach.top());
        if primes == 0 && bottom.is_none() && top.is_none() {
            return self.node(base_node, out);
        }

        let mut base = match self.placement(base_node)? {
            Some(base) => base,
            None => {
                let mut base = self.group(base_node)?;
                // A notation may bring its own attachments.
                if base_node.kind() == SyntaxKind::MathAttach || self.is_notation(base_node) {
                    base.tex = format!("{{{}}}", base.tex);
                }
                base
            }
        };
        if base.tex.is_empty() {
            base.tex.push_str("{}");
        }
        let limits = has_limits(&base.tex);

        // LaTeX refuses `f'^2`: the primes then join the superscript.
        let mut raised = String::new();
        if top.is_none() {
            base.tex.push_str(&"'".repeat(primes));
        } else {
            raised = "\\prime".repeat(primes);
        }
        if let Some(bottom) = bottom {
            let script = self.group(bottom.to_untyped())?;
            base.tex.push('_');
            base.tex.push_str(&self.script(bottom.to_untyped(), &script.tex));
            base.tall |= script.tall;
        }
        if let Some(top) = top {
            let script = self.group(top.to_untyped())?;
            base.tex.push('^');
            if raised.is_empty() {
                base.tex.push_str(&self.script(top.to_untyped(), &script.tex));
            } else {
                base.tex.push_str(&format!("{{{raised} {}}}", script.tex));
            }
            base.tall |= script.tall;
        }
        base.tall |= limits;
        out.append(base);
        Ok(())
    }

    /// The base of an attachment when it is `limits(…)` or `scripts(…)`.
    fn placement(&mut self, base: &SyntaxNode) -> Result<Option<Out>, String> {
        if base.kind() != SyntaxKind::FuncCall || self.is_notation(base) {
            return Ok(None);
        }
        let mut children = base.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else { return Ok(None) };
        let name = callee.clone().into_text();
        if name != "limits" && name != "scripts" {
            return Ok(None);
        }
        let arguments = Arguments::read(&name, arguments)?;
        arguments.allow(&name, &["inline"])?;
        let mut body = self.group(arguments.exactly(&name, 1)?[0])?;
        body.tex = match (name.as_str(), is_command(&body.tex)) {
            ("limits", true) => format!("{}\\limits", body.tex),
            ("limits", false) => format!("\\mathop{{{}}}\\limits", body.tex),
            (_, true) => format!("{}\\nolimits", body.tex),
            (_, false) => format!("{{{}}}", body.tex),
        };
        Ok(Some(body))
    }

    /// Whether the node is ordinary for the spacing: a letter, a number,
    /// a text, or what is built from them, and not an operator, a relation
    /// or a punctuation.
    fn is_ordinary(&self, node: &SyntaxNode) -> bool {
        match node.kind() {
            SyntaxKind::MathText => node.text().starts_with(|c: char| c.is_alphanumeric()),
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => {
                let name = node.clone().into_text();
                (self.notation)(&name).is_some()
                    || builtin(&name)
                        .is_some_and(|tex| tex.starts_with(|c: char| c.is_ascii_alphabetic()) || is_operator(tex))
                    || resolve(&name).is_some_and(|value| value.chars().all(char::is_alphabetic))
            }
            SyntaxKind::Str
            | SyntaxKind::Math
            | SyntaxKind::MathAttach
            | SyntaxKind::MathFrac
            | SyntaxKind::MathRoot
            | SyntaxKind::MathDelimited
            | SyntaxKind::FuncCall => true,
            _ => false,
        }
    }

    /// A subscript or superscript, in braces unless it is one token.
    fn script(&self, node: &SyntaxNode, tex: &str) -> String {
        let mut chars = tex.chars();
        let one = matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_alphanumeric());
        // A notation may be more than one token.
        let notation = self.is_notation(sole(node));
        if one || (is_command(tex) && !notation) {
            tex.to_string()
        } else {
            format!("{{{tex}}}")
        }
    }

    fn call(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        let mut children = node.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else {
            return Err("a call without arguments".into());
        };
        let name = callee.clone().into_text().to_string();
        let name = name.as_str();
        let arguments = Arguments::read(name, arguments)?;

        if let Some(arity) = (self.notation)(name) {
            arguments.allow(name, &[])?;
            match arity {
                Arity::Exactly(0) => {
                    out.push(&notation_command(name));
                    return self.parenthesized(name, &arguments, out);
                }
                Arity::Exactly(count) if count != arguments.positional.len() || !arguments.rows.is_empty() => {
                    return Err(format!("the notation {name} takes {count} argument(s)"));
                }
                _ => {}
            }
            let mut tex = notation_command(name);
            for argument in &arguments.positional {
                let argument = self.group(argument)?;
                tex.push_str(&format!("{{{}}}", argument.tex));
                out.tall |= argument.tall;
            }
            out.push(&tex);
            return Ok(());
        }

        // One argument in a command: `\sqrt{…}`.
        let wrap = |converter: &mut Self, command: &str, allowed: &[&str]| -> Result<Out, String> {
            arguments.allow(name, allowed)?;
            let mut body = converter.group(arguments.exactly(name, 1)?[0])?;
            body.tex = format!("{command}{{{}}}", body.tex);
            Ok(body)
        };

        match name {
            "frac" | "binom" => {
                arguments.allow(name, &["style"])?;
                let (upper, lower) = match arguments.positional.as_slice() {
                    [upper, lower @ ..] if !lower.is_empty() && (name == "binom" || lower.len() == 1) => (upper, lower),
                    _ => return Err(format!("{name} takes 2 arguments")),
                };
                let upper = self.group(upper)?;
                let lower = self.joined(lower.iter().copied(), ", ")?;
                out.push(&format!("\\{name}{{{}}}{{{}}}", upper.tex, lower.tex));
                out.tall = true;
            }
            "sqrt" => out.append(wrap(self, "\\sqrt", &[])?),
            "root" => {
                arguments.allow(name, &[])?;
                let [index, radicand] = arguments.exactly(name, 2)? else { unreachable!() };
                let (index, radicand) = (self.group(index)?, self.group(radicand)?);
                out.push(&format!("\\sqrt[{}]{{{}}}", index.tex, radicand.tex));
                out.tall |= radicand.tall;
            }
            "abs" | "norm" | "floor" | "ceil" | "round" => {
                arguments.allow(name, &["size"])?;
                let body = self.group(arguments.exactly(name, 1)?[0])?;
                let (open, close) = match name {
                    "abs" => ("|", "|"),
                    "norm" => ("\\|", "\\|"),
                    "floor" => ("\\lfloor", "\\rfloor"),
                    "ceil" => ("\\lceil", "\\rceil"),
                    _ => ("\\lfloor", "\\rceil"),
                };
                self.fence(open, body, close, false, out);
            }
            "lr" => {
                arguments.allow(name, &["size"])?;
                self.lr(&arguments, out)?;
            }
            "mid" => {
                arguments.allow(name, &[])?;
                let body = self.group(arguments.exactly(name, 1)?[0])?;
                if is_delimiter(&body.tex) {
                    out.push(&format!("\\middle{}", body.tex));
                    out.mid = true;
                } else {
                    out.append(body);
                }
            }
            "mat" | "vec" | "cases" => self.table(name, &arguments, out)?,
            "op" => {
                arguments.allow(name, &["limits"])?;
                let body = arguments.exactly(name, 1)?[0];
                let text = match body.cast::<ast::Str>() {
                    Some(text) => escape_text(&text.get()).replace(' ', "\\,"),
                    None => self.group(body)?.tex,
                };
                let star = if arguments.flag("limits") { "*" } else { "" };
                out.push(&format!("\\operatorname{star}{{{text}}}"));
            }
            "limits" | "scripts" | "stretch" => {
                // Without attachments, nothing to place.
                arguments.allow(name, &["inline", "size"])?;
                let body = self.group(arguments.exactly(name, 1)?[0])?;
                out.append(body);
            }
            "bold" | "upright" | "italic" | "sans" | "mono" | "cal" | "bb" | "frak" | "scr" | "serif" => {
                arguments.allow(name, &[])?;
                let body = arguments.exactly(name, 1)?[0];
                let text = match name {
                    "bold" => Some("\\textbf"),
                    "upright" => Some("\\textup"),
                    "italic" => Some("\\textit"),
                    "sans" => Some("\\textsf"),
                    "mono" => Some("\\texttt"),
                    _ => None,
                };
                if let (Some(command), Some(text)) = (text, body.cast::<ast::Str>()) {
                    out.push(&format!("{command}{{{}}}", escape_text(&text.get())));
                    return Ok(());
                }
                let command = match name {
                    "bold" => "\\bm",
                    "upright" => "\\mathrm",
                    "italic" => "\\mathit",
                    "sans" => "\\mathsf",
                    "mono" => "\\mathtt",
                    "cal" => "\\mathcal",
                    "bb" => "\\mathbb",
                    "frak" => "\\mathfrak",
                    "scr" => {
                        self.packages.insert("mathrsfs");
                        "\\mathscr"
                    }
                    _ => "",
                };
                let mut body = self.group(body)?;
                if !command.is_empty() {
                    body.tex = format!("{command}{{{}}}", body.tex);
                }
                out.append(body);
            }
            "display" | "inline" | "script" | "sscript" => {
                let style = match name {
                    "display" => "\\displaystyle",
                    "inline" => "\\textstyle",
                    "script" => "\\scriptstyle",
                    _ => "\\scriptscriptstyle",
                };
                arguments.allow(name, &["cramped"])?;
                let mut body = self.group(arguments.exactly(name, 1)?[0])?;
                body.tex = format!("{{{style} {}}}", body.tex);
                out.append(body);
            }
            "underline" => out.append(wrap(self, "\\underline", &[])?),
            "overline" => out.append(wrap(self, "\\overline", &[])?),
            "underbrace" | "overbrace" => {
                arguments.allow(name, &[])?;
                let (body, annotation) = match arguments.positional.as_slice() {
                    [body] => (body, None),
                    [body, annotation] => (body, Some(annotation)),
                    _ => return Err(format!("{name} takes 1 or 2 arguments")),
                };
                let mut brace = self.group(body)?;
                brace.tex = format!("\\{name}{{{}}}", brace.tex);
                if let Some(annotation) = annotation {
                    let annotation = self.group(annotation)?;
                    let side = if name == "underbrace" { '_' } else { '^' };
                    brace.tex.push_str(&format!("{side}{{{}}}", annotation.tex));
                    brace.tall = true;
                }
                out.append(brace);
            }
            "cancel" => {
                self.packages.insert("cancel");
                let command = if arguments.flag("cross") {
                    "\\xcancel"
                } else if arguments.flag("inverted") {
                    "\\bcancel"
                } else {
                    "\\cancel"
                };
                out.append(wrap(self, command, &["length", "inverted", "cross", "angle", "stroke"])?);
            }
            "accent" => {
                arguments.allow(name, &["size", "dotless"])?;
                let [base, accent] = arguments.exactly(name, 2)? else { unreachable!() };
                let value = match accent.cast::<ast::Str>() {
                    Some(text) => text.get().to_string(),
                    None => resolve(&(*accent).clone().into_text()).unwrap_or_default().to_string(),
                };
                let Some(commands) = accent_commands(&value) else {
                    return Err(format!("the accent {} has no LaTeX equivalent", (*accent).clone().into_text()));
                };
                self.accent(commands, base, out)?;
            }
            "class" => {
                arguments.allow(name, &[])?;
                let [class, body] = arguments.exactly(name, 2)? else { unreachable!() };
                let class = class.cast::<ast::Str>().map(|class| class.get().to_string()).unwrap_or_default();
                let command = match class.as_str() {
                    "normal" | "unary" | "fence" | "special" | "alphabetic" => "\\mathord",
                    "punctuation" => "\\mathpunct",
                    "opening" => "\\mathopen",
                    "closing" => "\\mathclose",
                    "large" => "\\mathop",
                    "relation" => "\\mathrel",
                    "binary" | "vary" => "\\mathbin",
                    _ => return Err(format!("class: the class \"{class}\" is unknown")),
                };
                let mut body = self.group(body)?;
                body.tex = format!("{command}{{{}}}", body.tex);
                out.append(body);
            }
            "attach" => {
                arguments.allow(name, &["t", "b", "tl", "bl", "tr", "br"])?;
                let mut base = self.group(arguments.exactly(name, 1)?[0])?;
                let side = |converter: &mut Self, keys: [&str; 2]| -> Result<Option<String>, String> {
                    let second = if keys[0] == keys[1] { None } else { arguments.named(keys[1]) };
                    match (arguments.named(keys[0]), second) {
                        (Some(_), Some(_)) => {
                            Err(format!("attach: `{}` and `{}` cannot both be converted", keys[0], keys[1]))
                        }
                        (Some(value), None) | (None, Some(value)) => Ok(Some(converter.group(value)?.tex)),
                        (None, None) => Ok(None),
                    }
                };
                let (bottom, top) = (side(self, ["b", "br"])?, side(self, ["t", "tr"])?);
                let (before_bottom, before_top) = (side(self, ["bl", "bl"])?, side(self, ["tl", "tl"])?);
                let scripts = |bottom: Option<String>, top: Option<String>| {
                    let bottom = bottom.map(|tex| format!("_{{{tex}}}")).unwrap_or_default();
                    let top = top.map(|tex| format!("^{{{tex}}}")).unwrap_or_default();
                    bottom + &top
                };
                let before = scripts(before_bottom, before_top);
                let prefix = if before.is_empty() { String::new() } else { format!("{{}}{before}") };
                base.tex = format!("{prefix}{}{}", base.tex, scripts(bottom, top));
                out.append(base);
            }
            "underbracket" | "overbracket" | "underparen" | "overparen" | "undershell" | "overshell" => {
                return Err(format!("{name} has no LaTeX equivalent in amsmath"));
            }
            _ => {
                if let Some(commands) = resolve(name).and_then(accent_commands) {
                    arguments.allow(name, &["size", "dotless"])?;
                    let base = arguments.exactly(name, 1)?[0];
                    return self.accent(commands, base, out);
                }
                // What is not a function is followed by its parentheses,
                // as in Typst: `sin(x)`, `Gamma(z)`.
                self.name(name, out)?;
                self.parenthesized(name, &arguments, out)?;
            }
        }
        Ok(())
    }

    /// The arguments of what is not a function, in parentheses.
    fn parenthesized(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), String> {
        arguments.allow(name, &[])?;
        let mut body = Out::default();
        for (index, row) in arguments.rows.iter().enumerate() {
            if index > 0 {
                body.tex.push_str("; ");
            }
            let row = self.joined(row.iter().flatten().copied(), ", ")?;
            body.append(row);
        }
        if !arguments.positional.is_empty() {
            if !arguments.rows.is_empty() {
                body.tex.push_str("; ");
            }
            let rest = self.joined(arguments.positional.iter().copied(), ", ")?;
            body.append(rest);
        }
        self.fence("(", body, ")", false, out);
        Ok(())
    }

    /// An accent, wide when its base is more than one symbol.
    fn accent(&mut self, (narrow, wide): (&str, &str), base: &SyntaxNode, out: &mut Out) -> Result<(), String> {
        let mut base = self.group(base)?;
        let command = if is_single(&base.tex) { narrow } else { wide };
        base.tex = format!("{command}{{{}}}", base.tex);
        out.append(base);
        Ok(())
    }

    /// `lr(…)`: the delimiters at both ends of the body scale.
    fn lr(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), String> {
        if !arguments.rows.is_empty() {
            return Err("lr takes 1 argument".into());
        }
        // A matched pair is one node; other delimiters are the first and
        // last of a sequence.
        let pieces: Vec<&SyntaxNode> = match arguments.positional.as_slice() {
            [body] if matches!(body.kind(), SyntaxKind::Math | SyntaxKind::MathDelimited) => {
                body.children().filter(|child| child.kind() != SyntaxKind::Space).collect()
            }
            _ => Vec::new(),
        };
        if let [open, body @ .., close] = pieces.as_slice() {
            let (open, close) = (self.group(open)?, self.group(close)?);
            if is_delimiter(&open.tex) && is_delimiter(&close.tex) {
                let body = self.joined(body.iter().copied(), " ")?;
                self.fence(&open.tex, body, &close.tex, true, out);
                return Ok(());
            }
        }
        let mut body = self.joined(arguments.positional.iter().copied(), ", ")?;
        if body.mid {
            body.tex = body.tex.replace("\\middle", "");
            body.mid = false;
        }
        out.append(body);
        Ok(())
    }

    /// `mat`, `vec` and `cases`: the environments of amsmath.
    fn table(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), String> {
        let rows: Vec<Vec<Option<&SyntaxNode>>> = match name {
            "mat" if arguments.rows.is_empty() => vec![arguments.positional.iter().map(|cell| Some(*cell)).collect()],
            "mat" => {
                let mut rows = arguments.rows.clone();
                if !arguments.positional.is_empty() {
                    rows.push(arguments.positional.iter().map(|cell| Some(*cell)).collect());
                }
                rows
            }
            _ if !arguments.rows.is_empty() => return Err(format!("{name} takes no rows (;)")),
            _ => arguments.positional.iter().map(|cell| vec![Some(*cell)]).collect(),
        };
        let environment = if name == "cases" {
            arguments.allow(name, &["gap"])?;
            "cases".to_string()
        } else {
            arguments.allow(name, &["delim", "gap", "row-gap", "column-gap", "align"])?;
            let delimiter = match arguments.named("delim") {
                None => "(".to_string(),
                Some(value) if value.kind() == SyntaxKind::None => String::new(),
                Some(value) => match value.cast::<ast::Str>() {
                    Some(text) => text.get().to_string(),
                    None => self.group(value)?.tex,
                },
            };
            let letter = match delimiter.as_str() {
                "" => "",
                "(" => "p",
                "[" => "b",
                "{" | "\\{" => "B",
                "|" => "v",
                "||" | "‖" | "\\|" => "V",
                other => return Err(format!("{name}: the delimiter {other} cannot be converted")),
            };
            format!("{letter}matrix")
        };
        let mut lines = Vec::new();
        for row in rows {
            let mut cells = Vec::new();
            for cell in row {
                cells.push(match cell {
                    Some(cell) => self.group(cell)?.tex,
                    None => String::new(),
                });
            }
            lines.push(cells.join(" & "));
        }
        out.push(&format!("\\begin{{{environment}}} {} \\end{{{environment}}}", lines.join(" \\\\ ")));
        out.tall = true;
        Ok(())
    }
}

/// The only content of a group, through the parentheses Typst drops.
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

/// A string of the formula as a `\text{…}`, with the spaces of the source
/// Typst would keep around it.
fn text_command(node: &SyntaxNode, before: bool, after: bool) -> String {
    let text = node.cast::<ast::Str>().map(|text| text.get().to_string()).unwrap_or_default();
    let before = if before && !text.starts_with(' ') { " " } else { "" };
    let after = if after && !text.ends_with(' ') { " " } else { "" };
    format!("\\text{{{before}{}{after}}}", escape_text(&text))
}

/// The LaTeX command of a notation: its name in one word, the prefix
/// joined (`\blqthickness` for `blq.thickness`).
fn notation_command(name: &str) -> String {
    format!("\\{}", name.replace('.', ""))
}

/// The character of a symbol of Typst (`alpha.alt`, `arrow.r.long`), with
/// its modifiers in any order.
pub(crate) fn resolve(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("sym.").unwrap_or(name);
    let (base, modifiers) = name.split_once('.').unwrap_or((name, ""));
    let codex::Def::Symbol(symbol) = codex::SYM.get(base)?.def else { return None };
    let modifiers = if modifiers.is_empty() || modifiers.split('.').any(str::is_empty) {
        codex::ModifierSet::default()
    } else {
        codex::ModifierSet::from_raw_dotted(modifiers)
    };
    symbol.get(modifiers).map(|(value, _)| plain(value))
}

/// A symbol without its variation selector.
fn plain(value: &str) -> &str {
    value.trim_end_matches(['\u{fe0e}', '\u{fe0f}'])
}

/// The LaTeX of the symbols of Typst, by their character.
fn symbols() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for (name, tex) in SYMBOLS {
            if let Some(value) = resolve(name) {
                map.entry(value).or_insert(*tex);
            }
        }
        // The shorthands `-`, `*` and `...` and the typographic dashes.
        map.insert("\u{2212}", "-");
        map.insert("\u{2217}", "*");
        map
    })
}

/// The names of Typst's `math` module that are not symbols: operators,
/// spaces and differentials.
fn builtin(name: &str) -> Option<&'static str> {
    Some(match name {
        "thin" => "\\,",
        "med" => "\\:",
        "thick" => "\\;",
        "quad" => "\\quad",
        "wide" => "\\qquad",
        "dif" => "\\mathrm{d}",
        "Dif" => "\\mathrm{D}",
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

/// The functions of Typst's `math` module, which mean nothing alone.
const FUNCTIONS: &[&str] = &[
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

/// The LaTeX accents of a symbol called as a function (`hat(x)`,
/// `arrow(x)`): on one symbol, and on more.
fn accent_commands(value: &str) -> Option<(&'static str, &'static str)> {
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

/// The symbols of Typst and their LaTeX, for amsmath and amssymb. When
/// several names share a character, the first gives its LaTeX.
const SYMBOLS: &[(&str, &str)] = &[
    // Greek. Typst's `epsilon` and `phi` are LaTeX's variants, and the
    // other way round.
    ("alpha", "\\alpha"),
    ("beta", "\\beta"),
    ("gamma", "\\gamma"),
    ("delta", "\\delta"),
    ("epsilon", "\\varepsilon"),
    ("epsilon.alt", "\\epsilon"),
    ("epsilon.alt.rev", "\\backepsilon"),
    ("zeta", "\\zeta"),
    ("eta", "\\eta"),
    ("theta", "\\theta"),
    ("theta.alt", "\\vartheta"),
    ("iota", "\\iota"),
    ("kappa", "\\kappa"),
    ("kappa.alt", "\\varkappa"),
    ("lambda", "\\lambda"),
    ("mu", "\\mu"),
    ("nu", "\\nu"),
    ("xi", "\\xi"),
    ("omicron", "o"),
    ("pi", "\\pi"),
    ("pi.alt", "\\varpi"),
    ("rho", "\\rho"),
    ("rho.alt", "\\varrho"),
    ("sigma", "\\sigma"),
    ("sigma.alt", "\\varsigma"),
    ("tau", "\\tau"),
    ("upsilon", "\\upsilon"),
    ("phi", "\\varphi"),
    ("phi.alt", "\\phi"),
    ("chi", "\\chi"),
    ("psi", "\\psi"),
    ("omega", "\\omega"),
    ("digamma", "\\digamma"),
    ("Alpha", "\\mathrm{A}"),
    ("Beta", "\\mathrm{B}"),
    ("Gamma", "\\Gamma"),
    ("Delta", "\\Delta"),
    ("Epsilon", "\\mathrm{E}"),
    ("Zeta", "\\mathrm{Z}"),
    ("Eta", "\\mathrm{H}"),
    ("Theta", "\\Theta"),
    ("Iota", "\\mathrm{I}"),
    ("Kappa", "\\mathrm{K}"),
    ("Lambda", "\\Lambda"),
    ("Mu", "\\mathrm{M}"),
    ("Nu", "\\mathrm{N}"),
    ("Xi", "\\Xi"),
    ("Omicron", "\\mathrm{O}"),
    ("Pi", "\\Pi"),
    ("Rho", "\\mathrm{P}"),
    ("Sigma", "\\Sigma"),
    ("Tau", "\\mathrm{T}"),
    ("Upsilon", "\\Upsilon"),
    ("Phi", "\\Phi"),
    ("Chi", "\\mathrm{X}"),
    ("Psi", "\\Psi"),
    ("Omega", "\\Omega"),
    ("Omega.inv", "\\mho"),
    // Letters.
    ("aleph", "\\aleph"),
    ("beth", "\\beth"),
    ("gimel", "\\gimel"),
    ("daleth", "\\daleth"),
    ("ell", "\\ell"),
    ("planck", "\\hbar"),
    ("planck.reduce", "\\hbar"),
    ("Re", "\\Re"),
    ("Im", "\\Im"),
    ("dotless.i", "\\imath"),
    ("dotless.j", "\\jmath"),
    ("angstrom", "\\mathring{\\mathrm{A}}"),
    ("AA", "\\mathbb{A}"),
    ("BB", "\\mathbb{B}"),
    ("CC", "\\mathbb{C}"),
    ("DD", "\\mathbb{D}"),
    ("EE", "\\mathbb{E}"),
    ("FF", "\\mathbb{F}"),
    ("GG", "\\mathbb{G}"),
    ("HH", "\\mathbb{H}"),
    ("II", "\\mathbb{I}"),
    ("JJ", "\\mathbb{J}"),
    ("KK", "\\mathbb{K}"),
    ("LL", "\\mathbb{L}"),
    ("MM", "\\mathbb{M}"),
    ("NN", "\\mathbb{N}"),
    ("OO", "\\mathbb{O}"),
    ("PP", "\\mathbb{P}"),
    ("QQ", "\\mathbb{Q}"),
    ("RR", "\\mathbb{R}"),
    ("SS", "\\mathbb{S}"),
    ("TT", "\\mathbb{T}"),
    ("UU", "\\mathbb{U}"),
    ("VV", "\\mathbb{V}"),
    ("WW", "\\mathbb{W}"),
    ("XX", "\\mathbb{X}"),
    ("YY", "\\mathbb{Y}"),
    ("ZZ", "\\mathbb{Z}"),
    // Operations.
    ("plus", "+"),
    ("plus.minus", "\\pm"),
    ("minus", "-"),
    ("minus.plus", "\\mp"),
    ("times", "\\times"),
    ("div", "\\div"),
    ("dot.op", "\\cdot"),
    ("dot.c", "\\cdot"),
    ("dot.basic", "."),
    ("ast.op", "*"),
    ("ast.basic", "*"),
    ("convolve", "*"),
    ("star.op", "\\star"),
    ("compose", "\\circ"),
    ("circle.stroked.tiny", "\\circ"),
    ("bullet", "\\bullet"),
    ("bullet.op", "\\bullet"),
    ("circle.filled.small", "\\bullet"),
    ("plus.o", "\\oplus"),
    ("minus.o", "\\ominus"),
    ("times.o", "\\otimes"),
    ("dot.o", "\\odot"),
    ("slash.o", "\\oslash"),
    ("ast.op.o", "\\circledast"),
    ("compose.o", "\\circledcirc"),
    ("dash.o", "\\circleddash"),
    ("plus.o.big", "\\bigoplus"),
    ("times.o.big", "\\bigotimes"),
    ("dot.o.big", "\\bigodot"),
    ("plus.square", "\\boxplus"),
    ("minus.square", "\\boxminus"),
    ("times.square", "\\boxtimes"),
    ("dot.square", "\\boxdot"),
    ("times.l", "\\ltimes"),
    ("times.r", "\\rtimes"),
    ("times.three.l", "\\leftthreetimes"),
    ("times.three.r", "\\rightthreetimes"),
    ("times.div", "\\divideontimes"),
    ("plus.dot", "\\dotplus"),
    ("union", "\\cup"),
    ("inter", "\\cap"),
    ("union.big", "\\bigcup"),
    ("inter.big", "\\bigcap"),
    ("union.sq", "\\sqcup"),
    ("inter.sq", "\\sqcap"),
    ("union.sq.big", "\\bigsqcup"),
    ("union.plus", "\\uplus"),
    ("union.plus.big", "\\biguplus"),
    ("union.double", "\\Cup"),
    ("inter.double", "\\Cap"),
    ("and", "\\wedge"),
    ("or", "\\vee"),
    ("and.big", "\\bigwedge"),
    ("or.big", "\\bigvee"),
    ("and.curly", "\\curlywedge"),
    ("or.curly", "\\curlyvee"),
    ("xor", "\\oplus"),
    ("not", "\\neg"),
    ("without", "\\setminus"),
    ("backslash", "\\backslash"),
    ("slash", "/"),
    ("wreath", "\\wr"),
    ("dagger", "\\dagger"),
    ("dagger.double", "\\ddagger"),
    ("sum", "\\sum"),
    ("product", "\\prod"),
    ("product.co", "\\coprod"),
    ("integral", "\\int"),
    ("integral.double", "\\iint"),
    ("integral.triple", "\\iiint"),
    ("integral.quad", "\\iiiint"),
    ("integral.cont", "\\oint"),
    // Relations.
    ("eq", "="),
    ("eq.not", "\\neq"),
    ("eq.triple", "\\equiv"),
    ("equiv", "\\equiv"),
    ("equiv.not", "\\not\\equiv"),
    ("eq.def", "\\stackrel{\\mathrm{def}}{=}"),
    ("eq.delta", "\\triangleq"),
    ("eq.quest", "\\stackrel{?}{=}"),
    ("eq.dots", "\\doteqdot"),
    ("eq.dots.down", "\\fallingdotseq"),
    ("eq.dots.up", "\\risingdotseq"),
    ("eq.o", "\\circeq"),
    ("eq.colon", "=:"),
    ("colon.eq", ":="),
    ("colon.double.eq", "::="),
    ("colon.double", "::"),
    ("lt", "<"),
    ("gt", ">"),
    ("lt.eq", "\\leq"),
    ("gt.eq", "\\geq"),
    ("lt.eq.slant", "\\leqslant"),
    ("gt.eq.slant", "\\geqslant"),
    ("lt.equiv", "\\leqq"),
    ("gt.equiv", "\\geqq"),
    ("lt.double", "\\ll"),
    ("gt.double", "\\gg"),
    ("lt.triple", "\\lll"),
    ("gt.triple", "\\ggg"),
    ("lt.not", "\\nless"),
    ("gt.not", "\\ngtr"),
    ("lt.eq.not", "\\nleq"),
    ("gt.eq.not", "\\ngeq"),
    ("lt.neq", "\\lneq"),
    ("gt.neq", "\\gneq"),
    ("lt.nequiv", "\\lneqq"),
    ("gt.nequiv", "\\gneqq"),
    ("lt.tilde", "\\lesssim"),
    ("gt.tilde", "\\gtrsim"),
    ("lt.approx", "\\lessapprox"),
    ("gt.approx", "\\gtrapprox"),
    ("lt.gt", "\\lessgtr"),
    ("gt.lt", "\\gtrless"),
    ("lt.eq.gt", "\\lesseqgtr"),
    ("gt.eq.lt", "\\gtreqless"),
    ("lt.dot", "\\lessdot"),
    ("gt.dot", "\\gtrdot"),
    ("lt.tri", "\\vartriangleleft"),
    ("gt.tri", "\\vartriangleright"),
    ("lt.tri.eq", "\\trianglelefteq"),
    ("gt.tri.eq", "\\trianglerighteq"),
    ("lt.tri.not", "\\ntriangleleft"),
    ("gt.tri.not", "\\ntriangleright"),
    ("lt.tri.eq.not", "\\ntrianglelefteq"),
    ("gt.tri.eq.not", "\\ntrianglerighteq"),
    ("approx", "\\approx"),
    ("approx.eq", "\\approxeq"),
    ("approx.not", "\\not\\approx"),
    ("tilde.op", "\\sim"),
    ("tilde.basic", "\\sim"),
    ("tilde.eq", "\\simeq"),
    ("tilde.eq.not", "\\not\\simeq"),
    ("tilde.eq.rev", "\\backsimeq"),
    ("tilde.equiv", "\\cong"),
    ("tilde.equiv.not", "\\ncong"),
    ("tilde.not", "\\nsim"),
    ("tilde.rev", "\\backsim"),
    ("prop", "\\propto"),
    ("asymp", "\\asymp"),
    ("prec", "\\prec"),
    ("succ", "\\succ"),
    ("prec.eq", "\\preceq"),
    ("succ.eq", "\\succeq"),
    ("prec.curly.eq", "\\preccurlyeq"),
    ("succ.curly.eq", "\\succcurlyeq"),
    ("prec.tilde", "\\precsim"),
    ("succ.tilde", "\\succsim"),
    ("prec.approx", "\\precapprox"),
    ("succ.approx", "\\succapprox"),
    ("prec.not", "\\nprec"),
    ("succ.not", "\\nsucc"),
    ("in", "\\in"),
    ("in.not", "\\notin"),
    ("in.rev", "\\ni"),
    ("in.rev.not", "\\not\\ni"),
    ("subset", "\\subset"),
    ("supset", "\\supset"),
    ("subset.eq", "\\subseteq"),
    ("supset.eq", "\\supseteq"),
    ("subset.neq", "\\subsetneq"),
    ("supset.neq", "\\supsetneq"),
    ("subset.not", "\\not\\subset"),
    ("supset.not", "\\not\\supset"),
    ("subset.eq.not", "\\nsubseteq"),
    ("supset.eq.not", "\\nsupseteq"),
    ("subset.sq", "\\sqsubset"),
    ("supset.sq", "\\sqsupset"),
    ("subset.eq.sq", "\\sqsubseteq"),
    ("supset.eq.sq", "\\sqsupseteq"),
    ("subset.double", "\\Subset"),
    ("supset.double", "\\Supset"),
    ("parallel", "\\parallel"),
    ("parallel.not", "\\nparallel"),
    ("perp", "\\perp"),
    ("divides", "\\mid"),
    ("divides.not", "\\nmid"),
    ("models", "\\models"),
    ("forces", "\\Vdash"),
    ("forces.not", "\\nVdash"),
    ("tack.r", "\\vdash"),
    ("tack.l", "\\dashv"),
    ("tack.r.double", "\\vDash"),
    ("tack.r.not", "\\nvdash"),
    ("tack.r.double.not", "\\nvDash"),
    ("tack.t", "\\bot"),
    ("tack.b", "\\top"),
    ("top", "\\top"),
    ("bot", "\\bot"),
    ("smile", "\\smile"),
    ("frown", "\\frown"),
    ("multimap", "\\multimap"),
    ("ratio", ":"),
    ("therefore", "\\therefore"),
    ("because", "\\because"),
    ("qed", "\\blacksquare"),
    // Other symbols.
    ("infinity", "\\infty"),
    ("oo", "\\infty"),
    ("partial", "\\partial"),
    ("diff", "\\partial"),
    ("nabla", "\\nabla"),
    ("gradient", "\\nabla"),
    ("laplace", "\\Delta"),
    ("forall", "\\forall"),
    ("exists", "\\exists"),
    ("exists.not", "\\nexists"),
    ("emptyset", "\\emptyset"),
    ("nothing", "\\emptyset"),
    ("complement", "\\complement"),
    ("angle", "\\angle"),
    ("angle.arc", "\\measuredangle"),
    ("angle.spheric", "\\sphericalangle"),
    ("degree", "{}^{\\circ}"),
    ("prime", "\\prime"),
    ("prime.double", "\\prime\\prime"),
    ("prime.triple", "\\prime\\prime\\prime"),
    ("prime.rev", "\\backprime"),
    ("dots.h.c", "\\cdots"),
    ("dots.h", "\\ldots"),
    ("dots.v", "\\vdots"),
    ("dots.down", "\\ddots"),
    ("amp", "\\&"),
    ("percent", "\\%"),
    ("hash", "\\#"),
    ("dollar", "\\$"),
    ("at", "@"),
    ("colon", ":"),
    ("comma", ","),
    ("semi", ";"),
    ("excl", "!"),
    ("quest", "?"),
    ("section", "\\S"),
    ("pilcrow", "\\P"),
    ("pound", "\\pounds"),
    ("yen", "\\yen"),
    ("checkmark", "\\checkmark"),
    ("maltese", "\\maltese"),
    ("flat", "\\flat"),
    ("sharp", "\\sharp"),
    ("natural", "\\natural"),
    ("suit.club.filled", "\\clubsuit"),
    ("suit.diamond.stroked", "\\diamondsuit"),
    ("suit.heart.stroked", "\\heartsuit"),
    ("suit.spade.filled", "\\spadesuit"),
    ("square.stroked", "\\square"),
    ("square.filled", "\\blacksquare"),
    ("triangle.stroked.t", "\\triangle"),
    ("triangle.stroked.b", "\\triangledown"),
    ("triangle.stroked.r", "\\triangleright"),
    ("triangle.stroked.l", "\\triangleleft"),
    ("triangle.filled.t", "\\blacktriangle"),
    ("triangle.filled.b", "\\blacktriangledown"),
    ("triangle.filled.r", "\\blacktriangleright"),
    ("triangle.filled.l", "\\blacktriangleleft"),
    ("diamond.stroked", "\\Diamond"),
    ("diamond.stroked.small", "\\diamond"),
    ("lozenge.stroked", "\\lozenge"),
    ("lozenge.filled", "\\blacklozenge"),
    ("star.filled", "\\bigstar"),
    ("circle.stroked.big", "\\bigcirc"),
    ("space.quad", "\\quad"),
    ("space.thin", "\\,"),
    ("space.med", "\\:"),
    ("space.nobreak", "~"),
    ("space", "\\ "),
    // Delimiters.
    ("paren.l", "("),
    ("paren.r", ")"),
    ("bracket.l", "["),
    ("bracket.r", "]"),
    ("brace.l", "\\{"),
    ("brace.r", "\\}"),
    ("bar.v", "|"),
    ("bar.v.double", "\\|"),
    ("chevron.l", "\\langle"),
    ("chevron.r", "\\rangle"),
    ("floor.l", "\\lfloor"),
    ("floor.r", "\\rfloor"),
    ("ceil.l", "\\lceil"),
    ("ceil.r", "\\rceil"),
    ("corner.l.t", "\\ulcorner"),
    ("corner.r.t", "\\urcorner"),
    ("corner.l.b", "\\llcorner"),
    ("corner.r.b", "\\lrcorner"),
    // Arrows.
    ("arrow.r", "\\rightarrow"),
    ("arrow.l", "\\leftarrow"),
    ("arrow.t", "\\uparrow"),
    ("arrow.b", "\\downarrow"),
    ("arrow.l.r", "\\leftrightarrow"),
    ("arrow.t.b", "\\updownarrow"),
    ("arrow.r.double", "\\Rightarrow"),
    ("arrow.l.double", "\\Leftarrow"),
    ("arrow.t.double", "\\Uparrow"),
    ("arrow.b.double", "\\Downarrow"),
    ("arrow.l.r.double", "\\Leftrightarrow"),
    ("arrow.t.b.double", "\\Updownarrow"),
    ("arrow.r.long", "\\longrightarrow"),
    ("arrow.l.long", "\\longleftarrow"),
    ("arrow.l.r.long", "\\longleftrightarrow"),
    ("arrow.r.double.long", "\\Longrightarrow"),
    ("arrow.l.double.long", "\\Longleftarrow"),
    ("arrow.l.r.double.long", "\\Longleftrightarrow"),
    ("arrow.r.bar", "\\mapsto"),
    ("arrow.r.long.bar", "\\longmapsto"),
    ("arrow.r.hook", "\\hookrightarrow"),
    ("arrow.l.hook", "\\hookleftarrow"),
    ("arrow.r.tail", "\\rightarrowtail"),
    ("arrow.l.tail", "\\leftarrowtail"),
    ("arrow.r.twohead", "\\twoheadrightarrow"),
    ("arrow.l.twohead", "\\twoheadleftarrow"),
    ("arrow.r.squiggly", "\\rightsquigarrow"),
    ("arrow.l.r.wave", "\\leftrightsquigarrow"),
    ("arrow.r.not", "\\nrightarrow"),
    ("arrow.l.not", "\\nleftarrow"),
    ("arrow.l.r.not", "\\nleftrightarrow"),
    ("arrow.r.double.not", "\\nRightarrow"),
    ("arrow.l.double.not", "\\nLeftarrow"),
    ("arrow.l.r.double.not", "\\nLeftrightarrow"),
    ("arrow.tr", "\\nearrow"),
    ("arrow.br", "\\searrow"),
    ("arrow.tl", "\\nwarrow"),
    ("arrow.bl", "\\swarrow"),
    ("arrow.r.dashed", "\\dashrightarrow"),
    ("arrow.l.dashed", "\\dashleftarrow"),
    ("arrow.r.triple", "\\Rrightarrow"),
    ("arrow.l.triple", "\\Lleftarrow"),
    ("arrow.r.loop", "\\looparrowright"),
    ("arrow.l.loop", "\\looparrowleft"),
    ("arrow.l.curve", "\\curvearrowleft"),
    ("arrow.r.curve", "\\curvearrowright"),
    ("arrow.ccw", "\\circlearrowleft"),
    ("arrow.cw", "\\circlearrowright"),
    ("arrows.rr", "\\rightrightarrows"),
    ("arrows.ll", "\\leftleftarrows"),
    ("arrows.lr", "\\leftrightarrows"),
    ("arrows.rl", "\\rightleftarrows"),
    ("arrows.tt", "\\upuparrows"),
    ("arrows.bb", "\\downdownarrows"),
    ("harpoon.rt", "\\rightharpoonup"),
    ("harpoon.rb", "\\rightharpoondown"),
    ("harpoon.lt", "\\leftharpoonup"),
    ("harpoon.lb", "\\leftharpoondown"),
    ("harpoon.tl", "\\upharpoonleft"),
    ("harpoon.tr", "\\upharpoonright"),
    ("harpoon.bl", "\\downharpoonleft"),
    ("harpoon.br", "\\downharpoonright"),
    ("harpoons.rtlb", "\\rightleftharpoons"),
    ("harpoons.ltrb", "\\leftrightharpoons"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Formulas without notations: Typst, then the LaTeX expected.
    const CASES: &[(&str, &str)] = &[
        // Letters, numbers and symbols.
        ("x", "x"),
        ("2 a + 3.14", "2 a + 3.14"),
        ("alpha + beta x", "\\alpha + \\beta x"),
        ("alpha x", "\\alpha x"),
        ("epsilon epsilon.alt phi phi.alt theta.alt", "\\varepsilon \\epsilon \\varphi \\phi \\vartheta"),
        ("Gamma Delta Omega", "\\Gamma \\Delta \\Omega"),
        ("ell planck.reduce oo infinity", "\\ell \\hbar \\infty \\infty"),
        ("x dot y dot.op z dot.c w times v", "x \\cdot y \\cdot z \\cdot w \\times v"),
        ("a plus.minus b minus.plus c", "a \\pm b \\mp c"),
        ("partial nabla", "\\partial \\nabla"),
        ("a <= b >= c != d", "a \\leq b \\geq c \\neq d"),
        ("a lt.eq b gt.eq c eq.not d", "a \\leq b \\geq c \\neq d"),
        ("a approx b tilde.op c ~ d", "a \\approx b \\sim c \\sim d"),
        ("a -> b => c <=> d |-> e", "a \\rightarrow b \\Rightarrow c \\Leftrightarrow d \\mapsto e"),
        ("a arrow.r b arrow.l c arrow.r.long d", "a \\rightarrow b \\leftarrow c \\longrightarrow d"),
        ("a arrow.long.r b", "a \\longrightarrow b"),
        ("x in RR, A subset B", "x \\in \\mathbb{R}, A \\subset B"),
        ("forall x exists y", "\\forall x \\exists y"),
        ("a dots b dots.c c dots.v d ... e", "a \\ldots b \\cdots c \\vdots d \\ldots e"),
        ("45 degree", "45 {}^{\\circ}"),
        ("x^prime", "x^\\prime"),
        ("α + β ≤ γ → ∞ × ∂ ℝ", "\\alpha + \\beta \\leq \\gamma \\rightarrow \\infty \\times \\partial \\mathbb{R}"),
        ("a - b * c", "a - b * c"),
        ("\\{ a \\} \\# \\$ \\,", "\\{ a \\} \\# \\$ ,"),
        ("n! + 50%", "n! + 50\\%"),
        // Attachments and primes.
        ("x_i^2", "x_i^2"),
        ("x_(i j)", "x_{i j}"),
        ("x_(i+1)^(2n)", "x_{i+1}^{2n}"),
        ("x^alpha + x_(alpha)", "x^\\alpha + x_\\alpha"),
        ("e^(-x^2)", "e^{-x^2}"),
        ("a_b_c", "a_{b_c}"),
        ("x_12", "x_{12}"),
        ("x_\"max\"", "x_{\\text{max}}"),
        ("f'(x) + f''_i", "f'(x) + f''_i"),
        ("f'^2", "f^{\\prime 2}"),
        // As in Typst, a prime after a script belongs to the script.
        ("x_0' + x^2' + x'_0", "x_{0'} + x^{2'} + x'_0"),
        ("x_0'", "x'_0"),
        ("(a+b)^2", "(a+b)^2"),
        ("attach(Pi, t: alpha, b: beta, tl: 1, bl: 2)", "{}_{2}^{1}\\Pi_{\\beta}^{\\alpha}"),
        // Fractions and roots.
        ("a/b", "\\frac{a}{b}"),
        ("(a+b)/(c+d)", "\\frac{a+b}{c+d}"),
        ("((a+b))/2", "\\frac{(a+b)}{2}"),
        ("1/2 x", "\\frac{1}{2} x"),
        ("frac(a, b)", "\\frac{a}{b}"),
        ("(a/b)^2", "\\left( \\frac{a}{b} \\right)^2"),
        ("sqrt(x) + root(3, x) + √x + ∛(x+1)", "\\sqrt{x} + \\sqrt[3]{x} + \\sqrt{x} + \\sqrt[3]{x+1}"),
        ("binom(n, k) = n!/(k! (n-k)!)", "\\binom{n}{k} = \\frac{n!}{k! (n-k)!}"),
        // Operators.
        ("sin(x) + cos x", "\\sin(x) + \\cos x"),
        ("sin x", "\\sin x"),
        ("exp(x) log x ln x det A", "\\exp(x) \\log x \\ln x \\det A"),
        ("lim_(x -> 0) sin(x)/x", "\\lim_{x \\rightarrow 0} \\frac{\\sin(x)}{x}"),
        ("max_i a_i + min_(j) b_j", "\\max_i a_i + \\min_j b_j"),
        ("op(\"Re\") z", "\\operatorname{Re} z"),
        ("op(\"arg max\", limits: #true)_x f(x)", "\\operatorname*{arg\\,max}_x f(x)"),
        ("tr A + sinc x", "\\operatorname{tr} A + \\operatorname{sinc} x"),
        ("limits(integral)_a^b f", "\\int\\limits_a^b f"),
        ("scripts(sum)_i a_i", "\\sum\\nolimits_i a_i"),
        ("limits(A)^n", "\\mathop{A}\\limits^n"),
        ("sum_(i=1)^n i = (n(n+1))/2", "\\sum_{i=1}^n i = \\frac{n(n+1)}{2}"),
        ("product_(k=1)^n k", "\\prod_{k=1}^n k"),
        ("integral_0^oo e^(-x^2) dif x = sqrt(pi)/2", "\\int_0^\\infty e^{-x^2} \\,\\mathrm{d} x = \\frac{\\sqrt{\\pi}}{2}"),
        ("integral.double f dif x dif y", "\\iint f \\,\\mathrm{d} x \\,\\mathrm{d} y"),
        ("integral.cont_C bold(F) dot dif bold(r)", "\\oint_C \\bm{F} \\cdot \\mathrm{d} \\bm{r}"),
        ("(dif u)/(dif t) + (dif^2 y)/(dif x^2)", "\\frac{\\mathrm{d} u}{\\mathrm{d} t} + \\frac{\\mathrm{d}^2 y}{\\mathrm{d} x^2}"),
        // Accents and styles.
        ("hat(x) tilde(x) macron(x) dot(x)", "\\hat{x} \\tilde{x} \\bar{x} \\dot{x}"),
        ("dot.double(x) diaer(x) arrow(x)", "\\ddot{x} \\ddot{x} \\vec{x}"),
        ("hat(x y) tilde(a + b) arrow(A B) macron(z w)", "\\widehat{x y} \\widetilde{a + b} \\overrightarrow{A B} \\overline{z w}"),
        ("hat(alpha) arrow(bold(u))", "\\hat{\\alpha} \\vec{\\bm{u}}"),
        ("accent(x, hat) accent(x, \"~\")", "\\hat{x} \\tilde{x}"),
        ("overline(x + y) underline(x)", "\\overline{x + y} \\underline{x}"),
        ("bold(u) upright(d) italic(x)", "\\bm{u} \\mathrm{d} \\mathit{x}"),
        ("cal(L) bb(R) frak(g) mono(x) sans(A)", "\\mathcal{L} \\mathbb{R} \\mathfrak{g} \\mathtt{x} \\mathsf{A}"),
        ("bold(upright(A)) upright(\"Re\") bold(\"text\")", "\\bm{\\mathrm{A}} \\textup{Re} \\textbf{text}"),
        ("display(sum_i x) sscript(x)", "{\\displaystyle \\sum_i x} {\\scriptscriptstyle x}"),
        ("class(\"relation\", plus)", "\\mathrel{+}"),
        // Texts.
        ("x \"if\" y", "x \\text{ if } y"),
        ("a + \"for all \" x", "a + \\text{for all } x"),
        ("a = b quad \"and\" quad c = d", "a = b \\quad \\text{and} \\quad c = d"),
        ("sin \"x\"", "\\sin \\text{ x}"),
        ("\"50% of a_b & more\"", "\\text{50\\% of a\\_b \\& more}"),
        // Delimiters.
        ("(a + b) [a, b) {a}", "(a + b) [a, b) \\{a\\}"),
        ("(x^2) (sqrt(x))", "(x^2) (\\sqrt{x})"),
        ("(a/b) [a/b]", "\\left( \\frac{a}{b} \\right) \\left[ \\frac{a}{b} \\right]"),
        ("(sum_i a_i) (lim_(n -> oo) a_n)", "\\left( \\sum_i a_i \\right) \\left( \\lim_{n \\rightarrow \\infty} a_n \\right)"),
        ("f(a/b) sin(x/2)", "f\\left( \\frac{a}{b} \\right) \\sin\\left( \\frac{x}{2} \\right)"),
        ("lr((a + b)) lr([sum_i a_i])", "\\left( a + b \\right) \\left[ \\sum_i a_i \\right]"),
        ("abs(x) abs(a/b)", "|x| \\left| \\frac{a}{b} \\right|"),
        ("norm(x) norm(mat(a; b))", "\\|x\\| \\left\\| \\begin{pmatrix} a \\\\ b \\end{pmatrix} \\right\\|"),
        ("floor(x) ceil(x/2) round(x)", "\\lfloor x \\rfloor \\left\\lceil \\frac{x}{2} \\right\\rceil \\lfloor x \\rceil"),
        ("|x| ||x||", "|x| \\|x\\|"),
        ("chevron.l a, b chevron.r", "\\langle a, b \\rangle"),
        ("lr(chevron.l a mid(|) b/c chevron.r)", "\\left\\langle a \\middle| \\frac{b}{c} \\right\\rangle"),
        ("{ x mid(|) x/2 > 0 }", "\\left\\{ x \\middle| \\frac{x}{2} > 0 \\right\\}"),
        ("{ x mid(|) x > 0 }", "\\left\\{ x \\middle| x > 0 \\right\\}"),
        ("Gamma(z) f(x, y; z)", "\\Gamma(z) f(x, y; z)"),
        // Matrices, vectors and cases.
        ("mat(a, b; c, d)", "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
        ("mat(1, 2; 3, 4; delim: \"[\")", "\\begin{bmatrix} 1 & 2 \\\\ 3 & 4 \\end{bmatrix}"),
        ("mat(delim: \"|\", a, b; c, d)", "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}"),
        ("mat(a, b; c, d; delim: #none)", "\\begin{matrix} a & b \\\\ c & d \\end{matrix}"),
        ("mat(1, 2, 3)", "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}"),
        ("mat(1, ; , 1)", "\\begin{pmatrix} 1 &  \\\\  & 1 \\end{pmatrix}"),
        ("vec(a, b, c)", "\\begin{pmatrix} a \\\\ b \\\\ c \\end{pmatrix}"),
        ("vec(1, 2, delim: \"[\")", "\\begin{bmatrix} 1 \\\\ 2 \\end{bmatrix}"),
        (
            "f(x) = cases(1 &\"if\" x > 0, 0 &\"otherwise\")",
            "f(x) = \\begin{cases} 1 &\\text{if } x > 0 \\\\ 0 &\\text{otherwise} \\end{cases}",
        ),
        (
            "abs(x) = cases(x \"if\" x >= 0, -x \"otherwise\")",
            "|x| = \\begin{cases} x \\text{ if } x \\geq 0 \\\\ -x \\text{ otherwise} \\end{cases}",
        ),
        // Spaces, braces and cancellations.
        ("a thin b med c thick d quad e wide f", "a \\, b \\: c \\; d \\quad e \\qquad f"),
        ("underbrace(a + b, \"sum\")", "\\underbrace{a + b}_{\\text{sum}}"),
        ("overbrace(a + b, n) + underbrace(x)", "\\overbrace{a + b}^{n} + \\underbrace{x}"),
        ("cancel(x) + cancel(y, cross: #true)", "\\cancel{x} + \\xcancel{y}"),
        ("scr(L)", "\\mathscr{L}"),
        // Lines.
        ("a &= b + c \\ &= d", "a &= b + c \\\\\n&= d"),
        ("x + y \\ z", "x + y \\\\\nz"),
        // Formulas.
        ("omega^2 = g k tanh(k h)", "\\omega^2 = g k \\tanh(k h)"),
        (
            "rho ((partial bold(u))/(partial t) + bold(u) dot nabla bold(u)) = -nabla p + mu nabla^2 bold(u) + rho bold(g)",
            "\\rho \\left( \\frac{\\partial \\bm{u}}{\\partial t} + \\bm{u} \\cdot \\nabla \\bm{u} \\right) = -\\nabla p + \\mu \\nabla^2 \\bm{u} + \\rho \\bm{g}",
        ),
        ("nabla dot bold(u) = 0", "\\nabla \\cdot \\bm{u} = 0"),
        (
            "(partial u_i)/(partial t) + u_j (partial u_i)/(partial x_j) = -1/rho (partial p)/(partial x_i) + nu (partial^2 u_i)/(partial x_j partial x_j)",
            "\\frac{\\partial u_i}{\\partial t} + u_j \\frac{\\partial u_i}{\\partial x_j} = -\\frac{1}{\\rho} \\frac{\\partial p}{\\partial x_i} + \\nu \\frac{\\partial^2 u_i}{\\partial x_j \\partial x_j}",
        ),
        (
            "integral_(-oo)^(+oo) hat(f)(k) e^(i k x) dif k",
            "\\int_{-\\infty}^{+\\infty} \\hat{f}(k) e^{i k x} \\,\\mathrm{d} k",
        ),
        (
            "E = 1/2 rho g integral_0^lambda eta^2 dif x",
            "E = \\frac{1}{2} \\rho g \\int_0^\\lambda \\eta^2 \\,\\mathrm{d} x",
        ),
        (
            "(a + b)^2 &= (a + b)(a + b) \\ &= a^2 + 2 a b + b^2",
            "(a + b)^2 &= (a + b)(a + b) \\\\\n&= a^2 + 2 a b + b^2",
        ),
        (
            "bold(A) bold(x) = mat(a_(1 1), dots.c, a_(1 n); dots.v, dots.down, dots.v; a_(n 1), dots.c, a_(n n)) vec(x_1, dots.v, x_n)",
            "\\bm{A} \\bm{x} = \\begin{pmatrix} a_{1 1} & \\cdots & a_{1 n} \\\\ \\vdots & \\ddots & \\vdots \\\\ a_{n 1} & \\cdots & a_{n n} \\end{pmatrix} \\begin{pmatrix} x_1 \\\\ \\vdots \\\\ x_n \\end{pmatrix}",
        ),
        ("c = sqrt(g/k tanh(k h))", "c = \\sqrt{\\frac{g}{k} \\tanh(k h)}"),
        ("x = (-b plus.minus sqrt(b^2 - 4 a c))/(2 a)", "x = \\frac{-b \\pm \\sqrt{b^2 - 4 a c}}{2 a}"),
    ];

    /// Formulas with the notations of [`notation`]: Typst, then LaTeX.
    const NOTATION_CASES: &[(&str, &str)] = &[
        ("velocity", "\\velocity"),
        ("blq.thickness", "\\blqthickness"),
        ("velocity x + 2 velocity", "\\velocity x + 2 \\velocity"),
        ("velocity_i + blq.thickness^2", "{\\velocity}_i + {\\blqthickness}^2"),
        ("x_velocity + x^(velocity)", "x_{\\velocity} + x^{\\velocity}"),
        ("re(x) + blq.re(x/2)", "\\re{x} + \\blqre{\\frac{x}{2}}"),
        ("dd(f, x)", "\\dd{f}{x}"),
        ("(partial velocity)/(partial t)", "\\frac{\\partial \\velocity}{\\partial t}"),
        ("bold(velocity) dot nabla velocity", "\\bm{\\velocity} \\cdot \\nabla \\velocity"),
    ];

    fn notation(name: &str) -> Option<usize> {
        match name {
            "velocity" | "blq.thickness" => Some(0),
            "re" | "blq.re" => Some(1),
            "dd" => Some(2),
            _ => None,
        }
    }

    #[test]
    fn formulas_convert_to_the_expected_latex() {
        let mut failures = String::new();
        for (source, expected) in CASES {
            let latex = to_latex(source);
            if latex.as_deref() != Ok(*expected) {
                failures.push_str(&format!("{source}\n  expected {expected}\n  found    {latex:?}\n"));
            }
        }
        assert!(failures.is_empty(), "{failures}");
    }

    #[test]
    fn notations_become_the_commands_of_their_name() {
        for (source, expected) in NOTATION_CASES {
            let latex = to_latex_with(source, &|name| notation(name).is_some());
            assert_eq!(latex.as_deref(), Ok(*expected), "{source}");
            assert_eq!(
                convert(source, &notation).map(|converted| converted.latex).as_deref(),
                Ok(*expected),
                "{source}"
            );
        }
        // A notation shadows a name of Typst.
        assert_eq!(to_latex_with("Re z", &|name| name == "Re").unwrap(), "\\Re z");
        assert_eq!(to_latex_with("sum(x)", &|name| name == "sum").unwrap(), "\\sum{x}");
    }

    #[test]
    fn the_number_of_arguments_of_a_notation_decides_its_call() {
        let latex = |source: &str| convert(source, &notation).map(|converted| converted.latex);
        // Without arguments, the parentheses are those of the formula.
        assert_eq!(latex("velocity(x, t)").unwrap(), "\\velocity(x, t)");
        assert_eq!(latex("velocity(x/2)").unwrap(), "\\velocity\\left( \\frac{x}{2} \\right)");
        assert_eq!(latex("re(x) dd(f, x)").unwrap(), "\\re{x} \\dd{f}{x}");
        assert_eq!(latex("re(x, y)").unwrap_err(), "the notation re takes 1 argument(s)");
        assert_eq!(latex("re + 1").unwrap_err(), "the notation re takes 1 argument(s)");
        // Without their number, every argument is a group.
        assert_eq!(to_latex_with("velocity(x, t)", &|name| name == "velocity").unwrap(), "\\velocity{x}{t}");
    }

    #[test]
    fn unknown_names_are_all_found() {
        let names = unknown_names("(x thin smash vrule h . 8 ht 1)_(thin x) + arrow.r + f(y) + \"zz\"", &|n| {
            (n == "f").then_some(1)
        });
        assert_eq!(names, Some(vec!["vrule".to_string(), "ht".to_string()]));
    }

    #[test]
    fn unknown_names_are_errors_naming_them() {
        assert_eq!(to_latex("velocity").unwrap_err(), "unknown names, neither Typst's nor notations: velocity");
        assert_eq!(
            to_latex("velocity + foo(x) + blq.thickness + velocity").unwrap_err(),
            "unknown names, neither Typst's nor notations: velocity, foo, blq.thickness"
        );
        assert_eq!(
            to_latex_with("velocity + pressure", &|name| name == "velocity").unwrap_err(),
            "unknown names, neither Typst's nor notations: pressure"
        );
    }

    #[test]
    fn what_latex_cannot_say_is_an_error() {
        for (source, message) in [
            ("#h(1em) x", "embedded code (#…) cannot be converted to LaTeX"),
            ("a + #text(red)[b]", "embedded code (#…) cannot be converted to LaTeX"),
            ("sqrt", "sqrt is a function: it needs its arguments"),
            ("sqrt(a, b)", "sqrt takes 1 argument(s)"),
            ("frac(a)", "frac takes 2 arguments"),
            ("mat(a, b; augment: #1)", "mat: the argument `augment` cannot be converted"),
            ("cases(a, b, reverse: #true)", "cases: the argument `reverse` cannot be converted"),
            ("underbracket(x)", "underbracket has no LaTeX equivalent in amsmath"),
            ("integral.surf", "the symbol integral.surf (∯) has no LaTeX equivalent"),
            ("[| a |]", "the character ⟦ has no LaTeX equivalent"),
            ("x é", "the character é has no LaTeX equivalent"),
        ] {
            assert_eq!(to_latex(source).unwrap_err(), message, "{source}");
        }
        assert!(to_latex("vec(a, b").unwrap_err().starts_with("the formula is not valid Typst: "));
    }

    #[test]
    fn a_converted_formula_says_what_it_needs() {
        let none = |_: &str| None;
        let converted = convert("a = b", &none).unwrap();
        assert_eq!((converted.multiline, converted.aligned), (false, false));
        assert_eq!(converted.packages, ["amsmath", "amssymb", "bm"]);
        let converted = convert("a &= b \\ &= cancel(c) + scr(L)", &none).unwrap();
        assert_eq!((converted.multiline, converted.aligned), (true, true));
        assert_eq!(converted.packages, ["amsmath", "amssymb", "bm", "cancel", "mathrsfs"]);
        let converted = convert("a + b \\ c", &none).unwrap();
        assert_eq!((converted.multiline, converted.aligned), (true, false));
        // The lines of a matrix are not those of the formula.
        let converted = convert("mat(a; b) cases(a &b, c &d)", &none).unwrap();
        assert_eq!((converted.multiline, converted.aligned), (false, false));
    }

    #[test]
    fn every_symbol_of_the_table_is_one_of_typst() {
        let missing: Vec<&str> = SYMBOLS.iter().map(|(name, _)| *name).filter(|name| resolve(name).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn every_shorthand_has_its_latex() {
        let missing: Vec<&str> = ast::MathShorthand::LIST
            .iter()
            .filter(|(_, c)| !symbols().contains_key(c.to_string().as_str()))
            .map(|(shorthand, _)| *shorthand)
            .collect();
        // The white brackets and the long squiggly arrows are not in amssymb.
        assert_eq!(missing, ["~~>", "<~", "<~~", "|=>", "[|", "|]"]);
    }

    /// Compiles every expected formula, and every symbol of the tables, in
    /// one document. Skipped without pdflatex.
    #[test]
    fn the_latex_compiles_with_pdflatex() {
        use std::process::{Command, Stdio};
        let found = Command::new("pdflatex").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status();
        if !found.is_ok_and(|status| status.success()) {
            eprintln!("pdflatex not found: test skipped");
            return;
        }
        let mut document = String::from(
            "\\documentclass{article}\n\\usepackage[utf8]{inputenc}\n\\usepackage{amsmath,amssymb,bm,cancel,mathrsfs}\n\
             \\newcommand{\\velocity}{\\ensuremath{u_0}}\n\\newcommand{\\blqthickness}{\\ensuremath{\\delta}}\n\
             \\newcommand{\\re}[1]{\\ensuremath{R_{#1}}}\n\\newcommand{\\blqre}[1]{\\ensuremath{R_{#1}}}\n\
             \\newcommand{\\dd}[2]{\\ensuremath{\\frac{\\mathrm{d} #1}{\\mathrm{d} #2}}}\n\\begin{document}\n",
        );
        for (_, latex) in CASES.iter().chain(NOTATION_CASES) {
            document.push_str(&format!("\\[\\begin{{aligned}}\n{latex}\n\\end{{aligned}}\\]\n"));
            document.push_str(&format!("\\begin{{align}}\n{latex}\n\\end{{align}}\n"));
            if !latex.contains('&') && !latex.contains("\\\\\n") {
                document.push_str(&format!("Inline ${latex}$ and \\begin{{equation}}\n{latex}\n\\end{{equation}}\n"));
            }
        }
        for (name, latex) in SYMBOLS {
            let delimiters = if is_delimiter(latex) {
                format!("\\left{latex} \\frac{{a}}{{b}} \\right{latex}")
            } else {
                String::new()
            };
            document.push_str(&format!("% {name}\n\\[ a {latex} b {delimiters} \\]\n"));
        }
        for name in
            ["thin", "med", "thick", "quad", "wide", "dif", "Dif", "sin", "csch", "lcm", "liminf", "mod", "tr", "Pr"]
        {
            document.push_str(&format!("\\[ a {} b \\]\n", builtin(name).unwrap()));
        }
        for accent in ["^", "~", "¯", "–", "⋅", "¨", "\u{20db}", "\u{20dc}", "´", "`", "˘", "ˇ", "○", "→", "←", "↔"]
        {
            let (narrow, wide) = accent_commands(accent).unwrap();
            document.push_str(&format!("\\[ {narrow}{{x}} {wide}{{x + y}} \\]\n"));
        }
        document.push_str("\\end{document}\n");

        let directory = std::env::temp_dir().join(format!("decker-typst-math-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("formulas.tex"), &document).unwrap();
        let output = Command::new("pdflatex")
            .args(["-interaction=nonstopmode", "-halt-on-error", "formulas.tex"])
            .current_dir(&directory)
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&output.stdout).to_string();
        let compiled = output.status.success() && directory.join("formulas.pdf").exists();
        let warnings: Vec<&str> =
            log.lines().filter(|line| line.starts_with('!') || line.contains("Undefined")).collect();
        std::fs::remove_dir_all(&directory).ok();
        assert!(
            compiled,
            "{}",
            log.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(log.contains("Output written on formulas.pdf"), "{log}");
    }
}
