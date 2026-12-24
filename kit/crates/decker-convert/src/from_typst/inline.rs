//! The texts of a Typst document: each element is written as decker's inline Markdown
//! (`*strong*` is `**strong**`, `#footnote[…]` is `^[…]`), and the whole is read by
//! [`decker_text::markdown::read`], which gives the text with its styles, notes,
//! formulas, citations and cross-references.
//!
//! `@x` is a cross-reference when `x` labels something in the source, and a citation of
//! the work `x` otherwise, as Typst has it; a citation is written in brackets, as Typst
//! prints `@x` between parentheses.

use typst_syntax::ast::{self, AstNode};

use decker_text::markdown;
use decker_text::Text;

use super::{arguments, callee, named, source_of, string, Importer};

/// The characters decker's Markdown reads as markup: written with a backslash before
/// them, they are themselves.
const MARKUP: &str = "\\*~^[]$@`<_";

/// The functions that make a part of a text, not a block.
const INLINE_CALLS: [&str; 17] = [
    "strong",
    "emph",
    "underline",
    "strike",
    "smallcaps",
    "super",
    "sub",
    "highlight",
    "footnote",
    "link",
    "cite",
    "ref",
    "text",
    "box",
    "h",
    "linebreak",
    "lower",
];

/// Whether an element of markup is part of a text rather than a block by itself.
pub(super) fn is_inline(expr: ast::Expr) -> bool {
    match expr {
        ast::Expr::Text(_)
        | ast::Expr::Space(_)
        | ast::Expr::Linebreak(_)
        | ast::Expr::Escape(_)
        | ast::Expr::Shorthand(_)
        | ast::Expr::SmartQuote(_)
        | ast::Expr::Strong(_)
        | ast::Expr::Emph(_)
        | ast::Expr::Link(_)
        | ast::Expr::Label(_)
        | ast::Expr::Ref(_)
        | ast::Expr::Ident(_)
        | ast::Expr::FieldAccess(_) => true,
        ast::Expr::Raw(raw) => !raw.block(),
        ast::Expr::Equation(equation) => !equation.block(),
        ast::Expr::FuncCall(call) => {
            let name = callee(call);
            INLINE_CALLS.contains(&name.as_str())
                || super::exported::is_inline(&name)
                || (name == "quote" && !is_block_quote(call))
        }
        _ => false,
    }
}

/// Whether a call of `quote` makes a block, `#quote(block: true)[…]`.
fn is_block_quote(call: ast::FuncCall) -> bool {
    named(&arguments(call).1, "block").is_some_and(|value| source_of(value.to_untyped()) == "true")
}

/// Characters as decker's Markdown, a backslash before each that would be markup.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if MARKUP.contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

/// Markdown between two signs, `**…**`, with the spaces at the ends of the inside put
/// outside, where Markdown wants them.
fn wrapped(inside: &str, open: &str, close: &str) -> String {
    let trimmed = inside.trim();
    if trimmed.is_empty() {
        return inside.to_string();
    }
    let before = if inside.starts_with(char::is_whitespace) { " " } else { "" };
    let after = if inside.ends_with(char::is_whitespace) { " " } else { "" };
    format!("{before}{open}{trimmed}{close}{after}")
}

impl Importer<'_> {
    /// The text of elements of markup.
    pub(super) fn text_of(&mut self, exprs: &[ast::Expr]) -> Text {
        let source = self.markdown(exprs);
        markdown::read(source.trim(), &self.names)
    }

    /// Elements of markup as decker's inline Markdown.
    pub(super) fn markdown(&mut self, exprs: &[ast::Expr]) -> String {
        let mut out = String::new();
        for expr in exprs {
            self.element(*expr, &mut out);
        }
        out
    }

    /// The Markdown of the content in brackets among the arguments of a call.
    fn content(&mut self, positional: &[ast::Expr]) -> String {
        let markup = positional.iter().rev().find_map(|expr| match expr {
            ast::Expr::ContentBlock(block) => Some(block.body()),
            _ => None,
        });
        let exprs: Vec<ast::Expr> = markup.map(|markup| markup.exprs().collect()).unwrap_or_default();
        self.markdown(&exprs)
    }

    /// Writes one element of a text.
    fn element(&mut self, expr: ast::Expr, out: &mut String) {
        match expr {
            ast::Expr::Text(text) => out.push_str(&escaped(text.get())),
            ast::Expr::Space(_) | ast::Expr::Parbreak(_) => out.push(' '),
            ast::Expr::Linebreak(_) => out.push_str("<br>"),
            ast::Expr::Escape(escape) => out.push_str(&escaped(&escape.get().to_string())),
            ast::Expr::Shorthand(shorthand) => out.push(shorthand.get()),
            ast::Expr::SmartQuote(quote) => {
                // A quote after a letter closes; one elsewhere opens.
                let closing = out.chars().last().is_some_and(|c| !c.is_whitespace() && !"([".contains(c));
                let character = match (quote.double(), closing) {
                    (true, false) => '“',
                    (true, true) => '”',
                    (false, false) => '‘',
                    (false, true) => '’',
                };
                out.push(character);
            }
            ast::Expr::Strong(strong) => {
                let inside = self.markdown(&strong.body().exprs().collect::<Vec<_>>());
                out.push_str(&wrapped(&inside, "**", "**"));
            }
            ast::Expr::Emph(emph) => {
                let inside = self.markdown(&emph.body().exprs().collect::<Vec<_>>());
                out.push_str(&wrapped(&inside, "*", "*"));
            }
            ast::Expr::Raw(raw) => out.push_str(&code_span(raw)),
            ast::Expr::Link(link) => out.push_str(&format!("[{}]({})", escaped(link.get()), link.get())),
            ast::Expr::Ref(reference) => self.reference(reference, out),
            ast::Expr::Equation(equation) => {
                out.push_str(&format!("${}$", source_of(equation.body().to_untyped()).trim()));
            }
            ast::Expr::Label(label) => {
                let message = format!("The label <{}> is on unsupported content: it was left out.", label.get());
                self.report("typst.label", self.line(label.span()), message);
            }
            ast::Expr::FuncCall(call) => self.inline_call(call, out),
            ast::Expr::ContentBlock(block) => {
                let inside = self.markdown(&block.body().exprs().collect::<Vec<_>>());
                out.push_str(&inside);
            }
            other => self.as_text(other.to_untyped(), out),
        }
    }

    /// `@x`, or `@x[supplement]`: a cross-reference to a label of the source, or a
    /// citation, whose supplement is its locator.
    fn reference(&mut self, reference: ast::Ref, out: &mut String) {
        let target = reference.target();
        let supplement = reference.supplement().map(|block| self.markdown(&block.body().exprs().collect::<Vec<_>>()));
        if self.names.labels.contains(target) {
            if supplement.is_some() {
                let message = "The custom word of a cross-reference was left out: decker writes the word \
                 itself."
                    .to_string();
                self.mention("supplement", "typst.supplement", self.line(reference.span()), message);
            }
            out.push_str(&format!("@{target}"));
            return;
        }
        match supplement {
            Some(locator) => out.push_str(&format!("[@{target}, {}]", locator.trim())),
            None => out.push_str(&format!("[@{target}]")),
        }
    }

    /// A call in a text: a style, a note, a link, a citation.
    fn inline_call(&mut self, call: ast::FuncCall, out: &mut String) {
        let name = callee(call);
        let (positional, args) = arguments(call);
        let markdown = match name.as_str() {
            "strong" => wrapped(&self.content(&positional), "**", "**"),
            "emph" => wrapped(&self.content(&positional), "*", "*"),
            "strike" => wrapped(&self.content(&positional), "~~", "~~"),
            "super" => wrapped(&self.content(&positional), "^", "^"),
            "sub" => wrapped(&self.content(&positional), "~", "~"),
            "underline" => format!("[{}]{{.underline}}", self.content(&positional).trim()),
            "smallcaps" => format!("[{}]{{.smallcaps}}", self.content(&positional).trim()),
            "highlight" => match color(&args) {
                Some(color) => format!("[{}]{{highlight=\"{color}\"}}", self.content(&positional)),
                None => format!("[{}]{{.mark}}", self.content(&positional).trim()),
            },
            "footnote" => format!("^[{}]", self.content(&positional).trim()),
            "quote" => format!("“{}”", self.content(&positional).trim()),
            "linebreak" => "<br>".to_string(),
            "h" => " ".to_string(),
            "link" => {
                let target = positional.first().copied().and_then(string).unwrap_or_default();
                let words = self.content(&positional);
                let words = if words.trim().is_empty() { escaped(&target) } else { words.trim().to_string() };
                format!("[{words}]({target})")
            }
            "cite" => cite(&positional, &args),
            "ref" => match positional.first() {
                Some(ast::Expr::Label(label)) if matches!(named(&args, "supplement"), Some(ast::Expr::None(_))) => {
                    format!("-@{}", label.get())
                }
                Some(ast::Expr::Label(label)) => format!("@{}", label.get()),
                _ => return self.as_text(call.to_untyped(), out),
            },
            "text" => self.text_call(call, &positional, &args),
            // decker's own boxes hold a citation, a page, an acronym: a style is not lost.
            "box" if args.is_empty() && self.exported => match citations(&positional) {
                Some(cited) => cited,
                None => self.inside(&positional),
            },
            "box" | "lower" => {
                let message = format!("The styles of #{name} were left out: the text is kept.");
                self.mention(&format!("call {name}"), "typst.styles", self.line(call.span()), message);
                self.content(&positional)
            }
            _ => match self.decker_inline(&name, call) {
                Some(markdown) => markdown,
                None => return self.as_text(call.to_untyped(), out),
            },
        };
        out.push_str(&markdown);
    }

    /// `#text(lang: "fr", region: "CA")[words]`: the words in their language, as a span. The
    /// other arguments of `text` (size, color) are styles decker's text does not take from
    /// here: they are left out, and noted.
    fn text_call(&mut self, call: ast::FuncCall, positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> String {
        if let ([(name, _)], Some(color)) = (args, color(args)) {
            if name == "fill" {
                return format!("[{}]{{color=\"{color}\"}}", self.content(positional));
            }
        }
        if args.iter().any(|(name, _)| name != "lang" && name != "region") {
            let message = "The styles of #text were left out: the text is kept.".to_string();
            self.mention("call text", "typst.styles", self.line(call.span()), message);
        }
        let words = self.content(positional);
        let in_force = self.language_in_force();
        match self.text_language(args, &in_force) {
            Some(tag) if !crate::languages::same(&tag, &in_force) => {
                wrapped(&words, "[", &format!("]{{lang=\"{tag}\"}}"))
            }
            _ => words,
        }
    }

    /// Keeps a part of a text decker cannot hold as its source, and reports it.
    fn as_text(&mut self, node: &typst_syntax::SyntaxNode, out: &mut String) {
        let source = source_of(node);
        let message = format!("Kept as text: {}.", source.lines().next().unwrap_or_default());
        self.report("typst.kept-as-text", self.line(node.span()), message);
        out.push_str(&escaped(&source));
    }
}

/// Several citations side by side, `[#cite(<a>)#cite(<b>)]`, as one: `[@a; @b]`.
fn citations(positional: &[ast::Expr]) -> Option<String> {
    let [ast::Expr::ContentBlock(block)] = positional else { return None };
    let mut cited = Vec::new();
    for expr in block.body().exprs() {
        let ast::Expr::FuncCall(call) = expr else { return None };
        let (positional, args) = arguments(call);
        let one = (callee(call) == "cite").then(|| cite(&positional, &args))?;
        cited.push(one.strip_prefix('[')?.strip_suffix(']')?.to_string());
    }
    (cited.len() > 1).then(|| format!("[{}]", cited.join("; ")))
}

/// The color given as `fill: rgb("#c00000")` among the arguments of a call.
fn color(args: &[(String, ast::Expr)]) -> Option<String> {
    let Some(ast::Expr::FuncCall(call)) = named(args, "fill") else { return None };
    let value = arguments(call).0.first().copied().and_then(string)?;
    (callee(call) == "rgb" && value.starts_with('#')).then_some(value)
}

/// `#cite(<key>, supplement: [p. 3], form: "prose")` as a citation.
fn cite(positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> String {
    let key = match positional.first() {
        Some(ast::Expr::Label(label)) => label.get().to_string(),
        _ => String::new(),
    };
    let locator = match named(args, "supplement") {
        Some(ast::Expr::ContentBlock(block)) => source_of(block.body().to_untyped()).trim().to_string(),
        _ => String::new(),
    };
    let form = named(args, "form").and_then(string).unwrap_or_default();
    match (form.as_str(), locator.is_empty()) {
        ("prose", true) => format!("@{key}"),
        ("prose", false) => format!("@{key} [{locator}]"),
        ("year", _) => format!("[-@{key}]"),
        (_, true) => format!("[@{key}]"),
        (_, false) => format!("[@{key}, {locator}]"),
    }
}

/// Code in a line, between enough backticks.
fn code_span(raw: ast::Raw) -> String {
    code_words(&raw.lines().map(|line| line.get().to_string()).collect::<Vec<_>>().join(" "))
}

/// Characters as code, between enough backticks.
pub(super) fn code_words(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{ticks}{pad}{text}{pad}{ticks}")
}
