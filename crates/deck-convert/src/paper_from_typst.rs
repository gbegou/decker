//! Typst documents read into a written document.
//!
//! The markup becomes decker's structure: headings, paragraphs and their
//! styles, lists, equations (whose source is already Typst), figures,
//! tables, listings, quotations, theorems, labels, references, citations
//! and footnotes. The `set` and `show` rules, and the template a document
//! imports, become its layout as far as a layout says (see
//! [`deck_typst::paper::layout::from_template`]); the arguments of
//! `#show: template.with(…)` and `#set document(…)` its title block. The
//! files it `#include`s are read in their place. Anything else is kept as
//! a block of Typst, typeset as it is.

use std::path::{Path, PathBuf};

use deck_core::cite::Bibliography;
use deck_core::model::{Align, Paragraph, Run, Script};
use deck_core::paper::{Author, BlockKind, Panel, Paper};
use typst_syntax::ast::{self, AstNode, Expr};

use crate::paper_from_latex::LatexImport;

/// Reads the Typst document `typ` and writes it as a document folder in
/// `out` (which must not hold a document already).
pub fn import_document(typ: &Path, out: &Path) -> Result<LatexImport, String> {
    let bytes = std::fs::read(typ).map_err(|e| format!("{}: {e}", typ.display()))?;
    let source = String::from_utf8_lossy(&bytes);
    let dir = typ.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let import = read_typst(&source, dir)?;
    crate::paper_from_latex::save_import(&import, out)?;
    Ok(import)
}

/// Reads a Typst document whose files (pictures, bibliography, included
/// files, templates) are in `dir`.
pub fn read_typst(source: &str, dir: &Path) -> Result<LatexImport, String> {
    let root = typst_syntax::parse(source);
    if root.erroneous() && root.errors().len() > 20 {
        return Err("This does not look like Typst: it does not parse.".into());
    }
    let mut reader = Reader {
        endnotes: false,
        title_page: false,
        table_grid: false,
        dir: dir.to_path_buf(),
        paper: Paper::default(),
        files: vec![],
        written: vec![],
        warnings: vec![],
        rules: String::new(),
        lets: vec![],
        alone: true,
        templates: vec![],
        para: vec![],
        align: Align::Left,
        equations_numbered: numbers_equations(source),
        depth: 0,
        decker: source.starts_with("// Written with decker"),
    };
    reader.paper.layout.heading_numbers = false;
    reader.document(&root, dir);
    reader.flush();
    reader.finish();
    Ok(LatexImport {
        paper: reader.paper,
        notations: None,
        files: reader.files,
        written: reader.written,
        warnings: reader.warnings,
    })
}

/// Whether the document numbers its equations (`set math.equation(numbering: …)`).
fn numbers_equations(source: &str) -> bool {
    let squeezed: String = source.chars().filter(|c| !c.is_whitespace()).collect();
    squeezed.split("math.equation(numbering:").skip(1).any(|rest| !rest.starts_with("none"))
}

/// The style a piece of inline markup is in.
#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    smallcaps: bool,
    highlight: bool,
    script: Script,
    size: Option<f64>,
    color: Option<deck_core::model::Color>,
    font: Option<String>,
    /// A character style of the document's own.
    own: Option<String>,
}

impl Style {
    fn run(&self, text: impl Into<String>) -> Run {
        Run {
            text: text.into(),
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strike: self.strike,
            smallcaps: self.smallcaps,
            highlight: self.highlight,
            script: self.script,
            size: self.size,
            color: self.color,
            font: self.font.clone(),
            style: self.own.clone(),
            ..Run::default()
        }
    }
}

struct Reader {
    /// decker's endnotes are used (`#decker-endnote`).
    endnotes: bool,
    /// decker's title page.
    title_page: bool,
    /// A table ruled round its cells.
    table_grid: bool,
    dir: PathBuf,
    paper: Paper,
    files: Vec<(String, PathBuf)>,
    written: Vec<(String, String)>,
    warnings: Vec<String>,
    /// The `set` and `show` rules and the templates imported: the layout.
    rules: String,
    /// The definitions (`#let`, `#import`) the text may use.
    lets: Vec<(String, String)>,
    /// Whether the expression read is the last of its paragraph.
    alone: bool,
    /// The functions `#show:` applies to the document: templates, read
    /// as the layout rather than kept.
    templates: Vec<String>,
    /// The paragraph being read.
    para: Vec<Run>,
    align: Align,
    equations_numbered: bool,
    /// How deep in `#include`s.
    depth: usize,
    /// decker's own Typst project: the title block it prints is read back
    /// into the document's.
    decker: bool,
}

/// The source of a node, as written.
fn src<'a>(node: impl AstNode<'a>) -> String {
    node.to_untyped().clone().into_text().to_string()
}

/// A function's name: `figure`, `table.header`.
fn callee(call: ast::FuncCall) -> String {
    src(call.callee()).split_whitespace().collect()
}

/// A call's positional and named arguments.
fn arguments(call: ast::FuncCall) -> (Vec<Expr>, Vec<(String, Expr)>) {
    arguments_of(call.args())
}

fn named<'a>(args: &[(String, Expr<'a>)], name: &str) -> Option<Expr<'a>> {
    args.iter().rev().find(|(k, _)| k == name).map(|(_, e)| *e)
}

/// A string literal's value.
fn string(e: Expr) -> Option<String> {
    match e {
        Expr::Str(s) => Some(s.get().to_string()),
        _ => None,
    }
}

/// The markup of content: `[…]`, or a string.
fn content(e: Expr) -> Option<ast::Markup> {
    match e {
        Expr::ContentBlock(b) => Some(b.body()),
        _ => None,
    }
}

/// A label's name: `<key>`, `label("key")`, `"key"`.
fn label_name(e: Expr) -> String {
    match e {
        Expr::Label(l) => l.get().to_string(),
        Expr::Str(s) => s.get().to_string(),
        Expr::FuncCall(c) if callee(c) == "label" => {
            arguments(c).0.first().and_then(|e| string(*e)).unwrap_or_default()
        }
        other => src(other).trim().trim_start_matches('<').trim_end_matches('>').to_string(),
    }
}

/// A file named in the document: `/x` is from the project's root (the
/// main file's folder).
fn file_in(dir: &Path, file: &str) -> PathBuf {
    dir.join(file.trim_start_matches('/'))
}

/// The one thing wrapped in content, a `#block` or a `#box`
/// (`[#block(width: 80%)[#image(…)]]`), and the width given there.
fn unwrap(e: Expr) -> (Expr, Option<f64>) {
    let mut e = e;
    let mut width = None;
    for _ in 0..8 {
        if let Expr::FuncCall(c) = e {
            if matches!(callee(c).as_str(), "block" | "box") {
                width = width.or_else(|| named(&arguments(c).1, "width").and_then(fraction));
            }
        }
        e = match e {
            Expr::ContentBlock(b) => {
                let inner: Vec<Expr> =
                    b.body().exprs().filter(|e| !matches!(e, Expr::Space(_) | Expr::Parbreak(_))).collect();
                match inner.as_slice() {
                    [one] => *one,
                    _ => return (e, width),
                }
            }
            Expr::FuncCall(c) if matches!(callee(c).as_str(), "block" | "box") => match arguments(c).0.as_slice() {
                [one] => *one,
                _ => return (e, width),
            },
            _ => return (e, width),
        };
    }
    (e, width)
}

/// A colour: `rgb("#cc0000")`, `rgb(204, 0, 0)` or a named one.
fn color(e: Expr) -> Option<deck_core::model::Color> {
    use deck_core::model::Color;
    let named = |r, g, b| Some(Color { r, g, b });
    match e {
        Expr::FuncCall(c) if callee(c) == "rgb" => {
            let (positional, _) = arguments(c);
            match positional.as_slice() {
                [one] => Color::from_hex(&string(*one)?).ok(),
                [r, g, b, ..] => {
                    let part = |e: &Expr| match e {
                        Expr::Int(n) => u8::try_from(n.get()).ok(),
                        Expr::Numeric(n) => match n.get() {
                            (v, ast::Unit::Percent) => Some((v * 2.55).round().clamp(0.0, 255.0) as u8),
                            _ => None,
                        },
                        _ => None,
                    };
                    named(part(r)?, part(g)?, part(b)?)
                }
                _ => None,
            }
        }
        Expr::Ident(i) => match i.get().as_str() {
            "black" => named(0, 0, 0),
            "white" => named(255, 255, 255),
            "gray" => named(0xaa, 0xaa, 0xaa),
            "red" => named(0xff, 0x41, 0x36),
            "green" => named(0x2e, 0xcc, 0x40),
            "blue" => named(0x00, 0x74, 0xd9),
            "navy" => named(0x00, 0x1f, 0x3f),
            "maroon" => named(0x85, 0x14, 0x4b),
            "orange" => named(0xff, 0x85, 0x1b),
            "purple" => named(0xb1, 0x0d, 0xc9),
            _ => None,
        },
        _ => None,
    }
}

/// A width as a fraction of the text's: `80%`.
fn fraction(e: Expr) -> Option<f64> {
    match e {
        Expr::Numeric(n) => match n.get() {
            (v, ast::Unit::Percent) => Some((v / 100.0).clamp(0.05, 1.0)),
            _ => None,
        },
        _ => None,
    }
}

fn align_of(name: &str) -> Option<Align> {
    match name.trim() {
        "left" | "start" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        _ => None,
    }
}

/// Runs that follow each other in the same style are one.
fn tidy(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last)
                if !last.math
                    && !run.math
                    && Run { text: String::new(), ..last.clone() } == Run { text: String::new(), ..run.clone() } =>
            {
                last.text.push_str(&run.text)
            }
            _ => out.push(run),
        }
    }
    // No space after a line break (it is the source's line's end).
    for run in out.iter_mut().filter(|r| !r.math) {
        while run.text.contains("\n ") {
            run.text = run.text.replace("\n ", "\n");
        }
    }
    // No space at the ends.
    if let Some(first) = out.first_mut().filter(|r| !r.math) {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = out.last_mut().filter(|r| !r.math) {
        last.text = last.text.trim_end().to_string();
    }
    out.retain(|r| !r.text.is_empty());
    out
}

fn plain(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect::<String>().trim().to_string()
}

impl Reader {
    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    fn push(&mut self, kind: BlockKind) {
        self.flush();
        self.paper.push(kind);
    }

    /// Ends the paragraph being read.
    /// The figures and tables from block `first` on go across the columns.
    fn across(&mut self, first: usize) {
        for block in &mut self.paper.blocks[first..] {
            if let BlockKind::Figure { wide, .. } | BlockKind::Table { wide, .. } = &mut block.kind {
                *wide = true;
            }
        }
    }

    fn flush(&mut self) {
        let runs = tidy(std::mem::take(&mut self.para));
        let align = std::mem::take(&mut self.align);
        if !runs.is_empty() {
            self.paper.push(BlockKind::Paragraph(Paragraph { runs, align, bullet: None }));
        }
    }

    /// A Typst block kept as it is.
    fn raw(&mut self, typst: String) {
        let typst = typst.trim().to_string();
        if !typst.is_empty() {
            self.push(BlockKind::Raw { typst, latex: String::new() });
        }
    }

    /// The top of a file: its markup, block by block.
    fn document(&mut self, root: &typst_syntax::SyntaxNode, dir: &Path) {
        let Some(markup) = root.cast::<ast::Markup>() else { return };
        let saved = std::mem::replace(&mut self.dir, dir.to_path_buf());
        self.blocks(markup);
        self.dir = saved;
    }

    fn blocks(&mut self, markup: ast::Markup) {
        let exprs: Vec<Expr> = markup.exprs().collect();
        for (i, e) in exprs.iter().enumerate() {
            self.alone = !matches!(
                exprs[i + 1..].iter().find(|e| !matches!(e, Expr::Space(_))),
                Some(e) if !matches!(e, Expr::Parbreak(_))
            );
            self.block(*e);
        }
    }

    /// Whether `name` is a function of the document's own of one argument.
    fn own_style(&self, name: &str) -> bool {
        self.lets
            .iter()
            .any(|(n, source)| n == name && deck_core::paper::paragraph_styles(source).iter().any(|s| s == name))
    }

    fn block(&mut self, e: Expr) {
        match e {
            Expr::Parbreak(_) => self.flush(),
            Expr::Heading(h) => {
                let level = h.depth().get().min(6) as u8;
                let (runs, label) = self.inline_labelled(h.body());
                self.push(BlockKind::Heading { level, runs, numbered: true, label, appendix: false });
            }
            Expr::ListItem(item) => self.item(item.body(), 0, false, None),
            Expr::EnumItem(item) => self.item(item.body(), 0, true, enum_number(item)),
            Expr::TermItem(item) => {
                self.flush();
                let bold = Style { bold: true, ..Style::default() };
                let mut runs = vec![];
                self.inline(item.term(), &bold, &mut runs);
                runs.push(Run::plain(": "));
                self.inline(item.description(), &Style::default(), &mut runs);
                self.push(BlockKind::Paragraph(Paragraph { runs: tidy(runs), ..Paragraph::default() }));
            }
            Expr::Equation(eq) if eq.block() => {
                let source = src(eq.body()).trim().to_string();
                self.push(BlockKind::Equation { source, numbered: self.equations_numbered, label: String::new() });
            }
            Expr::Raw(raw) if raw.block() => {
                let source = raw.lines().map(|l| l.get().to_string()).collect::<Vec<_>>().join("\n");
                let language = raw.lang().map(|l| l.get().to_string()).unwrap_or_default();
                let language = if language == "text" || language == "txt" { String::new() } else { language };
                self.push(BlockKind::Code { source, language, caption: vec![], label: String::new() });
            }
            // A label after a block: the block's.
            Expr::Label(label) if plain(&self.para).is_empty() => {
                self.para.clear();
                self.label_last(label.get());
            }
            Expr::SetRule(_) | Expr::ShowRule(_) => self.rule(e),
            Expr::LetBinding(_) | Expr::ModuleImport(_) => self.definition(e),
            Expr::ModuleInclude(include) => self.include(include),
            Expr::FuncCall(call) => self.call(call, e),
            // `#[#show figure: set block(breakable: true) #figure(…)]`: a long
            // table, which goes on over the pages.
            Expr::ContentBlock(b) if breakable_figure(b) => self.blocks(b.body()),
            // `#[#set math.equation(numbering: none); $ … $]`: an equation not numbered.
            Expr::ContentBlock(b) if unnumbered_equation(b).is_some() => {
                let source = unnumbered_equation(b).unwrap_or_default();
                self.push(BlockKind::Equation { source, numbered: false, label: String::new() });
            }
            Expr::Contextual(_) | Expr::Conditional(_) | Expr::WhileLoop(_) | Expr::ForLoop(_) | Expr::CodeBlock(_) => {
                self.raw(format!("#{}", src(e)))
            }
            _ => {
                let mut runs = std::mem::take(&mut self.para);
                self.inline_one(e, &Style::default(), &mut runs);
                self.para = runs;
            }
        }
    }

    /// Gives `label` to the last block, if it takes one and has none.
    fn label_last(&mut self, name: &str) {
        let given = match self.paper.blocks.last_mut().map(|b| &mut b.kind) {
            Some(
                BlockKind::Heading { label, .. }
                | BlockKind::Equation { label, .. }
                | BlockKind::Figure { label, .. }
                | BlockKind::Table { label, .. }
                | BlockKind::Code { label, .. }
                | BlockKind::Theorem { label, .. },
            ) if label.is_empty() => {
                *label = name.to_string();
                true
            }
            _ => false,
        };
        if !given {
            self.warn(format!(
                "label <{name}>: only headings, equations, figures, tables, listings and theorems keep a label"
            ));
        }
    }

    /// An item of a list, then the items inside it, a level down.
    fn item(&mut self, body: ast::Markup, level: u8, ordered: bool, number: Option<u32>) {
        self.flush();
        let mut runs = vec![];
        let mut inner = vec![];
        for e in body.exprs() {
            match e {
                Expr::ListItem(_) | Expr::EnumItem(_) => inner.push(e),
                _ if inner.is_empty() => self.inline_one(e, &Style::default(), &mut runs),
                _ => {}
            }
        }
        // Its number, if written: kept where it is not the next (`finish`).
        self.paper.push(BlockKind::ListItem { level, ordered, runs: tidy(runs), start: number });
        for e in inner {
            match e {
                Expr::ListItem(item) => self.item(item.body(), level + 1, false, None),
                Expr::EnumItem(item) => self.item(item.body(), level + 1, true, enum_number(item)),
                _ => {}
            }
        }
    }

    /// Inline markup, and the label at its end if any.
    fn inline_labelled(&mut self, markup: ast::Markup) -> (Vec<Run>, String) {
        let mut label = String::new();
        let mut runs = vec![];
        for e in markup.exprs() {
            match e {
                Expr::Label(l) => label = l.get().to_string(),
                _ => self.inline_one(e, &Style::default(), &mut runs),
            }
        }
        (tidy(runs), label)
    }

    fn inline(&mut self, markup: ast::Markup, style: &Style, out: &mut Vec<Run>) {
        for e in markup.exprs() {
            self.inline_one(e, style, out);
        }
    }

    fn inline_one(&mut self, e: Expr, style: &Style, out: &mut Vec<Run>) {
        match e {
            Expr::Text(t) => out.push(style.run(t.get().as_str())),
            Expr::Space(_) | Expr::Parbreak(_) => out.push(style.run(" ")),
            Expr::Linebreak(_) => out.push(style.run("\n")),
            Expr::Escape(x) => out.push(style.run(x.get().to_string())),
            Expr::Shorthand(x) => out.push(style.run(x.get().to_string())),
            Expr::SmartQuote(q) => out.push(style.run(src(q))),
            Expr::Strong(s) => self.inline(s.body(), &Style { bold: true, ..style.clone() }, out),
            Expr::Emph(s) => self.inline(s.body(), &Style { italic: !style.italic, ..style.clone() }, out),
            Expr::Raw(raw) => {
                let text = raw.lines().map(|l| l.get().to_string()).collect::<Vec<_>>().join(" ");
                out.push(Run { font: Some("DejaVu Sans Mono".into()), ..style.run(text) });
            }
            Expr::Link(link) => out.push(style.run(link.get().as_str())),
            Expr::Ref(r) => {
                let supplement = r.supplement().map(|s| {
                    let mut runs = vec![];
                    self.inline(s.body(), &Style::default(), &mut runs);
                    plain(&runs)
                });
                let text = match supplement {
                    Some(s) => format!("@{}[{s}]", r.target()),
                    None => format!("@{}", r.target()),
                };
                out.push(style.run(text));
            }
            Expr::Label(l) => self.warn(format!("label <{}> in the text: left out", l.get())),
            // Formulas in the text are `$…$` in it, as decker writes them.
            Expr::Equation(eq) => out.push(style.run(format!("${}$", src(eq.body()).trim()))),
            Expr::FuncCall(call) => self.inline_call(call, style, out),
            Expr::ContentBlock(b) => self.inline(b.body(), style, out),
            Expr::Str(s) => out.push(style.run(s.get().as_str())),
            Expr::Heading(_) | Expr::ListItem(_) | Expr::EnumItem(_) | Expr::TermItem(_) => {
                self.warn("a heading or a list inside a paragraph is read as its text".into());
                out.push(style.run(src(e)));
            }
            Expr::SetRule(_) | Expr::ShowRule(_) | Expr::LetBinding(_) | Expr::ModuleImport(_) => {}
            _ => {
                let source = src(e);
                if !source.trim().is_empty() {
                    self.warn(format!(
                        "`#{}` in the text: kept as its source",
                        source.chars().take(40).collect::<String>()
                    ));
                    out.push(style.run(format!("#{source}")));
                }
            }
        }
    }

    /// The text of a call's content arguments, in a style.
    fn call_body(&mut self, positional: &[Expr], style: &Style, out: &mut Vec<Run>) {
        for e in positional {
            match e {
                Expr::ContentBlock(b) => self.inline(b.body(), style, out),
                Expr::Str(s) => out.push(style.run(s.get().as_str())),
                _ => {}
            }
        }
    }

    fn inline_call(&mut self, call: ast::FuncCall, style: &Style, out: &mut Vec<Run>) {
        let name = callee(call);
        let (positional, args) = arguments(call);
        match name.as_str() {
            "strong" => self.call_body(&positional, &Style { bold: true, ..style.clone() }, out),
            "emph" => self.call_body(&positional, &Style { italic: !style.italic, ..style.clone() }, out),
            "underline" => self.call_body(&positional, &Style { underline: true, ..style.clone() }, out),
            "strike" => self.call_body(&positional, &Style { strike: true, ..style.clone() }, out),
            "smallcaps" => self.call_body(&positional, &Style { smallcaps: true, ..style.clone() }, out),
            "super" => self.call_body(&positional, &Style { script: Script::Super, ..style.clone() }, out),
            "sub" => self.call_body(&positional, &Style { script: Script::Sub, ..style.clone() }, out),
            "text" => {
                let mut style = style.clone();
                if let Some(w) = named(&args, "weight") {
                    style.bold = matches!(string(w).as_deref(), Some("bold" | "semibold" | "extrabold" | "black"))
                        || matches!(w, Expr::Int(n) if n.get() >= 600);
                }
                if let Some(s) = named(&args, "style").and_then(string) {
                    style.italic = s == "italic" || s == "oblique";
                }
                // A size in points (one relative to the text's is the text's).
                if let Some(Expr::Numeric(n)) = named(&args, "size") {
                    style.size = match n.get() {
                        (v, ast::Unit::Pt) => Some(v),
                        (v, ast::Unit::Mm) => Some(v * 72.0 / 25.4),
                        (v, ast::Unit::Cm) => Some(v * 72.0 / 2.54),
                        (v, ast::Unit::In) => Some(v * 72.0),
                        _ => style.size,
                    };
                }
                if let Some(fill) = named(&args, "fill") {
                    style.color = color(fill).or(style.color);
                }
                // A font, or the first of a list of them.
                let font = match named(&args, "font") {
                    Some(Expr::Array(a)) => a.items().find_map(|i| match i {
                        ast::ArrayItem::Pos(e) => string(e),
                        _ => None,
                    }),
                    Some(e) => string(e),
                    None => None,
                };
                style.font = font.or(style.font);
                self.call_body(&positional, &style, out)
            }
            "highlight" => self.call_body(&positional, &Style { highlight: true, ..style.clone() }, out),
            "box" | "align" => self.call_body(&positional, style, out),
            // A function of the document's own of one argument: a
            // character style.
            name if args.is_empty() && positional.len() == 1 && self.own_style(name) => {
                self.call_body(&positional, &Style { own: Some(name.to_string()), ..style.clone() }, out)
            }
            "linebreak" => out.push(style.run("\n")),
            "h" => out.push(style.run(" ")),
            "footnote" | "decker-endnote" => {
                self.endnotes |= name == "decker-endnote";
                let mut runs = vec![];
                self.call_body(&positional, &Style::default(), &mut runs);
                out.push(style.run(format!("^[{}]", plain(&runs))));
            }
            "link" => {
                let url = positional.first().and_then(|e| string(*e)).unwrap_or_default();
                let mut runs = vec![];
                self.call_body(&positional[1.min(positional.len())..], &Style::default(), &mut runs);
                let text = plain(&runs);
                out.push(style.run(if text.is_empty() || text == url { url } else { format!("[{text}]({url})") }));
            }
            "cite" => {
                let key = positional.first().map(|e| label_name(*e)).unwrap_or_default();
                let text = match named(&args, "supplement").map(|e| {
                    let mut runs = vec![];
                    self.call_body(&[e], &Style::default(), &mut runs);
                    plain(&runs)
                }) {
                    Some(s) if !s.is_empty() => format!("@{key}[{s}]"),
                    _ => format!("@{key}"),
                };
                out.push(style.run(text));
            }
            "ref" => {
                let key = positional.first().map(|e| label_name(*e)).unwrap_or_default();
                // `form: "page"`: the page of the block.
                let page = named(&args, "form").and_then(string).is_some_and(|f| f == "page");
                let supplement = match named(&args, "supplement") {
                    _ if page => "[page]".to_string(),
                    Some(e) if src(e).trim() == "none" => "[]".to_string(),
                    Some(e) => {
                        let mut runs = vec![];
                        self.call_body(&[e], &Style::default(), &mut runs);
                        format!("[{}]", plain(&runs))
                    }
                    None => String::new(),
                };
                out.push(style.run(format!("@{key}{supplement}")));
            }
            _ => {
                self.warn(format!("`#{name}` in the text: kept as its source"));
                out.push(style.run(format!("#{}", src(call))));
            }
        }
    }

    /// A function called where a block may be.
    fn call(&mut self, call: ast::FuncCall, e: Expr) {
        let name = callee(call);
        let (positional, args) = arguments(call);
        match name.as_str() {
            // decker's title block, before the text.
            "align" | "pad" if self.decker && self.paper.blocks.is_empty() => self.decker_title(&positional),
            // The main matter after a front matter numbered i, ii…: the
            // layout says so.
            "counter(page).update" if self.rules.contains("numbering: \"i\"") || self.title_page => {}
            "figure" => {
                let first = self.paper.blocks.len();
                self.figure(&positional, &args, e);
                // `figure(placement: top, scope: "parent")`: across the columns.
                if named(&args, "scope").is_some_and(|s| src(s).trim() == "\"parent\"") {
                    self.across(first);
                }
            }
            // A figure or a table placed across the columns.
            "place"
                if named(&args, "scope").is_some_and(|s| src(s).trim() == "\"parent\"")
                    && positional.last().and_then(|p| content(*p)).is_some_and(|m| {
                        m.exprs()
                            .any(|e| matches!(e, Expr::FuncCall(c) if matches!(callee(c).as_str(), "figure" | "table")))
                    }) =>
            {
                self.flush();
                let first = self.paper.blocks.len();
                if let Some(markup) = positional.last().and_then(|p| content(*p)) {
                    self.blocks(markup);
                }
                self.flush();
                self.across(first);
            }
            // Where decker prints its endnotes: the layout's.
            "decker-endnotes" => self.endnotes = true,
            "image" => {
                if let Some(figure) = self.image(call, vec![]) {
                    self.push(figure);
                }
            }
            "table" => match self.table(call, vec![]) {
                Some(table) => self.push(table),
                None => self.raw(format!("#{}", src(e))),
            },
            "pagebreak" | "colbreak" => self.push(deck_core::paper::page_break()),
            // `#page(flipped: true)[…]`: its figures and tables on pages
            // turned sideways.
            // decker's title page: the title block's head, centred.
            "page"
                if self.decker
                    && self.paper.blocks.is_empty()
                    && positional.len() == 1
                    && named(&args, "header").is_some_and(|e| src(e).trim() == "none") =>
            {
                if let Some(markup) = content(positional[0]) {
                    for e in markup.exprs() {
                        if let Expr::FuncCall(c) = e {
                            if callee(c) == "align" {
                                let (inner, _) = arguments(c);
                                self.decker_title(&inner);
                            }
                        }
                    }
                }
                self.title_page = true;
            }
            "page" if positional.len() == 1 && content(positional[0]).is_some() => {
                self.flush();
                let flipped = named(&args, "flipped").is_some_and(|e| src(e).trim() == "true");
                let first = self.paper.blocks.len();
                if let Some(markup) = content(positional[0]) {
                    self.blocks(markup);
                }
                self.flush();
                if flipped {
                    for block in &mut self.paper.blocks[first..] {
                        if let BlockKind::Figure { landscape, .. } | BlockKind::Table { landscape, .. } =
                            &mut block.kind
                        {
                            *landscape = true;
                        }
                    }
                }
            }
            "outline" => {
                let typst = format!("#{}", src(e));
                match deck_core::paper::contents_list(&typst) {
                    Some((kind, title)) => self.push(kind.block(title.as_deref(), &self.paper.meta.language.clone())),
                    None => self.raw(typst),
                }
            }
            "bibliography" => self.bibliography(&positional, &args),
            "heading" => {
                let level = named(&args, "level").and_then(|e| match e {
                    Expr::Int(i) => Some(i.get().clamp(1, 6) as u8),
                    _ => None,
                });
                let numbered = named(&args, "numbering").is_none_or(|e| !matches!(e, Expr::None(_)));
                let mut runs = vec![];
                self.call_body(&positional, &Style::default(), &mut runs);
                let level = level.unwrap_or(1);
                self.push(BlockKind::Heading {
                    level,
                    runs: tidy(runs),
                    numbered,
                    label: String::new(),
                    appendix: false,
                });
            }
            // `#note[…]`, `note` a function of the document's of one
            // argument: a paragraph in its style.
            name if args.is_empty()
                && positional.len() == 1
                && self.alone
                && plain(&self.para).trim().is_empty()
                && content(positional[0])
                    .is_some_and(|m| m.exprs().all(|e| !matches!(e, Expr::Parbreak(_) | Expr::Heading(_))))
                && self.own_style(name) =>
            {
                self.flush();
                let mut runs = vec![];
                self.call_body(&positional, &Style::default(), &mut runs);
                self.push(BlockKind::Styled { style: name.to_string(), runs: tidy(runs) });
            }
            "quote" if named(&args, "block").is_some_and(|e| src(e).trim() == "true") => {
                let mut runs = vec![];
                self.call_body(&positional, &Style::default(), &mut runs);
                self.push(BlockKind::Quote { runs: tidy(runs) });
            }
            "align" if positional.len() == 2 => {
                let align = align_of(&src(positional[0]));
                let simple = content(positional[1]).is_some_and(|m| {
                    m.exprs().all(|e| !matches!(e, Expr::FuncCall(_) | Expr::Parbreak(_) | Expr::Heading(_)))
                });
                match align {
                    Some(align) if simple => {
                        self.flush();
                        let mut runs = vec![];
                        self.call_body(&positional[1..], &Style::default(), &mut runs);
                        self.para = runs;
                        self.align = align;
                        self.flush();
                    }
                    _ => self.raw(format!("#{}", src(e))),
                }
            }
            "v" => {}
            "enum" | "list" => self.list_call(call, 0),
            "par" => {
                self.flush();
                let mut runs = vec![];
                self.call_body(&positional, &Style::default(), &mut runs);
                self.para = runs;
                self.flush();
            }
            _ if deck_core::paper::THEOREMS.iter().any(|(k, _)| *k == name) || name == "thm" || name == "lem" => {
                let kind = match name.as_str() {
                    "thm" => "theorem".to_string(),
                    "lem" => "lemma".to_string(),
                    other => other.to_string(),
                };
                let title = named(&args, "title").or_else(|| named(&args, "name"));
                let name = match title {
                    Some(e) => {
                        let mut runs = vec![];
                        self.call_body(&[e], &Style::default(), &mut runs);
                        plain(&runs)
                    }
                    None => String::new(),
                };
                let mut runs = vec![];
                let bodies: Vec<Expr> =
                    positional.iter().copied().filter(|e| matches!(e, Expr::ContentBlock(_))).collect();
                self.call_body(&bodies, &Style::default(), &mut runs);
                self.push(BlockKind::Theorem { kind, name, runs: tidy(runs), label: String::new() });
            }
            // Inline functions start or go on with a paragraph.
            "strong" | "emph" | "underline" | "strike" | "smallcaps" | "super" | "sub" | "text" | "highlight"
            | "footnote" | "decker-endnote" | "link" | "cite" | "ref" | "h" | "linebreak" | "box" => {
                let mut runs = std::mem::take(&mut self.para);
                self.inline_call(call, &Style::default(), &mut runs);
                self.para = runs;
            }
            // Within a paragraph: a passage in a character style.
            name if args.is_empty() && positional.len() == 1 && self.own_style(name) => {
                let mut runs = std::mem::take(&mut self.para);
                self.inline_call(call, &Style::default(), &mut runs);
                self.para = runs;
            }
            _ => self.raw(format!("#{}", src(e))),
        }
    }

    /// What decker prints of the title block: the date (`#[March 2026]`)
    /// in its centred part; the abstract and the keywords after their
    /// bold words. (The title and the authors are `set document`'s.)
    fn decker_title(&mut self, positional: &[Expr]) {
        let Some(markup) = positional.iter().rev().find_map(|e| content(*e)) else { return };
        let mut part = vec![];
        let mut parts = vec![];
        for e in markup.exprs() {
            match e {
                Expr::Parbreak(_) => parts.push(std::mem::take(&mut part)),
                Expr::ContentBlock(b) => {
                    let mut runs = vec![];
                    self.inline(b.body(), &Style::default(), &mut runs);
                    self.paper.meta.date = plain(&runs);
                }
                Expr::SetRule(_) => {}
                _ => self.inline_one(e, &Style::default(), &mut part),
            }
        }
        parts.push(part);
        for runs in parts {
            let text: String = runs.iter().map(|r| r.text.as_str()).collect();
            let part = text.trim();
            if let Some(text) = part.strip_prefix("Abstract.") {
                self.paper.meta.abstract_text = text.trim().to_string();
            } else if let Some(words) = part.split_once(':').filter(|(w, _)| !w.contains(' ') && w.len() < 20) {
                self.paper.meta.keywords =
                    words.1.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
            } else if runs.first().is_some_and(|r| r.script == Script::Super) {
                self.title_affiliations(&runs);
            } else {
                self.title_authors(&runs);
            }
        }
    }

    /// decker's line of authors, `Ada#super[1,*], Joseph`: the marks after
    /// each name are its affiliations and `*` the corresponding author.
    fn title_authors(&mut self, runs: &[Run]) {
        let names: Vec<String> = self.paper.meta.authors.iter().map(|a| a.name.clone()).collect();
        let plain: String = runs.iter().filter(|r| r.script != Script::Super).map(|r| r.text.as_str()).collect();
        if names.is_empty() || plain.trim() != names.join(", ") {
            return;
        }
        // A mark follows the author whose name ends the text so far.
        let mut before = String::new();
        for run in runs {
            if run.script != Script::Super {
                before.push_str(&run.text);
                continue;
            }
            let Some(at) = (1..=names.len()).rev().find(|&n| names[..n].join(", ") == before.trim()) else { continue };
            let author = &mut self.paper.meta.authors[at - 1];
            for mark in run.text.split(',').map(str::trim) {
                match mark.parse::<usize>() {
                    Ok(n) if n > 0 => author.affiliations.push(n - 1),
                    _ if mark == "*" => author.corresponding = true,
                    _ => {}
                }
            }
        }
    }

    /// decker's affiliations, `#super[1]Lab \ #super[*]#link(…)[mail]`.
    fn title_affiliations(&mut self, runs: &[Run]) {
        let mut marked: Vec<(String, String)> = vec![];
        for run in runs {
            if run.script == Script::Super {
                marked.push((run.text.trim().to_string(), String::new()));
            } else if let Some((_, text)) = marked.last_mut() {
                text.push_str(&run.text);
            }
        }
        for (mark, text) in marked {
            let text = text.trim().trim_end_matches('\\').trim();
            // A link is `[text](url)` in text.
            let text = match text.strip_prefix('[').and_then(|t| t.split_once("](")) {
                Some((shown, _)) => shown,
                None => text,
            };
            match mark.parse::<usize>() {
                Ok(n) if n > 0 => {
                    let list = &mut self.paper.meta.affiliations;
                    if list.len() < n {
                        list.resize(n, String::new());
                    }
                    list[n - 1] = text.to_string();
                }
                _ if mark == "*" => {
                    if let Some(a) = self.paper.meta.authors.iter_mut().find(|a| a.corresponding) {
                        a.email = text.to_string();
                    }
                }
                _ => {}
            }
        }
    }

    /// `#enum([…], […])`, `#list(…)`: items, those of the lists inside a level down.
    fn list_call(&mut self, call: ast::FuncCall, level: u8) {
        self.flush();
        let ordered = callee(call) == "enum";
        let (positional, args) = arguments(call);
        // `enum(start: 4, …)`: the number of its first item.
        let mut number = named(&args, "start").and_then(|e| src(e).trim().parse::<u32>().ok());
        for item in positional {
            // `enum.item(10)[…]`: an item of its own number.
            let (item, own) = match item {
                Expr::FuncCall(c) if callee(c) == "enum.item" => {
                    let (inner, _) = arguments(c);
                    let own = inner.first().and_then(|e| src(*e).trim().parse::<u32>().ok());
                    match inner.iter().find(|e| matches!(e, Expr::ContentBlock(_))) {
                        Some(body) => (*body, own),
                        None => continue,
                    }
                }
                other => (other, None),
            };
            let start = own.or(number.take());
            let Expr::ContentBlock(b) = item else { continue };
            let mut runs = vec![];
            let mut inner = vec![];
            for e in b.body().exprs() {
                match e {
                    Expr::FuncCall(c) if matches!(callee(c).as_str(), "enum" | "list") => inner.push(c),
                    _ if inner.is_empty() => self.inline_one(e, &Style::default(), &mut runs),
                    _ => {}
                }
            }
            self.paper.push(BlockKind::ListItem { level, ordered, runs: tidy(runs), start });
            for c in inner {
                self.list_call(c, level + 1);
            }
        }
    }

    /// `#figure(…)`: of a picture, a table or code.
    fn figure(&mut self, positional: &[Expr], args: &[(String, Expr)], whole: Expr) {
        let caption = match named(args, "caption") {
            Some(e) => {
                let mut runs = vec![];
                self.call_body(&[e], &Style::default(), &mut runs);
                if runs.is_empty() {
                    if let Expr::FuncCall(c) = e {
                        let (p, _) = arguments(c);
                        self.call_body(&p, &Style::default(), &mut runs);
                    }
                }
                tidy(runs)
            }
            None => vec![],
        };
        // The figure's body: its first argument, maybe wrapped.
        let (body, width) = match positional.first().copied().map(unwrap) {
            Some((body, width)) => (Some(body), width),
            None => (None, None),
        };
        // Panels side by side: a grid of pictures (or of figures of them).
        if let Some(grid) = positional.first().copied().and_then(find_grid) {
            if let Some(panels) = self.panels(grid) {
                self.push(BlockKind::Figure {
                    src: String::new(),
                    caption,
                    label: String::new(),
                    width,
                    panels,
                    alt: String::new(),
                    landscape: false,
                    wide: false,
                    crop: None,
                });
                return;
            }
        }
        let kind = match body {
            Some(Expr::FuncCall(c)) if callee(c) == "image" => self.image(c, caption).map(|mut figure| {
                if let BlockKind::Figure { width: w, .. } = &mut figure {
                    *w = w.or(width);
                }
                figure
            }),
            // A figure drawn in Typst, in a file of its own.
            Some(Expr::ModuleInclude(include)) => string(include.source()).map(|file| {
                let src = self.figure_file(&file);
                BlockKind::Figure {
                    src,
                    caption,
                    label: String::new(),
                    width,
                    panels: vec![],
                    alt: String::new(),
                    landscape: false,
                    wide: false,
                    crop: None,
                }
            }),
            Some(Expr::FuncCall(c)) if callee(c) == "table" => self.table(c, caption),
            Some(Expr::Raw(raw)) if raw.block() => {
                let source = raw.lines().map(|l| l.get().to_string()).collect::<Vec<_>>().join("\n");
                let language = raw.lang().map(|l| l.get().to_string()).unwrap_or_default();
                Some(BlockKind::Code { source, language, caption, label: String::new() })
            }
            _ => None,
        };
        match kind {
            Some(kind) => self.push(kind),
            None => {
                self.warn("a figure of something else than a picture, a table or code: kept as Typst".into());
                self.raw(format!("#{}", src(whole)));
            }
        }
    }

    /// `image("file", width: 80%)`: a figure; its file copied to `assets/`.
    fn image(&mut self, call: ast::FuncCall, caption: Vec<Run>) -> Option<BlockKind> {
        let (positional, args) = arguments(call);
        let file = positional.first().and_then(|e| string(*e))?;
        let src = self.asset(&file);
        let width = named(&args, "width").and_then(fraction);
        let alt = named(&args, "alt").and_then(string).unwrap_or_default();
        Some(BlockKind::Figure {
            src,
            caption,
            label: String::new(),
            width,
            panels: vec![],
            alt,
            landscape: false,
            wide: false,
            crop: None,
        })
    }

    /// The panels of a grid: each cell a picture, or a figure of one, with
    /// its label and its caption (the figure's, or the text after it,
    /// without its letter).
    fn panels(&mut self, grid: ast::FuncCall) -> Option<Vec<Panel>> {
        let mut panels = vec![];
        for cell in arguments(grid).0 {
            let Expr::ContentBlock(b) = cell else { continue };
            let mut panel: Option<Panel> = None;
            let mut text = vec![];
            for e in b.body().exprs() {
                match (e, &mut panel) {
                    (Expr::FuncCall(c), None) if callee(c) == "image" => {
                        let BlockKind::Figure { src, .. } = self.image(c, vec![])? else { return None };
                        panel = Some(Panel { src, caption: vec![], label: String::new() });
                    }
                    (Expr::FuncCall(c), None) if callee(c) == "figure" => {
                        let (inner, args) = arguments(c);
                        let (Expr::FuncCall(image), _) = unwrap(*inner.first()?) else { return None };
                        if callee(image) != "image" {
                            return None;
                        }
                        let BlockKind::Figure { src, .. } = self.image(image, vec![])? else { return None };
                        let mut caption = vec![];
                        if let Some(e) = named(&args, "caption") {
                            self.call_body(&[e], &Style::default(), &mut caption);
                        }
                        panel = Some(Panel { src, caption: tidy(caption), label: String::new() });
                    }
                    (Expr::Label(l), Some(p)) if p.label.is_empty() => p.label = l.get().to_string(),
                    (Expr::FuncCall(c), Some(_)) if matches!(callee(c).as_str(), "block" | "box" | "text") => {
                        for inner in arguments(c).0 {
                            if let Expr::ContentBlock(b) = inner {
                                for e in b.body().exprs().filter(|e| !matches!(e, Expr::Contextual(_))) {
                                    self.inline_one(e, &Style::default(), &mut text);
                                }
                            }
                        }
                    }
                    (Expr::Contextual(_) | Expr::Space(_), _) => {}
                    (other, Some(_)) => self.inline_one(other, &Style::default(), &mut text),
                    _ => {}
                }
            }
            let mut panel = panel?;
            if panel.caption.is_empty() {
                // "(a) Calm.": the letter is the panel's own.
                let caption = tidy(text);
                let shown = plain(&caption);
                let rest = shown.strip_prefix("()").or_else(|| {
                    shown
                        .strip_prefix('(')
                        .and_then(|r| r.split_once(')'))
                        .filter(|(l, _)| l.len() <= 2)
                        .map(|(_, r)| r)
                });
                panel.caption = match rest {
                    Some(rest) => tidy(vec![Run::plain(rest.trim_start_matches(['\u{a0}', ' ']))]),
                    None => caption,
                };
            }
            panels.push(panel);
        }
        (panels.len() > 1).then_some(panels)
    }

    /// A figure's Typst file, copied into `figures/` with the files of its folder.
    fn figure_file(&mut self, file: &str) -> String {
        let path = file_in(&self.dir, file);
        let name = Path::new(file).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let kept = format!("figures/{name}");
        if !path.is_file() {
            self.warn(format!("figure {file}: the file is not found: the figure is empty"));
            return kept;
        }
        if !self.files.iter().any(|(k, _)| *k == kept) {
            self.files.push((kept.clone(), path));
        }
        kept
    }

    /// A file of the document's, copied into `assets/`.
    fn asset(&mut self, file: &str) -> String {
        let path = file_in(&self.dir, file);
        let name = Path::new(file).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if !path.is_file() {
            self.warn(format!("picture {file}: the file is not found: its figure is empty"));
            return format!("assets/{name}");
        }
        if let Some((kept, _)) = self.files.iter().find(|(_, from)| *from == path) {
            return kept.clone();
        }
        let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
        let mut kept = format!("assets/{name}");
        let mut n = 2;
        while self.files.iter().any(|(k, _)| *k == kept) {
            kept = format!("assets/{stem}-{n}.{extension}");
            n += 1;
        }
        self.files.push((kept.clone(), path));
        kept
    }

    /// `table(columns: 3, table.header[…][…], […], …)`.
    fn table(&mut self, call: ast::FuncCall, caption: Vec<Run>) -> Option<BlockKind> {
        let (positional, args) = arguments(call);
        let columns = match named(&args, "columns") {
            Some(Expr::Int(n)) => n.get().max(1) as usize,
            Some(Expr::Array(a)) => a.items().count().max(1),
            Some(_) => return None,
            None => 1,
        };
        // A stroke round the cells: tables ruled so.
        if named(&args, "stroke").is_some_and(|e| src(e).trim() != "none") {
            self.table_grid = true;
        }
        let mut header = vec![];
        let mut cells = vec![];
        for e in positional {
            match e {
                Expr::ContentBlock(_) | Expr::Str(_) => {
                    let mut runs = vec![];
                    self.call_body(&[e], &Style::default(), &mut runs);
                    cells.push(tidy(runs));
                }
                Expr::FuncCall(c) if callee(c) == "table.header" => {
                    let (inner, _) = arguments(c);
                    for cell in inner {
                        let mut runs = vec![];
                        self.call_body(&[cell], &Style::default(), &mut runs);
                        header.push(tidy(runs));
                    }
                }
                Expr::FuncCall(c) if matches!(callee(c).as_str(), "table.hline" | "table.vline") => {}
                Expr::FuncCall(c) if callee(c) == "table.cell" => {
                    let (inner, _) = arguments(c);
                    self.warn("a table cell of its own (`table.cell`): read as an ordinary cell".into());
                    let mut runs = vec![];
                    self.call_body(&inner, &Style::default(), &mut runs);
                    cells.push(tidy(runs));
                }
                _ => return None,
            }
        }
        let has_header = !header.is_empty();
        let mut rows: Vec<Vec<Vec<Run>>> = vec![];
        if has_header {
            rows.push(header);
        }
        for chunk in cells.chunks(columns) {
            let mut row = chunk.to_vec();
            row.resize(columns, vec![]);
            rows.push(row);
        }
        let align = match named(&args, "align") {
            Some(Expr::Array(a)) => a
                .items()
                .map(|i| match i {
                    ast::ArrayItem::Pos(e) => align_of(&src(e)).unwrap_or_default(),
                    ast::ArrayItem::Spread(_) => Align::Left,
                })
                .collect(),
            Some(e) => align_of(&src(e)).map(|a| vec![a; columns]).unwrap_or_default(),
            None => vec![],
        };
        Some(BlockKind::Table {
            rows,
            header: has_header,
            align,
            spans: vec![],
            widths: vec![],
            caption,
            label: String::new(),
            landscape: false,
            wide: false,
        })
    }

    /// `#bibliography("refs.bib", style: "apa")`: the file copied to `typst/`.
    fn bibliography(&mut self, positional: &[Expr], args: &[(String, Expr)]) {
        let files: Vec<String> = match positional.first() {
            Some(Expr::Str(s)) => vec![s.get().to_string()],
            Some(Expr::Array(a)) => a
                .items()
                .filter_map(|i| match i {
                    ast::ArrayItem::Pos(e) => string(e),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        let style = named(args, "style").and_then(string).unwrap_or_else(|| "ieee".into());
        let mut found = vec![];
        for file in files {
            let path = file_in(&self.dir, &file);
            if path.is_file() {
                found.push(path);
            } else {
                self.warn(format!("bibliography {file}: the file is not found: its citations stay as text"));
            }
        }
        let file = match found.as_slice() {
            [] => return,
            [one] => {
                let name = one.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                self.files.push((format!("typst/{name}"), one.clone()));
                name
            }
            several => {
                let all: String = several
                    .iter()
                    .map(|p| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned() + "\n\n")
                    .collect();
                self.written.push(("typst/references.bib".into(), all));
                "references.bib".into()
            }
        };
        // A CSL file of its own is copied with it.
        let style = if style.ends_with(".csl") {
            let path = file_in(&self.dir, &style);
            if path.is_file() {
                let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                self.files.push((format!("typst/{name}"), path));
                name
            } else {
                self.warn(format!("citation style {style}: the file is not found: IEEE is used"));
                "ieee".into()
            }
        } else {
            style
        };
        self.paper.bibliography = Some(Bibliography { file, style });
    }

    /// A `set` or `show` rule: the layout's, or the title block's.
    fn rule(&mut self, e: Expr) {
        // A long table's (see `breakable_figure`).
        if is_breakable_rule(e) {
            return;
        }
        // The alternative text of the next formula (an accessible PDF's): the
        // formula's own source, written again on export.
        if let Expr::SetRule(set) = e {
            let (_, args) = arguments_of(set.args());
            if src(set.target()).trim() == "math.equation" && args.len() == 1 && args[0].0 == "alt" {
                return;
            }
        }
        if let Expr::ShowRule(show) = e {
            if show.selector().is_none() {
                match show.transform() {
                    // `#show: template.with(title: …)`: the title block.
                    Expr::FuncCall(c) => {
                        let (_, args) = arguments(c);
                        self.title_block(&args);
                        let name = callee(c);
                        self.templates.push(name.strip_suffix(".with").unwrap_or(&name).to_string());
                    }
                    Expr::Ident(name) => self.templates.push(name.as_str().to_string()),
                    _ => {}
                }
            }
        }
        if let Expr::SetRule(set) = e {
            match src(set.target()).trim() {
                "document" => {
                    let (_, args) = arguments_of(set.args());
                    self.title_block(&args);
                }
                "text" => {
                    let (_, args) = arguments_of(set.args());
                    if let Some(lang) = named(&args, "lang").and_then(string) {
                        self.paper.meta.language = lang;
                    }
                }
                _ => {}
            }
        }
        self.rules.push_str(&format!("#{}\n", src(e)));
    }

    /// The title, authors, abstract, keywords and date given to a
    /// template or to the document.
    fn title_block(&mut self, args: &[(String, Expr)]) {
        let text = |reader: &mut Reader, e: Expr| -> String {
            let mut runs = vec![];
            reader.call_body(&[e], &Style::default(), &mut runs);
            plain(&runs)
        };
        if let Some(e) = named(args, "title") {
            let title = text(self, e);
            if !title.is_empty() {
                self.paper.meta.title = title;
            }
        }
        if let Some(e) = named(args, "date") {
            if !matches!(e, Expr::Auto(_) | Expr::None(_)) {
                self.paper.meta.date = text(self, e);
            }
        }
        if let Some(e) = named(args, "abstract") {
            let mut runs = vec![];
            self.call_body(&[e], &Style::default(), &mut runs);
            self.paper.meta.abstract_text = runs.iter().map(|r| r.text.clone()).collect::<String>().trim().to_string();
        }
        if let Some(Expr::Array(a)) = named(args, "keywords") {
            self.paper.meta.keywords = a
                .items()
                .filter_map(|i| match i {
                    ast::ArrayItem::Pos(e) => string(e),
                    _ => None,
                })
                .collect();
        }
        if let Some(e) = named(args, "authors").or_else(|| named(args, "author")) {
            let items: Vec<Expr> = match e {
                Expr::Array(a) => a
                    .items()
                    .filter_map(|i| match i {
                        ast::ArrayItem::Pos(e) => Some(e),
                        _ => None,
                    })
                    .collect(),
                other => vec![other],
            };
            let mut authors = vec![];
            for item in items {
                let (name, email, affiliations) = match item {
                    Expr::Dict(d) => {
                        let mut name = String::new();
                        let mut email = String::new();
                        let mut affiliations = vec![];
                        for entry in d.items() {
                            if let ast::DictItem::Named(n) = entry {
                                match n.name().as_str() {
                                    "name" => name = string(n.expr()).unwrap_or_else(|| text(self, n.expr())),
                                    "email" => email = string(n.expr()).unwrap_or_default(),
                                    "affiliation" | "affiliations" | "organization" => {
                                        affiliations.extend(string(n.expr()).or_else(|| Some(text(self, n.expr()))))
                                    }
                                    _ => {}
                                }
                            }
                        }
                        (name, email, affiliations)
                    }
                    other => (string(other).unwrap_or_else(|| text(self, other)), String::new(), vec![]),
                };
                if name.trim().is_empty() {
                    continue;
                }
                let mut author = Author { name: name.trim().to_string(), email, ..Author::default() };
                for affiliation in affiliations.into_iter().filter(|a| !a.trim().is_empty()) {
                    let at = match self.paper.meta.affiliations.iter().position(|a| *a == affiliation) {
                        Some(at) => at,
                        None => {
                            self.paper.meta.affiliations.push(affiliation);
                            self.paper.meta.affiliations.len() - 1
                        }
                    };
                    author.affiliations.push(at);
                }
                authors.push(author);
            }
            if !authors.is_empty() {
                self.paper.meta.authors = authors;
            }
        }
    }

    /// `#let` and `#import`: kept for the formulas and the Typst blocks;
    /// a template imported is read for the layout.
    fn definition(&mut self, e: Expr) {
        if let Expr::ModuleImport(import) = e {
            if let Some(file) = string(import.source()).filter(|f| !f.starts_with('@')) {
                if let Ok(text) = std::fs::read_to_string(file_in(&self.dir, &file)) {
                    // Its rules for the layout, its definitions kept in place
                    // of the import.
                    self.rules.push_str(&text);
                    self.rules.push('\n');
                    let root = typst_syntax::parse(&text);
                    if let Some(markup) = root.cast::<ast::Markup>() {
                        for inner in markup.exprs() {
                            if matches!(inner, Expr::LetBinding(_) | Expr::ModuleImport(_)) {
                                self.keep(inner);
                            }
                        }
                    }
                    return;
                }
            }
        }
        self.keep(e);
    }

    /// A definition kept, with the name it binds.
    fn keep(&mut self, e: Expr) {
        let name = match e {
            Expr::LetBinding(b) => match b.kind() {
                ast::LetBindingKind::Closure(name) => name.as_str().to_string(),
                ast::LetBindingKind::Normal(ast::Pattern::Normal(Expr::Ident(name))) => name.as_str().to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        // decker's endnotes, written again on export.
        if name == "decker-endnote" || name == "decker-endnotes" {
            return;
        }
        self.lets.push((name, format!("#{}", src(e))));
    }

    /// `#include "chapter.typ"`: read in its place.
    fn include(&mut self, include: ast::ModuleInclude) {
        let Some(file) = string(include.source()) else {
            self.raw(format!("#{}", src(include)));
            return;
        };
        let path = file_in(&self.dir, &file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.warn(format!("included file {file}: not found"));
            return;
        };
        if self.depth > 8 {
            self.warn(format!("included file {file}: included too deep, left out"));
            return;
        }
        self.flush();
        self.depth += 1;
        let root = typst_syntax::parse(&text);
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| self.dir.clone());
        self.document(&root, &dir);
        self.flush();
        self.depth -= 1;
    }

    /// The layout of the rules read, the definitions kept.
    fn finish(&mut self) {
        #[cfg(feature = "typst")]
        if !self.rules.trim().is_empty() {
            let (mut layout, notes) = deck_typst::paper::layout::from_template(&self.rules);
            if layout.name.trim().is_empty() {
                layout.name = "Imported from Typst".into();
            }
            self.paper.layout = layout;
            for note in notes {
                self.warn(format!("layout: {note}"));
            }
        }
        self.paper.layout.endnotes |= self.endnotes;
        self.paper.layout.title_page |= self.title_page;
        self.paper.layout.table_grid |= self.table_grid;
        self.paper.tidy_list_starts();
        // At the top of the document: for the formulas and the blocks of
        // Typst that use them.
        let lets: Vec<&str> = self
            .lets
            .iter()
            .filter(|(name, _)| !self.templates.contains(name))
            .map(|(_, source)| source.as_str())
            .collect();
        if !lets.is_empty() {
            self.paper.math_preamble = lets.join("\n");
        }
    }
}

/// The grid of a figure's body, inside its blocks: `[#block[#grid(…)]]`.
fn find_grid(e: Expr) -> Option<ast::FuncCall> {
    match e {
        Expr::FuncCall(c) if callee(c) == "grid" => Some(c),
        Expr::FuncCall(c) if matches!(callee(c).as_str(), "block" | "box" | "align") => {
            arguments(c).0.into_iter().find_map(find_grid)
        }
        Expr::ContentBlock(b) => {
            let inner: Vec<Expr> = b
                .body()
                .exprs()
                .filter(|e| !matches!(e, Expr::Space(_) | Expr::Parbreak(_) | Expr::Contextual(_)))
                .collect();
            match inner.as_slice() {
                [one] => find_grid(*one),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The number written before an item of a numbered list (`4. Four`).
fn enum_number(item: ast::EnumItem) -> Option<u32> {
    item.number().and_then(|n| u32::try_from(n).ok())
}

/// Whether `e` is `show figure: set block(breakable: true)`.
fn is_breakable_rule(e: Expr) -> bool {
    matches!(e, Expr::ShowRule(_))
        && src(e).split_whitespace().collect::<String>() == "showfigure:setblock(breakable:true)"
}

/// Whether the block is `[#show figure: set block(breakable: true) #figure(…)]`,
/// as decker writes a long table.
fn breakable_figure(b: ast::ContentBlock) -> bool {
    let mut exprs = b.body().exprs().filter(|e| !matches!(e, Expr::Space(_) | Expr::Parbreak(_)));
    exprs.next().is_some_and(is_breakable_rule)
        && exprs.next().is_some_and(|e| matches!(e, Expr::FuncCall(c) if src(c.callee()).trim() == "figure"))
}

/// The source of the one equation of `[#set math.equation(numbering: none); $ … $]`.
fn unnumbered_equation(b: ast::ContentBlock) -> Option<String> {
    let mut equation = None;
    let mut unnumbered = false;
    for e in b.body().exprs() {
        match e {
            Expr::SetRule(set) if src(set.target()).trim() == "math.equation" => {
                unnumbered |= src(set.args()).split_whitespace().collect::<String>().contains("numbering:none")
            }
            Expr::Equation(eq) if eq.block() && equation.is_none() => {
                equation = Some(src(eq.body()).trim().to_string())
            }
            Expr::Space(_) | Expr::Parbreak(_) => {}
            Expr::Text(t) if t.get().trim() == ";" => {}
            _ => return None,
        }
    }
    equation.filter(|_| unnumbered)
}

fn arguments_of(args: ast::Args) -> (Vec<Expr>, Vec<(String, Expr)>) {
    let mut positional = vec![];
    let mut named = vec![];
    for arg in args.items() {
        match arg {
            ast::Arg::Pos(e) => positional.push(e),
            ast::Arg::Named(n) => named.push((n.name().as_str().to_string(), n.expr())),
            ast::Arg::Spread(_) => {}
        }
    }
    (positional, named)
}

#[cfg(test)]
mod tests;
