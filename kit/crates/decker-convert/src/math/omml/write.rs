//! The walk of a formula's syntax tree, which writes each node as OMML.
//!
//! Typst's parser gives a tree of [`SyntaxNode`]s, each of a [`SyntaxKind`]: a letter
//! (`MathText`), a name (`MathIdent`), an attachment (`MathAttach`, as `x^2`), a call
//! (`FuncCall`, as `frac(a, b)`)… The [`Writer`] goes through it once, from the root,
//! and gives the OMML of each node as a `String`.
//!
//! Most nodes are written alone, but a big operator (`sum`) and a named operator (`sin`)
//! take the nodes after them as their operand, so a row of nodes is written by
//! [`Writer::sequence`], which looks ahead.

use decker_text::Color;
use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

use super::arguments::Arguments;
use super::elements::{fence, fraction, function, limits, nary, radical, scripts};
use super::symbols::{space, INTEGRALS, LIMITS, MOST_ARGUMENTS, NARY, OPERATORS, PLACEHOLDER, STOPS};
use super::{parse, xml, Definition, Lookup, OmmlError};
use crate::math::symbols::resolve;

/// How deep notations may be expanded inside one another before the expansion is taken
/// to never end.
const MOST_DEPTH: usize = 16;

/// The OMML of a whole formula, from the root of its syntax tree.
pub(super) fn formula(root: &SyntaxNode, notation: &Lookup) -> Result<String, OmmlError> {
    let mut writer =
        Writer { notation, style: Style::default(), arguments: vec![], depth: 0, aligning: false, unknown: vec![] };
    let children: Vec<&SyntaxNode> = root.children().collect();
    // `split` cuts the list at each line break, giving the lines as slices of it (views
    // into the list, not copies).
    let lines: Vec<&[&SyntaxNode]> = children
        .split(|node| node.kind() == SyntaxKind::Linebreak)
        .filter(|line| line.iter().any(|node| !is_space(node)))
        .collect();
    let out = if lines.len() > 1 {
        let mut rows = String::new();
        for line in lines {
            writer.aligning = true;
            // `?` after a call that may fail returns its error at once to our caller.
            rows += &format!("<m:e>{}</m:e>", writer.sequence(line)?);
        }
        format!("<m:eqArr>{rows}</m:eqArr>")
    } else {
        writer.sequence(&children)?
    };
    if !writer.unknown.is_empty() {
        return Err(OmmlError::Unknown(writer.unknown));
    }
    Ok(out)
}

/// How the letters of a run are set.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Style {
    /// OMML's `m:sty`: `p` upright, `b` bold, `bi` bold italic, `i` italic; `None` for
    /// Word's default (letters italic, digits upright).
    pub(super) form: Option<&'static str>,
    /// OMML's `m:scr`: `double-struck`, `script`, `fraktur`, `sans-serif`, `monospace`.
    pub(super) alphabet: Option<&'static str>,
    /// The color of the letters, if they have one.
    pub(super) color: Option<Color>,
}

/// Writes the nodes of a formula as OMML, keeping what the nodes around a node change.
///
/// `'a` is the lifetime of the lookup of notations: the writer only borrows it, and
/// the compiler checks that the writer does not outlive it.
pub(super) struct Writer<'a> {
    /// The notations of the document.
    pub(super) notation: &'a Lookup,
    /// The style of the letters, set by `bold(…)`, `bb(…)` and the like around them.
    pub(super) style: Style,
    /// The arguments of the notations being expanded, already written, innermost last.
    pub(super) arguments: Vec<Vec<String>>,
    /// How many notations are being expanded inside one another.
    pub(super) depth: usize,
    /// Whether the alignment points are kept: in the lines of a formula of several.
    pub(super) aligning: bool,
    /// The names neither Typst nor the document knows, each once, to be reported all
    /// together at the end rather than one at a time.
    pub(super) unknown: Vec<String>,
}

/// Whether a node is a space, which OMML does not write: Word spaces a formula itself.
pub(super) fn is_space(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::Space
}

/// The name of an identifier, or of what a call calls.
pub(super) fn name_of(node: &SyntaxNode) -> Option<String> {
    match node.kind() {
        SyntaxKind::MathIdent | SyntaxKind::FieldAccess => Some(node.clone().into_text().to_string()),
        SyntaxKind::FuncCall => node.children().next().map(|callee| callee.clone().into_text().to_string()),
        _ => None,
    }
}

/// A node without the groups that only hold it: `(x)` is `x` for what it is.
pub(super) fn sole(node: &SyntaxNode) -> &SyntaxNode {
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

/// The only character of a text, if it has exactly one.
fn single(text: &str) -> Option<char> {
    let mut characters = text.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => Some(character),
        _ => None,
    }
}

/// The text of a string in quotes (`"if"`), without its quotes.
pub(super) fn string(node: &SyntaxNode) -> String {
    node.cast::<ast::Str>().map(|text| text.get().to_string()).unwrap_or_default()
}

// The methods of the writer, whatever the lifetime of its lookup (`'_`).
impl Writer<'_> {
    /// A run of text in the current style.
    pub(super) fn run(&self, text: &str) -> String {
        self.run_as(text, self.style)
    }

    /// A run of text in a given style; nothing for no text.
    pub(super) fn run_as(&self, text: &str, style: Style) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut properties = String::new();
        if let Some(alphabet) = style.alphabet {
            properties += &format!("<m:scr m:val=\"{alphabet}\"/>");
        }
        if let Some(form) = style.form {
            properties += &format!("<m:sty m:val=\"{form}\"/>");
        }
        if !properties.is_empty() {
            properties = format!("<m:rPr>{properties}</m:rPr>");
        }
        if let Some(color) = style.color {
            let color = crate::docx::markup::color(color);
            properties += &format!(
                "<w:rPr><w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/><w:color w:val=\"{color}\"/></w:rPr>"
            );
        }
        format!("<m:r>{properties}<m:t xml:space=\"preserve\">{}</m:t></m:r>", xml(text))
    }

    /// A run of upright letters, as the name of an operator; bold stays bold.
    pub(super) fn upright(&self, text: &str) -> String {
        let form = if self.style.form == Some("b") { "b" } else { "p" };
        self.run_as(text, Style { form: Some(form), alphabet: None, ..self.style })
    }

    /// Text that is not math (`"if"`), set as in the paragraph around.
    pub(super) fn text(&self, text: &str) -> String {
        format!("<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>", xml(text))
    }

    /// Notes a name nobody knows, once.
    pub(super) fn unknown(&mut self, name: &str) {
        if !self.unknown.iter().any(|known| known == name) {
            self.unknown.push(name.to_string());
        }
    }

    /// Whether a name is a notation of the document, which hides Typst's of that name.
    pub(super) fn is_notation(&self, name: &str) -> bool {
        (self.notation)(name).is_some()
    }

    /// A group of nodes (`(a + b)` as the numerator of `(a + b)/c`), or one node.
    pub(super) fn group(&mut self, node: &SyntaxNode) -> Result<String, OmmlError> {
        match node.kind() {
            SyntaxKind::Math => {
                let children: Vec<&SyntaxNode> = node.children().collect();
                self.sequence(&children)
            }
            _ => self.sequence(&[node]),
        }
    }

    /// A group written with a style for its letters, the style around coming back after.
    pub(super) fn styled(&mut self, style: Style, node: &SyntaxNode) -> Result<String, OmmlError> {
        // `std::mem::replace` puts the new style in and gives back the old one.
        let before = std::mem::replace(&mut self.style, style);
        let out = self.group(node);
        self.style = before;
        out
    }

    /// The character(s) of a node that is one symbol (`alpha`, `<=`, `x`).
    pub(super) fn symbol_of(&self, node: &SyntaxNode) -> Option<String> {
        let node = sole(node);
        match node.kind() {
            SyntaxKind::MathText | SyntaxKind::Text => Some(node.text().to_string()),
            SyntaxKind::MathShorthand => node.cast::<ast::MathShorthand>().map(|s| s.get().to_string()),
            SyntaxKind::Escape => node.cast::<ast::Escape>().map(|e| e.get().to_string()),
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => {
                let name = node.clone().into_text();
                if self.is_notation(&name) {
                    return None;
                }
                resolve(&name).map(str::to_string)
            }
            SyntaxKind::Str => Some(string(node)),
            _ => None,
        }
    }

    /// The base of a node: the `x` of `x_i^2`, or the node itself.
    fn base_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
        match node.kind() {
            SyntaxKind::MathAttach => Some(node.cast::<ast::MathAttach>()?.base().to_untyped()),
            _ => Some(node),
        }
    }

    /// The big operator a node is, alone or with its limits.
    pub(super) fn nary(&self, node: &SyntaxNode) -> Option<String> {
        let symbol = self.symbol_of(Self::base_of(node)?)?;
        single(&symbol).filter(|character| NARY.contains(*character)).map(|_| symbol)
    }

    /// The named operator a node is, alone or with scripts.
    pub(super) fn operator(&self, node: &SyntaxNode) -> Option<String> {
        let base = sole(Self::base_of(node)?);
        if base.kind() != SyntaxKind::MathIdent {
            return None;
        }
        let name = base.clone().into_text().to_string();
        (!self.is_notation(&name) && OPERATORS.contains(&name.as_str())).then_some(name)
    }

    /// Whether a node ends the operand of a big operator.
    fn stops(&self, node: &SyntaxNode) -> bool {
        match node.kind() {
            SyntaxKind::MathAlignPoint | SyntaxKind::Linebreak => true,
            SyntaxKind::MathText | SyntaxKind::MathShorthand | SyntaxKind::MathIdent | SyntaxKind::FieldAccess => self
                .symbol_of(node)
                .is_some_and(|symbol| single(&symbol).is_some_and(|character| STOPS.contains(character))),
            _ => false,
        }
    }

    /// A row of nodes: each written in turn, an operator taking its operand from those
    /// after it.
    ///
    /// `&[&SyntaxNode]` is a *slice*: a view of part of a list, here of the nodes.
    pub(super) fn sequence(&mut self, nodes: &[&SyntaxNode]) -> Result<String, OmmlError> {
        let mut out = String::new();
        let mut index = 0;
        while index < nodes.len() {
            let node = nodes[index];
            index += 1;
            match node.kind() {
                SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen => {}
                SyntaxKind::Str => out += &self.spaced_text(nodes, index, !out.is_empty()),
                _ => {
                    if let Some(symbol) = self.nary(node) {
                        // The operand: what follows, up to the next relation or sum.
                        let start = index;
                        while index < nodes.len() && !self.stops(nodes[index]) {
                            index += 1;
                        }
                        let operand = self.sequence(&nodes[start..index])?;
                        out += &self.big(node, &symbol, &operand)?;
                    } else if let Some(name) = self.operator(node) {
                        let (written, next) = self.operator_and_operand(nodes, index, node, &name)?;
                        out += &written;
                        index = next;
                    } else {
                        out += &self.node(node)?;
                    }
                }
            }
        }
        Ok(out)
    }

    /// A text in quotes in a row, the node before `next`, with the spaces of the source
    /// around it kept: Typst keeps them, and `x "if" y` would otherwise read `xify`. Beside a space that the
    /// formula names (`2 thin "m/s"`) there is none: Typst sets that one alone.
    fn spaced_text(&self, nodes: &[&SyntaxNode], next: usize, after_something: bool) -> String {
        let text = string(nodes[next - 1]);
        let named = |node: &SyntaxNode| {
            let name = node.clone().into_text();
            node.kind() == SyntaxKind::MathIdent && !self.is_notation(&name) && space(&name).is_some()
        };
        let clear = |at: usize| nodes.get(at).is_some_and(|node| !named(sole(node)));
        let before = next >= 3 && is_space(nodes[next - 2]) && after_something && clear(next - 3);
        let after = nodes.get(next).is_some_and(|node| is_space(node)) && clear(next + 1);
        let (before, after) = (before && !text.starts_with(' '), after && !text.ends_with(' '));
        self.text(&format!("{}{text}{}", if before { " " } else { "" }, if after { " " } else { "" }))
    }

    /// A named operator (`node`, called `name`) and, if a term follows it, that term as
    /// its operand; with the index of the node after them.
    fn operator_and_operand(
        &mut self,
        nodes: &[&SyntaxNode],
        index: usize,
        node: &SyntaxNode,
        name: &str,
    ) -> Result<(String, usize), OmmlError> {
        let mut next = index;
        while next < nodes.len() && is_space(nodes[next]) {
            next += 1;
        }
        let takes = nodes.get(next).is_some_and(|following| {
            !self.stops(following) && self.nary(following).is_none() && following.kind() != SyntaxKind::MathPrimes
        });
        let name = self.function_name(node, name)?;
        if !takes {
            return Ok((name, index));
        }
        let operand = self.sequence(&nodes[next..next + 1])?;
        Ok((function(&name, &operand), next + 1))
    }

    /// The limits (or scripts) of an attachment: its bottom and its top, written.
    pub(super) fn attachments(&mut self, node: &SyntaxNode) -> Result<(Option<String>, Option<String>), OmmlError> {
        let Some(attach) = node.cast::<ast::MathAttach>() else { return Ok((None, None)) };
        // `transpose` turns "maybe a result" into "a result of maybe", so that `?` can
        // pass an error on.
        let bottom = attach.bottom().map(|bottom| self.group(bottom.to_untyped())).transpose()?;
        let top = attach.top().map(|top| self.group(top.to_untyped())).transpose()?;
        Ok((bottom, top))
    }

    /// A big operator with its limits and its operand.
    fn big(&mut self, node: &SyntaxNode, symbol: &str, operand: &str) -> Result<String, OmmlError> {
        let (bottom, top) = self.attachments(node)?;
        let integral = symbol.chars().all(|character| INTEGRALS.contains(character));
        Ok(nary(symbol, integral, bottom.as_deref(), top.as_deref(), operand))
    }

    /// The name of an operator, with its limits or scripts.
    pub(super) fn function_name(&mut self, node: &SyntaxNode, name: &str) -> Result<String, OmmlError> {
        let shown = match name {
            "liminf" => "lim inf",
            "limsup" => "lim sup",
            name => name,
        };
        let base = self.upright(shown);
        let (bottom, top) = self.attachments(node)?;
        if LIMITS.contains(&name) {
            return Ok(limits(base, bottom.as_deref(), top.as_deref()));
        }
        Ok(scripts(&base, bottom.as_deref(), top.as_deref()))
    }

    /// One node, which takes nothing from those after it.
    fn node(&mut self, node: &SyntaxNode) -> Result<String, OmmlError> {
        Ok(match node.kind() {
            SyntaxKind::Math => self.group(node)?,
            SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::Linebreak => String::new(),
            SyntaxKind::MathText | SyntaxKind::Text => self.letters(node.text())?,
            SyntaxKind::MathIdent | SyntaxKind::FieldAccess => self.name(&node.clone().into_text())?,
            SyntaxKind::MathShorthand | SyntaxKind::Escape => {
                self.run(&self.symbol_of(node).ok_or_else(|| refusal("a symbol was expected"))?)
            }
            SyntaxKind::Str => self.text(&string(node)),
            SyntaxKind::MathAlignPoint if self.aligning => "<m:r><m:t>&amp;</m:t></m:r>".to_string(),
            SyntaxKind::MathAlignPoint => String::new(),
            SyntaxKind::MathPrimes => self.run(&"′".repeat(node.children().count())),
            SyntaxKind::MathDelimited => self.delimited(node)?,
            SyntaxKind::MathAttach => self.attach(node)?,
            SyntaxKind::MathFrac => {
                let frac: ast::MathFrac = node.cast().ok_or_else(|| refusal("a fraction was expected"))?;
                let numerator = self.group(frac.num().to_untyped())?;
                let denominator = self.group(frac.denom().to_untyped())?;
                fraction(&numerator, &denominator, true)
            }
            SyntaxKind::MathRoot => {
                let root: ast::MathRoot = node.cast().ok_or_else(|| refusal("a root was expected"))?;
                let radicand = self.group(root.radicand().to_untyped())?;
                let index = root.index().map(|index| self.run(&index.to_string()));
                radical(index.as_deref(), &radicand)
            }
            SyntaxKind::FuncCall => self.call(node)?,
            SyntaxKind::Hash => return Err(refusal("embedded code (#…) cannot be converted for Word")),
            kind => return Err(OmmlError::Unconvertible(format!("{} cannot be converted for Word", kind.name()))),
        })
    }

    /// Letters and digits, in which a placeholder stands for an argument of the notation
    /// being expanded; a hyphen is a minus sign.
    fn letters(&self, text: &str) -> Result<String, OmmlError> {
        let mut out = String::new();
        let mut plain = String::new();
        for character in text.chars() {
            match (character as u32).checked_sub(PLACEHOLDER).filter(|index| *index < MOST_ARGUMENTS) {
                Some(index) => {
                    out += &self.run(&plain);
                    plain.clear();
                    let argument = self.arguments.last().and_then(|arguments| arguments.get(index as usize));
                    out += argument.ok_or_else(|| refusal("an argument of a notation is missing"))?;
                }
                None => plain.push(if character == '-' { '−' } else { character }),
            }
        }
        Ok(out + &self.run(&plain))
    }

    /// A name alone: a notation, a space, a differential, an operator or a symbol.
    fn name(&mut self, name: &str) -> Result<String, OmmlError> {
        if let Some(definition) = (self.notation)(name) {
            if definition.arguments > 0 {
                return Err(takes(name, definition.arguments));
            }
            return self.expand(name, &definition, vec![]);
        }
        if let Some(space) = space(name) {
            // As a text (`nor`): LibreOffice leaves out a space that is alone in a run of math.
            return Ok(format!("<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">{space}</m:t></m:r>"));
        }
        match name {
            "dif" => return Ok(self.upright("d")),
            "Dif" => return Ok(self.upright("D")),
            _ => {}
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

    /// A notation replaced by its definition, given its arguments already written.
    pub(super) fn expand(
        &mut self,
        name: &str,
        definition: &Definition,
        arguments: Vec<String>,
    ) -> Result<String, OmmlError> {
        if self.depth > MOST_DEPTH {
            return Err(OmmlError::Recursive(name.to_string()));
        }
        let source = with_placeholders(&definition.source);
        let root = parse(&source).map_err(|message| OmmlError::InvalidNotation { name: name.to_string(), message })?;
        self.depth += 1;
        self.arguments.push(arguments);
        // A notation's own alignment points mean nothing in the formula that uses it.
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

    /// The character of a delimiter, as `(` or `angle.l`.
    pub(super) fn delimiter(&self, node: &SyntaxNode) -> String {
        self.symbol_of(node).unwrap_or_else(|| node.clone().into_text().to_string())
    }

    /// Content between delimiters that grow with it: `(a/b)`, `[x]`.
    fn delimited(&mut self, node: &SyntaxNode) -> Result<String, OmmlError> {
        let children: Vec<&SyntaxNode> = node.children().filter(|child| !is_space(child)).collect();
        // A *slice pattern*: the first node, the last, and those between (`..`).
        let [open, body @ .., close] = children.as_slice() else {
            return Err(refusal("delimiters without content"));
        };
        let all: Vec<&SyntaxNode> = node.children().collect();
        // The body with its spaces, for the texts in it.
        let inner = if all.len() >= 2 { &all[1..all.len() - 1] } else { body };
        let content = self.sequence(inner)?;
        Ok(fence(&self.delimiter(open), &[content], &self.delimiter(close), ""))
    }

    /// A base with scripts or limits: `x_i^2`, `x'`, `limits(sum)_(i)`, `sum_i`, `lim_x`.
    fn attach(&mut self, node: &SyntaxNode) -> Result<String, OmmlError> {
        let attach: ast::MathAttach = node.cast().ok_or_else(|| refusal("an attachment was expected"))?;
        let base_node = attach.base().to_untyped();
        let primes: usize = node
            .children()
            .filter(|child| child.kind() == SyntaxKind::MathPrimes)
            .map(|primes| primes.children().count())
            .sum();
        let (bottom, top) = self.attachments(node)?;
        let sole_base = sole(base_node);
        if sole_base.kind() == SyntaxKind::FuncCall {
            let name = name_of(sole_base).unwrap_or_default();
            if (name == "limits" || name == "scripts") && !self.is_notation(&name) {
                let arguments = sole_base.children().nth(1).ok_or_else(|| refusal("a call without arguments"))?;
                let arguments = Arguments::read(&name, arguments)?;
                let out = self.group(arguments.one(&name)?)?;
                if name == "scripts" {
                    return Ok(scripts(&out, bottom.as_deref(), top.as_deref()));
                }
                return Ok(limits(out, bottom.as_deref(), top.as_deref()));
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
}

/// The source of a definition, its `#1`, `#2`… replaced by placeholders: private
/// characters the parser takes as letters, so the definition parses as a formula.
fn with_placeholders(source: &str) -> String {
    let mut out = String::new();
    let mut characters = source.chars().peekable();
    while let Some(character) = characters.next() {
        match (character, characters.peek().and_then(|next| next.to_digit(10))) {
            ('#', Some(digit)) if digit >= 1 => {
                characters.next();
                out.push(' ');
                out.push(char::from_u32(PLACEHOLDER + digit - 1).unwrap_or(' '));
                out.push(' ');
            }
            _ => out.push(character),
        }
    }
    out
}

/// The error of something that cannot be written for Word, from its message.
pub(super) fn refusal(message: &str) -> OmmlError {
    OmmlError::Unconvertible(message.to_string())
}

/// The error of a notation called with the wrong number of arguments.
pub(super) fn takes(name: &str, arguments: usize) -> OmmlError {
    OmmlError::Unconvertible(format!("the notation {name} takes {arguments} argument(s)"))
}
