//! The walk through the syntax tree of a formula: sequences, text, symbols, names,
//! attachments, fractions and roots. The calls of functions are in `functions.rs`.
//!
//! [`Converter::node`] is the heart: it looks at the kind of a node of Typst's tree and calls the
//! function for it, which calls `node` again on the parts. Each writes at the end of an [`Out`]:
//! the LaTeX so far, with what must be known of it afterwards (whether it is taller than a line, for
//! `\left` and `\right`). A part that needs braces or a decision of its own is written in an `Out` of
//! its own first ([`Converter::group`]), then added.
//!
//! A kind of node that is not in the list of `node` is an error, not a guess: to convert one more,
//! add its line there.

use std::collections::BTreeSet;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

use super::output::{
    has_limits, is_big, is_command, is_delimiter, is_operator, is_operator_name, notation_command, sole, text_command,
    Out,
};
use super::symbols::{resolve, symbols};
use super::tables::{builtin, FUNCTIONS};
use super::{Arity, MathError, Notations};

/// What the conversion of one formula keeps as it goes.
///
/// The `'a` (a lifetime) is that of the caller's function `notation`, which the
/// converter borrows for the length of one conversion.
pub(super) struct Converter<'a> {
    /// Whether a name is a notation, and of how many arguments.
    pub(super) notation: Notations<'a>,
    /// The packages needed beyond [`PACKAGES`](super::PACKAGES).
    pub(super) packages: BTreeSet<&'static str>,
    /// The names found that nothing defines, in the order they come.
    pub(super) unknown: Vec<String>,
}

/// The error for a node that is not of the kind its kind of parent promises.
pub(super) fn expected(what: &str) -> MathError {
    MathError::Formula(format!("{what} was expected"))
}

impl Converter<'_> {
    /// A node as a piece of its own: a group.
    pub(super) fn group(&mut self, node: &SyntaxNode) -> Result<Out, MathError> {
        let mut out = Out::default();
        self.node(node, &mut out)?;
        Ok(out.trimmed())
    }

    /// Several nodes joined by a separator.
    ///
    /// `impl IntoIterator<Item = …>` accepts anything that can be gone through one node
    /// after another: a list, a slice, an iterator.
    pub(super) fn joined<'n>(
        &mut self,
        nodes: impl IntoIterator<Item = &'n SyntaxNode>,
        separator: &str,
    ) -> Result<Out, MathError> {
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

    /// The children of a sequence, one after another.
    fn sequence(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let children: Vec<&SyntaxNode> = node.children().collect();
        for (index, child) in children.iter().enumerate() {
            match child.kind() {
                SyntaxKind::Space => out.space(),
                // The parentheses Typst drops around a group.
                SyntaxKind::LeftParen | SyntaxKind::RightParen => {}
                SyntaxKind::Str => {
                    // Typst keeps the space of the source between a text and what is
                    // neither an operator nor a relation.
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

    /// One node of the tree, of any kind.
    pub(super) fn node(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        match node.kind() {
            SyntaxKind::Math => self.sequence(node, out)?,
            SyntaxKind::Space => out.space(),
            SyntaxKind::MathText | SyntaxKind::Text => self.text(node.text(), out)?,
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => self.name(&node.clone().into_text(), out)?,
            SyntaxKind::MathShorthand => {
                let shorthand: ast::MathShorthand = node.cast().ok_or_else(|| expected("a shorthand"))?;
                self.character(shorthand.get(), out)?;
            }
            SyntaxKind::Escape => {
                let escape: ast::Escape = node.cast().ok_or_else(|| expected("an escape"))?;
                self.character(escape.get(), out)?;
            }
            SyntaxKind::Str => out.push(&text_command(node, false, false)),
            SyntaxKind::MathAlignPoint => {
                out.aligns = true;
                out.push("&");
            }
            SyntaxKind::Linebreak => {
                out.tex.truncate(out.tex.trim_end().len());
                out.tex.push_str(" \\\\\n");
                out.lines = true;
            }
            SyntaxKind::MathPrimes => {
                // A prime needs something to stand on.
                if out.tex.is_empty() {
                    out.tex.push_str("{}");
                }
                out.tex.push_str(&"'".repeat(node.children().count()));
            }
            SyntaxKind::MathDelimited => self.delimited(node, out)?,
            SyntaxKind::MathAttach => self.attach(node, out)?,
            SyntaxKind::MathFrac => self.fraction(node, out)?,
            SyntaxKind::MathRoot => self.root(node, out)?,
            SyntaxKind::FuncCall => self.call(node, out)?,
            SyntaxKind::Hash => {
                return Err(MathError::Formula("embedded code (#…) cannot be converted to LaTeX".to_string()))
            }
            SyntaxKind::LeftParen | SyntaxKind::RightParen => {}
            kind => return Err(MathError::Formula(format!("{} cannot be converted to LaTeX", kind.name()))),
        }
        Ok(())
    }

    /// Letters, digits and signs: a number is kept whole, the rest goes character by
    /// character.
    fn text(&mut self, text: &str, out: &mut Out) -> Result<(), MathError> {
        if text.starts_with(|c: char| c.is_numeric()) {
            out.push(text);
        } else {
            for c in text.chars() {
                self.character(c, out)?;
            }
        }
        Ok(())
    }

    /// `a/b`, whose parentheses Typst drops: `(a+b)/2` is `\frac{a+b}{2}`.
    fn fraction(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let fraction: ast::MathFrac = node.cast().ok_or_else(|| expected("a fraction"))?;
        let numerator = self.group(fraction.num().to_untyped())?;
        let denominator = self.group(fraction.denom().to_untyped())?;
        out.push(&format!("\\frac{{{}}}{{{}}}", numerator.tex, denominator.tex));
        out.tall = true;
        out.mid |= numerator.mid | denominator.mid;
        Ok(())
    }

    /// `√x` and `∛(x+1)`.
    fn root(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let root: ast::MathRoot = node.cast().ok_or_else(|| expected("a root"))?;
        let radicand = self.group(root.radicand().to_untyped())?;
        match root.index() {
            Some(index) => out.push(&format!("\\sqrt[{index}]{{{}}}", radicand.tex)),
            None => out.push(&format!("\\sqrt{{{}}}", radicand.tex)),
        }
        out.tall |= radicand.tall;
        Ok(())
    }

    /// A character of the formula: itself, or the command of its symbol.
    fn character(&mut self, c: char, out: &mut Out) -> Result<(), MathError> {
        // A character is written into this small buffer to be seen as a text: four
        // bytes hold any character in UTF-8.
        let mut buffer = [0; 4];
        match c {
            '{' | '}' | '%' | '#' | '$' | '&' | '_' => out.push(&format!("\\{c}")),
            '\\' => out.push("\\backslash"),
            '~' => out.push("\\sim"),
            '^' | '"' | '`' => {
                return Err(MathError::Formula(format!("the character {c} has no LaTeX equivalent in math")))
            }
            c if c.is_ascii_graphic() => out.push(c.encode_utf8(&mut buffer)),
            c => match symbols().get(&*c.encode_utf8(&mut buffer)) {
                Some(tex) => self.symbol(tex, out),
                None => return Err(MathError::Formula(format!("the character {c} has no LaTeX equivalent"))),
            },
        }
        Ok(())
    }

    /// The LaTeX of a symbol, which makes its piece tall when it is a big operator.
    fn symbol(&mut self, tex: &str, out: &mut Out) {
        out.push(tex);
        out.tall |= is_big(tex);
    }

    /// A name alone: a notation, or one of Typst's.
    pub(super) fn name(&mut self, name: &str, out: &mut Out) -> Result<(), MathError> {
        match (self.notation)(name) {
            Some(Arity::Exactly(count)) if count > 0 => {
                return Err(MathError::Formula(format!("the notation {name} takes {count} argument(s)")));
            }
            Some(_) => {
                out.push(&notation_command(name));
                return Ok(());
            }
            None => {}
        }
        if let Some(tex) = builtin(name) {
            if name == "dif" || name == "Dif" {
                differential_space(out);
            }
            self.symbol(tex, out);
        } else if let Some(value) = resolve(name) {
            match symbols().get(value) {
                Some(tex) => self.symbol(tex, out),
                None => return Err(MathError::Formula(format!("the symbol {name} ({value}) has no LaTeX equivalent"))),
            }
        } else if FUNCTIONS.contains(&name) {
            return Err(MathError::Formula(format!("{name} is a function: it needs its arguments")));
        } else {
            // Written as a notation would be, so that the conversion goes on and finds
            // the other unknown names; the formula is refused at the end.
            self.unknown(name);
            out.push(&notation_command(name));
        }
        Ok(())
    }

    /// Notes a name that nothing defines, once.
    fn unknown(&mut self, name: &str) {
        if !self.unknown.iter().any(|known| known == name) {
            self.unknown.push(name.to_string());
        }
    }

    /// Whether the node is a notation, alone or called.
    pub(super) fn is_notation(&self, node: &SyntaxNode) -> bool {
        let name = match node.kind() {
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => node.clone().into_text(),
            SyntaxKind::FuncCall => node.children().next().map(|callee| callee.clone().into_text()).unwrap_or_default(),
            _ => return false,
        };
        (self.notation)(&name).is_some()
    }

    /// Opening and closing delimiters around a body, scaled when the body is tall (or
    /// when `scale` says so) and LaTeX can scale them. It cannot when a line ends or is aligned
    /// between them (`\left` and `\right` have to be in one cell): they then have a size of their own.
    pub(super) fn fence(&mut self, open: &str, mut body: Out, close: &str, scale: bool, out: &mut Out) {
        if (scale || body.tall || body.mid) && is_delimiter(open) && is_delimiter(close) {
            let inside = if body.tex.is_empty() { " ".to_string() } else { format!(" {} ", body.tex) };
            if body.lines || body.aligns {
                let inside = inside.replace("\\middle", "\\bigg");
                out.push(&format!("\\biggl{open}{inside}\\biggr{close}"));
            } else {
                out.push(&format!("\\left{open}{inside}\\right{close}"));
            }
        } else {
            // `\middle` is only allowed between `\left` and `\right`.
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
        out.lines |= body.lines;
        out.aligns |= body.aligns;
    }

    /// A matched pair of delimiters and what is between them: `(a + b)`, `[a, b)`.
    fn delimited(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let children: Vec<&SyntaxNode> = node.children().filter(|child| child.kind() != SyntaxKind::Space).collect();
        // Pattern matching on a slice: `[open, body @ .., close]` names the first and
        // the last elements, and `body` the ones between.
        let [open, body @ .., close] = children.as_slice() else {
            return Err(MathError::Formula("delimiters without content".to_string()));
        };
        let open = self.group(open)?;
        let close = self.group(close)?;
        let body = self.joined(body.iter().copied(), " ")?;
        self.fence(&open.tex, body, &close.tex, false, out);
        Ok(())
    }

    /// Whether the node is ordinary for the spacing: a letter, a number, a text, or what
    /// is built from them, and not an operator, a relation or a punctuation.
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

    /// An attachment: a base with subscript, superscript and primes.
    fn attach(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let attach: ast::MathAttach = node.cast().ok_or_else(|| expected("an attachment"))?;
        let base_node = attach.base().to_untyped();
        // The primes the parser leaves after the scripts, at the end of a formula
        // (`x_0'`), count as well.
        let primes: usize = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::MathPrimes)
            .map(|primes| primes.children().count())
            .sum();
        let (bottom, top) = (attach.bottom(), attach.top());
        if primes == 0 && bottom.is_none() && top.is_none() {
            return self.node(base_node, out);
        }
        let mut base = self.base(base_node)?;
        let limits = has_limits(&base.tex);
        // LaTeX refuses `f'^2`: the primes then join the superscript.
        let mut raised = String::new();
        if top.is_none() {
            base.tex.push_str(&"'".repeat(primes));
        } else {
            raised = "\\prime".repeat(primes);
        }
        if let Some(bottom) = bottom {
            self.subscript(bottom.to_untyped(), &mut base)?;
        }
        if let Some(top) = top {
            self.superscript(top.to_untyped(), &raised, &mut base)?;
        }
        base.tall |= limits;
        out.append(base);
        Ok(())
    }

    /// The base of an attachment, in braces when it may carry attachments of its own.
    fn base(&mut self, node: &SyntaxNode) -> Result<Out, MathError> {
        let mut base = match self.placement(node)? {
            Some(base) => base,
            None => {
                let mut base = self.group(node)?;
                // A notation may bring its own attachments.
                if node.kind() == SyntaxKind::MathAttach || self.is_notation(node) {
                    base.tex = format!("{{{}}}", base.tex);
                }
                base
            }
        };
        if base.tex.is_empty() {
            base.tex.push_str("{}");
        }
        Ok(base)
    }

    /// Adds `_…` to the base.
    fn subscript(&mut self, node: &SyntaxNode, base: &mut Out) -> Result<(), MathError> {
        let script = self.group(node)?;
        base.tex.push('_');
        base.tex.push_str(&self.script(node, &script.tex));
        base.tall |= script.tall;
        Ok(())
    }

    /// Adds `^…` to the base, after the primes `raised` there.
    fn superscript(&mut self, node: &SyntaxNode, raised: &str, base: &mut Out) -> Result<(), MathError> {
        let script = self.group(node)?;
        base.tex.push('^');
        if raised.is_empty() {
            base.tex.push_str(&self.script(node, &script.tex));
        } else {
            base.tex.push_str(&format!("{{{raised} {}}}", script.tex));
        }
        base.tall |= script.tall;
        Ok(())
    }

    /// A subscript or superscript, in braces unless it is one token.
    fn script(&self, node: &SyntaxNode, tex: &str) -> String {
        let mut chars = tex.chars();
        let one = matches!((chars.next(), chars.next()), (Some(c), None) if c.is_ascii_alphanumeric());
        // A notation may be more than one token once LaTeX expands it.
        let notation = self.is_notation(sole(node));
        // Neither is an operator (`\max`) one: LaTeX stops where it has no braces.
        if one || (is_command(tex) && !notation && !is_operator_name(tex)) {
            tex.to_string()
        } else {
            format!("{{{tex}}}")
        }
    }
}

/// The thin space Typst puts before a differential (`f dif x`), unless the differential
/// starts the group or follows an operator.
fn differential_space(out: &mut Out) {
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
