//! The functions of Typst that make blocks: figures and their pictures, tables,
//! headings written as calls, the bibliography, the lists of contents, quotations,
//! theorems, page breaks. A call of any other function is kept as raw Typst.

use typst_syntax::ast::{self, AstNode};

use decker_doc::{
    Align, BlockAttrs, BlockKind, Code, Column, Equation, Figure, Heading, Listing, Paragraph, Picture, Quote, Table,
    Theorem,
};
use decker_text::Text;

use super::blocks::strings;
use super::{arguments, callee, named, share, source_of, string, Importer};

/// The functions that make a theorem (those of packages such as `ctheorems`, and those
/// a document defines with these names), with the short names authors give some.
const THEOREMS: [(&str, &str); 15] = [
    ("theorem", "theorem"),
    ("lemma", "lemma"),
    ("proposition", "proposition"),
    ("corollary", "corollary"),
    ("definition", "definition"),
    ("remark", "remark"),
    ("example", "example"),
    ("proof", "proof"),
    ("conjecture", "conjecture"),
    ("thm", "theorem"),
    ("lem", "lemma"),
    ("prop", "proposition"),
    ("cor", "corollary"),
    ("defn", "definition"),
    ("rem", "remark"),
];

/// The functions that make a block decker has.
const BLOCK_CALLS: [&str; 9] =
    ["heading", "figure", "image", "table", "bibliography", "outline", "pagebreak", "colbreak", "quote"];

/// Whether a call makes a block decker has: one of [`BLOCK_CALLS`], or a theorem.
pub(super) fn is_block_call(call: ast::FuncCall) -> bool {
    let name = callee(call);
    BLOCK_CALLS.contains(&name.as_str()) || THEOREMS.iter().any(|(own, _)| *own == name)
}

/// The content argument of a call, `[…]`: the last positional one in brackets.
///
/// `'a` is a lifetime: it says that the markup given back lives as long as the tree the
/// arguments come from, not as long as the list that holds them.
fn body<'a>(positional: &[ast::Expr<'a>]) -> Option<ast::Markup<'a>> {
    positional.iter().rev().find_map(|expr| match expr {
        ast::Expr::ContentBlock(block) => Some(block.body()),
        _ => None,
    })
}

/// The one element of content in brackets that is not a space, `[#image("a.png")]`, or
/// the expression itself.
fn unwrapped(expr: ast::Expr) -> ast::Expr {
    let ast::Expr::ContentBlock(block) = expr else { return expr };
    let mut inside = block.body().exprs().filter(|expr| !super::is_space(expr.to_untyped()));
    match (inside.next(), inside.next()) {
        (Some(only), None) => only,
        _ => expr,
    }
}

impl Importer<'_> {
    /// A call at the level of the blocks.
    pub(super) fn call(&mut self, call: ast::FuncCall) {
        let name = callee(call);
        let (positional, args) = arguments(call);
        if self.theorem(&name, &positional, &args) || self.decker_block(call) {
            return;
        }
        let made = match name.as_str() {
            "heading" => self.heading_call(&positional, &args),
            "figure" => self.figure(&positional, &args),
            "image" => self.image(call).map(|picture| figure_of(vec![picture], Text::new(), share_of(call))),
            "table" => self.table(call, Text::new()),
            "bibliography" => {
                self.document.meta.bibliography = positional.first().map(|expr| strings(*expr)).unwrap_or_default();
                Some(BlockKind::Listing(Listing::Bibliography))
            }
            "math.equation" => self.equation_call(&positional, &args),
            "outline" => Some(BlockKind::Listing(outline(&args))),
            "pagebreak" | "colbreak" => Some(BlockKind::PageBreak),
            "quote" => body(&positional).map(|markup| {
                let exprs: Vec<ast::Expr> = markup.exprs().collect();
                BlockKind::Quote(Quote { text: self.text_of(&exprs) })
            }),
            _ => None,
        };
        match made {
            Some(kind) => self.push(kind),
            None => self.keep(call.to_untyped()),
        }
    }

    /// `#math.equation(block: true, alt: "a over b", $ a / b $)`: a formula with words for a
    /// screen reader. `None` for one that stays in the line, whose words have no place here.
    fn equation_call(&self, positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> Option<BlockKind> {
        let ast::Expr::Equation(equation) = positional.first()? else { return None };
        let block = match named(args, "block") {
            Some(ast::Expr::Bool(block)) => block.get(),
            _ => equation.block(),
        };
        let numbered = match named(args, "numbering") {
            None => self.numbered_equations,
            Some(given) => !matches!(given, ast::Expr::None(_)),
        };
        let source = source_of(equation.body().to_untyped()).trim().to_string();
        let alt = named(args, "alt").and_then(string).unwrap_or_default();
        block.then_some(BlockKind::Equation(Equation { source, numbered, alt, ..Equation::default() }))
    }

    /// `#heading(level: 2)[Title]`.
    fn heading_call(&mut self, positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> Option<BlockKind> {
        let markup = body(positional)?;
        let level = match named(args, "level") {
            Some(ast::Expr::Int(level)) => u8::try_from(level.get()).ok()?,
            _ => 1,
        };
        let numbered = !matches!(named(args, "numbering"), Some(ast::Expr::None(_)));
        let exprs: Vec<ast::Expr> = markup.exprs().collect();
        let appendix = std::mem::take(&mut self.appendix_next);
        Some(BlockKind::Heading(Heading {
            level,
            text: self.text_of(&exprs),
            numbered,
            appendix,
            ..Heading::default()
        }))
    }

    /// A figure: of a picture, of pictures in a grid, of a table, of code. `None` for a
    /// figure of anything else, which is kept as it is.
    fn figure(&mut self, positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> Option<BlockKind> {
        let caption = match named(args, "caption") {
            Some(ast::Expr::ContentBlock(block)) => {
                let exprs: Vec<ast::Expr> = block.body().exprs().collect();
                self.text_of(&exprs)
            }
            _ => Text::new(),
        };
        match unwrapped(*positional.first()?) {
            ast::Expr::FuncCall(call) if callee(call) == "image" => {
                let picture = self.image(call)?;
                Some(figure_of(vec![picture], caption, share_of(call)))
            }
            ast::Expr::FuncCall(call) if callee(call) == "table" => self.table(call, caption),
            ast::Expr::FuncCall(call) if callee(call) == "grid" => self.panels(call, caption),
            ast::Expr::Raw(raw) => {
                let source = raw.lines().map(|line| line.get().to_string()).collect::<Vec<_>>().join("\n");
                let language = raw.lang().map(|lang| lang.get().to_string()).unwrap_or_default();
                Some(BlockKind::Code(Code { source, language, caption }))
            }
            _ => None,
        }
    }

    /// A picture, `image("tank.png", alt: "…")`.
    fn image(&mut self, call: ast::FuncCall) -> Option<Picture> {
        let (positional, args) = arguments(call);
        let source = positional.first().copied().and_then(string)?;
        let alt = named(&args, "alt").and_then(string).unwrap_or_default();
        Some(Picture { source, alt, ..Picture::default() })
    }

    /// The pictures of a grid, each an image or a figure of one with its caption, as the
    /// panels of one figure. `None` when the grid holds anything else.
    fn panels(&mut self, grid: ast::FuncCall, caption: Text) -> Option<BlockKind> {
        let (positional, _) = arguments(grid);
        let mut pictures = Vec::new();
        for cell in positional {
            // A cell `[#figure(…) <fig:a>]` gives its panel a label.
            let label = match cell {
                ast::Expr::ContentBlock(block) => block.body().exprs().find_map(|expr| match expr {
                    ast::Expr::Label(label) => Some(label.get().to_string()),
                    _ => None,
                }),
                _ => None,
            };
            let cell = match cell {
                ast::Expr::ContentBlock(block) => {
                    block.body().exprs().find(|expr| matches!(expr, ast::Expr::FuncCall(_)))?
                }
                other => other,
            };
            let ast::Expr::FuncCall(call) = cell else { return None };
            let mut picture = match callee(call).as_str() {
                "image" => self.image(call)?,
                "figure" => match self.figure(&arguments(call).0, &arguments(call).1)? {
                    BlockKind::Figure(mut inner) if inner.pictures.len() == 1 => {
                        let mut picture = inner.pictures.remove(0);
                        picture.caption = inner.caption;
                        picture
                    }
                    _ => return None,
                },
                _ => return None,
            };
            picture.label = label;
            pictures.push(picture);
        }
        Some(figure_of(pictures, caption, None))
    }

    /// A table: its columns, their alignment and widths, its header rows and its cells.
    /// A merged cell is written as one cell, and reported.
    fn table(&mut self, call: ast::FuncCall, caption: Text) -> Option<BlockKind> {
        let (positional, args) = arguments(call);
        let mut columns = columns(named(&args, "columns"));
        aligns(named(&args, "align"), &mut columns);
        let mut header = Vec::new();
        let mut cells = Vec::new();
        for expr in positional {
            match expr {
                ast::Expr::FuncCall(inner) if callee(inner) == "table.header" => {
                    for cell in arguments(inner).0 {
                        header.push(self.cell(cell));
                    }
                }
                ast::Expr::FuncCall(inner) if matches!(callee(inner).as_str(), "table.hline" | "table.vline") => {}
                other => cells.push(self.cell(other)),
            }
        }
        let width = columns.len().max(1);
        let header_rows = header.len().div_ceil(width);
        header.resize(header_rows * width, Text::new());
        let mut all: Vec<Text> = header;
        all.extend(cells);
        let rows: Vec<Vec<Text>> = all
            .chunks(width)
            .map(|row| {
                let mut row = row.to_vec();
                row.resize(width, Text::new());
                row
            })
            .collect();
        Some(BlockKind::Table(Table { columns, rows, header_rows, caption, ..Table::default() }))
    }

    /// The text of a cell: content in brackets, `table.cell(…)[…]`, or a value.
    fn cell(&mut self, expr: ast::Expr) -> Text {
        match expr {
            ast::Expr::ContentBlock(block) => {
                let exprs: Vec<ast::Expr> = block.body().exprs().collect();
                self.text_of(&exprs)
            }
            ast::Expr::FuncCall(call) if callee(call) == "table.cell" => {
                let (positional, args) = arguments(call);
                if named(&args, "colspan").is_some() || named(&args, "rowspan").is_some() {
                    let message = "A merged table cell was converted to a single cell.".to_string();
                    self.mention("merged", "typst.merged-cells", self.line(call.span()), message);
                }
                let exprs: Vec<ast::Expr> =
                    body(&positional).map(|markup| markup.exprs().collect()).unwrap_or_default();
                self.text_of(&exprs)
            }
            ast::Expr::Str(text) => Text::plain(text.get().as_str()),
            other => Text::plain(&source_of(other.to_untyped())),
        }
    }

    /// A theorem, `#theorem(title: [Stokes])[…]`, with the paragraphs that continue it.
    /// Whether the function made one.
    fn theorem(&mut self, name: &str, positional: &[ast::Expr], args: &[(String, ast::Expr)]) -> bool {
        let Some((_, kind)) = THEOREMS.iter().find(|(own, _)| *own == name) else { return false };
        let Some(markup) = body(positional) else { return false };
        let title = named(args, "title").or_else(|| named(args, "name"));
        let name = match title {
            Some(ast::Expr::ContentBlock(block)) => {
                let exprs: Vec<ast::Expr> = block.body().exprs().collect();
                self.text_of(&exprs).to_plain()
            }
            Some(other) => string(other).unwrap_or_default(),
            None => String::new(),
        };
        // The first paragraph is the theorem's text; the others continue it.
        let exprs: Vec<ast::Expr> = markup.exprs().collect();
        let split = exprs.iter().position(|expr| matches!(expr, ast::Expr::Parbreak(_))).unwrap_or(exprs.len());
        let text = self.text_of(&exprs[..split]);
        self.push(BlockKind::Theorem(Theorem { kind: (*kind).to_string(), name, text, ..Theorem::default() }));
        for paragraph in exprs[split..].split(|expr| matches!(expr, ast::Expr::Parbreak(_))) {
            let text = self.text_of(paragraph);
            if !text.is_empty() {
                let attrs = BlockAttrs { continues: true, ..BlockAttrs::default() };
                self.blocks.push((attrs, BlockKind::Paragraph(Paragraph { text })));
            }
        }
        true
    }
}

/// A figure of pictures.
fn figure_of(pictures: Vec<Picture>, caption: Text, width: Option<f64>) -> BlockKind {
    BlockKind::Figure(Figure { pictures, caption, width })
}

/// The width an image asks for, as a share of the text's, `width: 60%`.
fn share_of(call: ast::FuncCall) -> Option<f64> {
    named(&arguments(call).1, "width").and_then(share)
}

/// The list an outline makes: of the figures, the tables or the code when its target
/// says so, of the headings otherwise.
fn outline(args: &[(String, ast::Expr)]) -> Listing {
    let target = named(args, "target").map(|expr| source_of(expr.to_untyped())).unwrap_or_default();
    if target.contains("image") {
        Listing::Figures
    } else if target.contains("table") {
        Listing::Tables
    } else if target.contains("raw") {
        Listing::Codes
    } else {
        Listing::Contents
    }
}

/// The columns of a table: a number of them, or a list of their widths (`1fr`, `30%`,
/// `auto`), whose fractions become shares of the width.
fn columns(value: Option<ast::Expr>) -> Vec<Column> {
    let plain = |count: usize| vec![Column { align: Align::Left, width: None }; count];
    match value {
        Some(ast::Expr::Int(count)) => plain(Table::width(1, usize::try_from(count.get()).unwrap_or(1))),
        Some(ast::Expr::Array(array)) => {
            let widths: Vec<Option<f64>> = array
                .items()
                .map(|item| match item {
                    ast::ArrayItem::Pos(ast::Expr::Numeric(numeric)) => match numeric.get() {
                        (value, ast::Unit::Fr) => Some(value),
                        (value, ast::Unit::Percent) => Some(-value / 100.0),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            let fractions: f64 = widths.iter().flatten().filter(|width| **width > 0.0).sum();
            widths
                .into_iter()
                .map(|width| {
                    // A percentage was kept negative above, to tell it from a fraction.
                    let width = width.map(|width| if width < 0.0 { -width } else { width / fractions });
                    Column { align: Align::Left, width }
                })
                .collect()
        }
        _ => plain(1),
    }
}

/// Sets the alignment of the columns from `align`: one for all, or one for each.
pub(super) fn aligns(value: Option<ast::Expr>, columns: &mut [Column]) {
    let of = |expr: ast::Expr| {
        let text = source_of(expr.to_untyped());
        if text.contains("center") {
            Align::Center
        } else if text.contains("right") || text.contains("end") {
            Align::Right
        } else {
            Align::Left
        }
    };
    match value {
        Some(ast::Expr::Array(array)) => {
            let each = array.items().filter_map(|item| match item {
                ast::ArrayItem::Pos(expr) => Some(of(expr)),
                ast::ArrayItem::Spread(_) => None,
            });
            columns.iter_mut().zip(each).for_each(|(column, align)| column.align = align);
        }
        Some(expr) => columns.iter_mut().for_each(|column| column.align = of(expr)),
        None => {}
    }
}
