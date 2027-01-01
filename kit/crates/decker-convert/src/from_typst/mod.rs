//! A Typst document written by hand read as a decker document.
//!
//! The source is parsed with Typst's own parser (`typst-syntax`) into a tree, and the
//! tree is read as decker's blocks: the markup of Typst is close to decker's own, and
//! its formulas are already Typst math, which decker keeps as they are.
//!
//! | Typst | decker |
//! |---|---|
//! | `= Title <sec:x>`, `#heading(level: 2)[…]` | a heading, with its label |
//! | text with `*strong*`, `_emph_`, `` `raw` ``, links, `#underline[…]`, `#footnote[…]` | a paragraph, with its styles and notes |
//! | `$x^2$`, `$ E = m c^2 $ <eq:x>` | a formula in the line; a displayed formula with its label |
//! | `- item`, `+ item`, `/ Term: description` | list items; a term in bold |
//! | ```` ```python … ``` ```` | code |
//! | `#figure(image("tank.png", width: 60%), caption: […]) <fig:x>` | a figure |
//! | `#table(columns: 2, table.header[…][…], […], […])`, in a figure or not | a table |
//! | `@x`, `@key[p. 3]`, `#cite(<key>)` | a cross-reference when `x` labels something, a citation otherwise |
//! | `#bibliography("refs.bib")`, `#outline()` | the bibliography and its place; the table of contents |
//! | `#set document(title: …, author: …)`, `#set text(lang: …)` | the title block |
//! | what decker exports: `#decker.table-block(…)`, `#decker.acronym("dns")` | what it was written from |
//! | `#quote(block: true)[…]`, `#theorem[…]`, `#proof[…]`, `#pagebreak()` | a quotation, a theorem, a page break |
//!
//! **Nothing is lost.** Anything else at the level of the blocks (a `#let`, a `#show`
//! rule, another `#set`, a call of a function of the document) is kept as a block of raw
//! Typst, which decker typesets as it is, and noted. In a text, what decker cannot hold
//! is kept as its source, and reported.
//!
//! A file that `#include "chapters/tank.typ"` names is read in its place, and a chapter in it keeps a
//! file of its own (`included.rs`, `../chapters.rs`).
//!
//! The modules are read in this order: this file (the interface and what the others
//! share), `blocks.rs` (the markup, block by block), `calls.rs` (the functions that make
//! blocks: figures, tables…), `exported.rs` (the functions of decker's own template), `cited.rs` (its citations), `inline.rs` (the texts, written as decker's Markdown and
//! read by [`decker_text::markdown`]).

mod blocks;
mod calls;
mod cited;
mod exported;
mod included;
mod inline;
mod languages;

use std::collections::BTreeSet;
use std::path::Path;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{Source, SyntaxKind, SyntaxNode};

use decker_doc::{BlockAttrs, BlockKind, Diagnostic, Document, Place};
use decker_science::notations::NOTATIONS_MODULE;
use decker_text::markdown::Names;
use decker_text::Text;
use decker_typeset::DEFINITIONS_FILE;

use crate::chapters::Chapters;
use crate::{ConvertError, Imported};

/// What the functions of this module share while a document is read.
struct Importer<'a> {
    /// The source, which maps a node of the tree to its place.
    source: &'a Source,
    /// The name of the source file, for the diagnostics.
    file: &'a str,
    /// The document being built: its title block.
    document: Document,
    /// Its blocks, in order, before they are given to the document.
    blocks: Vec<(BlockAttrs, BlockKind)>,
    /// The labels of the source: `@x` is a cross-reference when `x` is one of them.
    names: Names,
    /// Whether the source numbers its formulas (`#set math.equation(numbering: …)`).
    numbered_equations: bool,
    /// Whether the last block was raw Typst kept as it is: the next one joins it.
    after_raw: bool,
    /// The language of the blocks being read when it is not the document's: inside a
    /// `#text(lang: …)[…]` or after a `#set text` in a content block.
    block_language: Option<String>,
    /// How many content blocks the reading is inside of.
    scope: usize,
    /// The language a `#set text` gave inside the content block being read, and the rank of
    /// the first block it holds for.
    scope_language: Option<(usize, String)>,
    /// The rank of the block a label after it is for, when the last ones only continue it.
    owner: Option<usize>,
    /// Whether decker exported the source: it starts by calling decker's template.
    exported: bool,
    /// Whether the rule that starts the appendices came: the next heading is the first.
    appendix_next: bool,
    /// What was already reported, so that each thing is said once.
    reported: BTreeSet<String>,
    /// The files `#include` put in the source.
    chapters: Chapters,
    /// What was not understood, and what was done instead.
    diagnostics: Vec<Diagnostic>,
}

/// Reads Typst source as a decker document. `file` is the name of the source, for the
/// diagnostics.
///
/// ```
/// let source = "#set document(title: [Waves])\n= Introduction <sec:intro>\n\
///               Deep *water*, see @sec:intro and @stokes1847.\n\n$ E = m c^2 $ <eq:one>\n";
/// let imported = decker_convert::from_typst::read(source, "main.typ");
/// assert_eq!(imported.document.meta.title.to_plain(), "Waves");
/// let written = decker_doc::format::write(&imported.document)?;
/// assert!(written.contains("# Introduction {#sec:intro}"));
/// assert!(written.contains("Deep **water**, see @sec:intro and [@stokes1847]."));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn read(source: &str, file: &str) -> Imported {
    read_with(source, file, &|_| None)
}

/// Reads a source as [`read`] does, with the files it includes, which `beside` gives by their names.
fn read_with(source: &str, file: &str, beside: &(dyn Fn(&str) -> Option<String> + Sync)) -> Imported {
    // Typst's parser calls itself for each level of nesting, so it is given much room, and
    // refused what would need more: a full stack ends the whole program.
    let imported = if is_too_deep(source) {
        None
    } else {
        std::thread::scope(|scope| {
            let reading = std::thread::Builder::new()
                .stack_size(ROOM)
                .spawn_scoped(scope, || read_within(source, file, beside))
                .ok()?;
            // A panic goes on in the caller, as if there were no thread.
            Some(reading.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
        })
    };
    imported.unwrap_or_else(|| kept_as_code(source, file))
}

/// The stack Typst's parser is given, in bytes. The system only takes what is used.
const ROOM: usize = 64 * 1024 * 1024;

/// How many levels a source may have, or how many signs that may each make one.
const DEEPEST: usize = 2_000;

/// Whether a source has more levels than there is room for: brackets in brackets, or a
/// paragraph with so many of the signs that nest (`*_^/`) that they may be levels.
fn is_too_deep(source: &str) -> bool {
    let (mut brackets, mut signs) = (0usize, 0usize);
    let mut last = ' ';
    for sign in source.chars() {
        match sign {
            '(' | '[' | '{' => brackets += 1,
            ')' | ']' | '}' => brackets = brackets.saturating_sub(1),
            '*' | '_' | '^' | '/' | '=' | '-' | '+' | '√' | '!' if sign != last => signs += 1,
            '\n' if last == '\n' => signs = 0,
            _ => {}
        }
        if brackets > DEEPEST || signs > 4 * DEEPEST {
            return true;
        }
        last = sign;
    }
    false
}

/// A source that is not read, as a block of code: nothing of it is lost, and it is said.
fn kept_as_code(source: &str, file: &str) -> Imported {
    let mut document = Document::new();
    let code = decker_doc::Code { source: source.to_string(), language: "typst".to_string(), caption: Text::new() };
    document.insert(usize::MAX, BlockAttrs::default(), BlockKind::Code(code));
    let place = Place::File { name: file.to_string(), line: None };
    let message = "The source is nested too deeply: it is kept as a block of code.".to_string();
    let diagnostics = vec![Diagnostic::warning("typst.nesting", place, message)];
    Imported { document, files: Vec::new(), made: Vec::new(), diagnostics }
}

/// Reads a source on the thread it is called on, which must have the room.
fn read_within(source: &str, file: &str, beside: &dyn Fn(&str) -> Option<String>) -> Imported {
    let (source, put) = included::put_in(source, beside);
    if is_too_deep(&source) {
        return kept_as_code(&source, file);
    }
    let source = Source::detached(source);
    let mut importer = Importer {
        source: &source,
        file,
        document: Document::new(),
        blocks: Vec::new(),
        names: Names { labels: labels(source.root()), ..Names::default() },
        numbered_equations: false,
        after_raw: false,
        block_language: None,
        scope: 0,
        scope_language: None,
        owner: None,
        exported: false,
        appendix_next: false,
        reported: BTreeSet::new(),
        chapters: Chapters::of(&put),
        diagnostics: Vec::new(),
    };
    for error in source.root().errors() {
        let message = format!("Could not read the Typst source: {}.", error.message);
        importer.report("typst.syntax", importer.line(error.span), message);
    }
    if let Some(markup) = source.root().cast::<ast::Markup>() {
        importer.numbered_equations = numbers_equations(markup);
        importer.markup(markup);
    }
    let exported = importer.exported;
    let mut document = std::mem::take(&mut importer.document);
    for (attrs, kind) in std::mem::take(&mut importer.blocks) {
        document.insert(usize::MAX, attrs, kind);
    }
    crate::chapters::name(&mut document);
    let mut files = crate::files::companions(&document);
    // A file of the same name in the document's folder is brought into it without an import.
    let imports = |name: &str| source.text().contains(&format!("#import \"{name}\""));
    files.extend(
        [NOTATIONS_MODULE, DEFINITIONS_FILE].into_iter().filter(|name| exported && imports(name)).map(String::from),
    );
    Imported { document, files, made: Vec::new(), diagnostics: importer.diagnostics }
}

/// Reads the Typst file `from` and writes the decker document in the folder `to`:
/// `document.md`, and beside it the pictures and the bibliographies, copied from the
/// folder of `from`.
///
/// # Errors
///
/// [`ConvertError::Io`] when `from` cannot be read or a file cannot be written;
/// [`ConvertError::Outside`] when a picture is named by a path that leads out of the
/// folder. A picture that is not there is not an error: it is a diagnostic.
pub fn import(from: &Path, to: &Path) -> Result<Imported, ConvertError> {
    let io = |source| ConvertError::Io { path: from.display().to_string(), source };
    let bytes = crate::files::source(from).map_err(io)?;
    let source = String::from_utf8_lossy(&bytes);
    let folder = from.parent().unwrap_or(Path::new("."));
    let name = from.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    // Only sources of Typst: any other file is not put in a text.
    let beside = |name: &str| {
        let path = crate::files::readable(folder, name).filter(|_| name.ends_with(".typ"))?;
        String::from_utf8(std::fs::read(path).ok()?).ok()
    };
    let mut imported = read_with(&source, &name, &beside);
    crate::files::bring(folder, to, &mut imported, "typst.missing-file", "Typst source")?;
    Ok(imported)
}

impl Importer<'_> {
    /// The number of the line, from 1, where a part of the source starts.
    fn line(&self, span: typst_syntax::Span) -> usize {
        let start = self.source.range(span).map_or(0, |range| range.start);
        self.source.lines().byte_to_line(start).map_or(1, |line| line + 1)
    }

    /// Notes something that was not understood, at the line of a part of the source.
    fn report(&mut self, code: &'static str, line: usize, message: String) {
        let place = Place::File { name: self.file.to_string(), line: Some(line) };
        self.diagnostics.push(Diagnostic::warning(code, place, message));
    }

    /// Notes something kept as it is, once for each `key`: a note, not a warning, since
    /// nothing is lost.
    fn mention(&mut self, key: &str, code: &'static str, line: usize, message: String) {
        if self.reported.insert(key.to_string()) {
            let place = Place::File { name: self.file.to_string(), line: Some(line) };
            self.diagnostics.push(Diagnostic::note(code, place, message));
        }
    }

    /// Adds a block.
    fn push(&mut self, kind: BlockKind) {
        self.after_raw = false;
        self.owner = None;
        self.blocks.push((BlockAttrs::default(), kind));
    }

    /// Keeps a part of the source as raw Typst, joined to the raw block before it when
    /// nothing came between them.
    fn keep(&mut self, node: &SyntaxNode) {
        let source = format!("#{}", source_of(node).trim_start_matches('#'));
        let inside = decker_typeset::raw_as_typed(&source).map(str::to_string);
        // A rule of a Typst file holds for all that follows it.
        let from_here = inside.is_none() && decker_typeset::only_sets(&source);
        let typst = inside.unwrap_or(source);
        if self.after_raw {
            if let Some((_, BlockKind::Raw(raw))) = self.blocks.last_mut() {
                raw.typst.push('\n');
                raw.typst.push_str(&typst);
                raw.from_here |= from_here;
                return;
            }
        }
        self.push(BlockKind::Raw(decker_doc::Raw { typst, from_here, ..decker_doc::Raw::default() }));
        self.after_raw = true;
        let message = "Unsupported content is kept as raw Typst: only Typst shows it.".to_string();
        self.mention("raw", "typst.raw", self.line(node.span()), message);
    }
}

/// The source text of a part of the tree.
fn source_of(node: &SyntaxNode) -> String {
    node.clone().into_text().to_string()
}

/// The source of a formula. decker exports a number with a decimal comma as `decker.decimal("0,2")`:
/// it comes back as it was typed.
fn formula_of(equation: ast::Equation) -> String {
    decker_typeset::formula_as_typed(source_of(equation.body().to_untyped()).trim())
}

/// The labels of a tree, `<x>` wherever it is, except where it only names something: in
/// `#cite(<x>)`, `x` is an entry.
fn labels(node: &SyntaxNode) -> BTreeSet<String> {
    if let Some(call) = node.cast::<ast::FuncCall>() {
        let names_only = ["cite", "ref", "link", "decker.page-of", "decker.in-parens", "decker.in-sentence"];
        if names_only.contains(&callee(call).as_str()) {
            return call.args().items().filter(|arg| !matches!(arg, ast::Arg::Pos(ast::Expr::Label(_)))).fold(
                BTreeSet::new(),
                |mut found, arg| {
                    found.extend(labels(arg.to_untyped()));
                    found
                },
            );
        }
    }
    let mut found = BTreeSet::new();
    if let Some(label) = node.cast::<ast::Label>() {
        found.insert(label.get().to_string());
    }
    for child in node.children() {
        found.extend(labels(child));
    }
    found
}

/// Whether the source numbers its formulas: `#set math.equation(numbering: …)` with a
/// numbering that is not `none`, at its top level.
fn numbers_equations(markup: ast::Markup) -> bool {
    markup.exprs().any(|expr| {
        let ast::Expr::SetRule(rule) = expr else { return false };
        let target = source_of(rule.target().to_untyped());
        target == "math.equation"
            && rule.args().items().any(|arg| match arg {
                ast::Arg::Named(named) => {
                    named.name().as_str() == "numbering" && source_of(named.expr().to_untyped()) != "none"
                }
                _ => false,
            })
    })
}

/// The name of the function a call calls: `figure`, `table.header`, `math.equation`.
fn callee(call: ast::FuncCall) -> String {
    source_of(call.callee().to_untyped())
}

/// The arguments of a call, positional and named.
fn arguments(call: ast::FuncCall) -> (Vec<ast::Expr>, Vec<(String, ast::Expr)>) {
    arguments_of(call.args())
}

/// Arguments, positional and named, as a call or a rule has them.
fn arguments_of(args: ast::Args) -> (Vec<ast::Expr>, Vec<(String, ast::Expr)>) {
    let mut positional = Vec::new();
    let mut named = Vec::new();
    for arg in args.items() {
        match arg {
            ast::Arg::Pos(expr) => positional.push(expr),
            ast::Arg::Named(pair) => named.push((pair.name().as_str().to_string(), pair.expr())),
            ast::Arg::Spread(_) => {}
        }
    }
    (positional, named)
}

/// The value of a named argument.
fn named<'a>(args: &[(String, ast::Expr<'a>)], name: &str) -> Option<ast::Expr<'a>> {
    args.iter().find(|(own, _)| own == name).map(|(_, expr)| *expr)
}

/// The value of a string, `"refs.bib"`.
fn string(expr: ast::Expr) -> Option<String> {
    match expr {
        ast::Expr::Str(text) => Some(text.get().to_string()),
        _ => None,
    }
}

/// A share of the width from a percentage, `60%`.
fn share(expr: ast::Expr) -> Option<f64> {
    match expr {
        ast::Expr::Numeric(numeric) => match numeric.get() {
            (value, ast::Unit::Percent) => Some(value / 100.0),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a node is only spaces.
fn is_space(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::Space
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;
