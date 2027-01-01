//! What decker itself exports (`typst_project`): the functions of `decker.typ` read back as the
//! blocks and the texts they were written from, so that a paper can leave decker, be worked on in
//! Typst, and come back.
//!
//! The settings of the page are not read: the source holds them worked out (each size, each
//! margin), not the layout they were worked out from. Nor are the notations, whose names stay
//! usable through their module. Both are said.

use typst_syntax::ast::{self, AstNode};

use decker_doc::{
    Author, BlockAttrs, BlockKind, Code, Column, Credit, CreditPlace, Crop, Equation, Figure, Listing, Merge, Picture,
    PictureInfo, Quote, Styled, Table, Theorem,
};
use decker_layout::FloatPlace;
use decker_text::{Change, Revision, Text};

use super::blocks::strings;
use super::calls::aligns;
use super::{arguments, arguments_of, callee, formula_of, named, share, source_of, string, Importer};

/// The functions of decker's template that make a part of a text.
const INLINE: [&str; 17] = [
    "decker.acronym",
    "decker.anchor",
    "decker.bare",
    "decker.broken-math",
    "decker.code",
    "decker.commented",
    "decker.deleted",
    "decker.endnote",
    "decker.first-use",
    "decker.index",
    "decker.inserted",
    "decker.missing",
    "decker.in-parens",
    "decker.in-sentence",
    "decker.indent",
    "decker.joined-by",
    "decker.page-of",
];

/// Whether a function is one of decker's that make a part of a text.
pub(super) fn is_inline(name: &str) -> bool {
    INLINE.contains(&name) || name == "decker.styled-text"
}

/// The items of an array; the value itself when it is not one.
fn items(value: ast::Expr) -> Vec<ast::Expr> {
    match value {
        ast::Expr::Array(array) => array
            .items()
            .filter_map(|item| match item {
                ast::ArrayItem::Pos(expr) => Some(expr),
                ast::ArrayItem::Spread(_) => None,
            })
            .collect(),
        ast::Expr::Parenthesized(inside) => items(inside.expr()),
        other => vec![other],
    }
}

/// The pairs of a dictionary; none when the value is not one.
fn pairs(value: ast::Expr) -> Vec<(String, ast::Expr)> {
    let ast::Expr::Dict(dict) = value else { return Vec::new() };
    let pairs = dict.items().filter_map(|item| match item {
        ast::DictItem::Named(pair) => Some((pair.name().as_str().to_string(), pair.expr())),
        ast::DictItem::Keyed(pair) => Some((string(pair.key())?, pair.expr())),
        ast::DictItem::Spread(_) => None,
    });
    pairs.collect()
}

/// Whether a value is written `true`.
fn is_true(value: Option<ast::Expr>) -> bool {
    value.is_some_and(|value| source_of(value.to_untyped()) == "true")
}

/// A whole number, as a rank or a count.
fn count(value: Option<ast::Expr>) -> Option<usize> {
    match value {
        Some(ast::Expr::Int(number)) => usize::try_from(number.get()).ok(),
        _ => None,
    }
}

/// The call in a value, its box or its brackets taken away.
fn call_in(value: ast::Expr) -> Option<ast::FuncCall> {
    match value {
        ast::Expr::FuncCall(call) if matches!(callee(call).as_str(), "box" | "block") => {
            arguments(call).0.first().copied().and_then(call_in)
        }
        ast::Expr::FuncCall(call) => Some(call),
        ast::Expr::ContentBlock(block) => {
            let mut inside = block.body().exprs().filter(|expr| !super::is_space(expr.to_untyped()));
            let only = inside.next().filter(|_| inside.next().is_none());
            only.and_then(call_in)
        }
        _ => None,
    }
}

impl Importer<'_> {
    /// Reads a call of a function of decker's template at the level of the blocks. Whether it
    /// was one.
    pub(super) fn decker_block(&mut self, call: ast::FuncCall) -> bool {
        let name = callee(call);
        let (positional, args) = arguments(call);
        let wide = is_true(named(&args, "wide"));
        let last = positional.last().copied();
        let made = match name.as_str() {
            "block" | "notation-nomenclature" | "notation-acronyms" => self.listing(call),
            "decker.figure-block" => positional.first().and_then(|pictures| self.decker_figure(*pictures, &args)),
            "decker.table-block" => positional.first().map(|cells| self.decker_table(*cells, &args)),
            "decker.code-block" => positional.first().copied().and_then(string).map(|source| {
                let language = named(&args, "language").and_then(string).unwrap_or_default();
                BlockKind::Code(Code { source, language, caption: self.caption(&args) })
            }),
            "decker.equation" | "decker.row-equation" => match last {
                Some(ast::Expr::Equation(equation)) => {
                    let source = formula_of(equation);
                    Some(BlockKind::Equation(Equation {
                        source,
                        numbered: named(&args, "numbered").is_none_or(|numbered| is_true(Some(numbered))),
                        alt: named(&args, "alt").and_then(string).unwrap_or_default(),
                        aligned: named(&args, "first").is_some_and(|first| !is_true(Some(first))),
                        lettered: named(&args, "letter").and_then(string).is_some_and(|letter| letter == "a"),
                    }))
                }
                _ => None,
            },
            "decker.theorem-block" => {
                let kind = named(&args, "kind").and_then(string).unwrap_or_else(|| "theorem".to_string());
                let name = named(&args, "name").and_then(string).unwrap_or_default();
                return self
                    .with_rest(last, |text| BlockKind::Theorem(Theorem { kind, name, text, ..Theorem::default() }));
            }
            "decker.quote-block" => return self.with_rest(last, |text| BlockKind::Quote(Quote { text })),
            "decker.styled-block" => {
                let style = positional.first().copied().and_then(string).unwrap_or_default();
                return self.with_rest(last, |text| BlockKind::Styled(Styled { style, text }));
            }
            "decker.subject" => return self.letter(),
            // A chapter starts a page by the layout.
            "decker.chapter-page" => return true,
            // What stays on one page comes from what it is.
            "decker.keep" | "decker.with-next" => {
                let Some(ast::Expr::ContentBlock(block)) = last else { return false };
                self.markup(block.body());
                return true;
            }
            "decker.landscape" | "decker.own-page" | "decker.inserted-block" | "decker.deleted-block" => {
                return self.around_blocks(&name, last)
            }
            "list" | "enum" => return self.list_call(&name, &positional, &args, 0),
            _ => None,
        };
        let Some(kind) = made else { return false };
        self.push(kind);
        if let Some((attrs, _)) = self.blocks.last_mut() {
            attrs.wide = wide;
            // An equation of a row has its label in the call.
            if let Some(ast::Expr::Label(label)) = named(&args, "name") {
                attrs.label = Some(label.get().to_string());
            }
        }
        true
    }

    /// The subject of a letter, which is the title of the document: what has one is a letter.
    fn letter(&mut self) -> bool {
        if let Some(letter) = decker_layout::newest_base("Letter") {
            self.document.layout = letter.clone();
        }
        true
    }

    /// Reads a rule that decker writes at the start of what it exports, or of the appendices.
    /// Whether it was one.
    pub(super) fn decker_rule(&mut self, rule: ast::ShowRule) -> bool {
        let written = source_of(rule.to_untyped());
        let (name, args) = match rule.transform() {
            ast::Expr::FuncCall(call) => (callee(call), arguments_of(call.args()).1),
            other => (source_of(other.to_untyped()), Vec::new()),
        };
        match name.as_str() {
            "decker.document.with" => {
                self.exported = true;
                self.numbered_equations = true;
                let meta = named(&args, "meta").map(pairs).unwrap_or_default();
                self.decker_meta(&meta);
                let message = "The layout of the page was not imported: choose one in the document.".to_string();
                self.mention("decker layout", "typst.decker-layout", self.line(rule.span()), message);
            }
            "decker.appendices" | "decker.appendices.with" => self.appendix_next = true,
            "decker.main-matter" | "decker.main-matter.with" => {}
            // The other rules decker writes at the start.
            _ => {
                let written = written.trim_start_matches('#');
                let letters =
                    written.starts_with("show regex(") && name.is_empty() && written.contains(": set text(font: ");
                return self.exported && (written == "show ref: box" || letters);
            }
        }
        true
    }

    /// The title block of what decker exported.
    fn decker_meta(&mut self, meta: &[(String, ast::Expr)]) {
        let plain: Vec<(String, ast::Expr)> = meta.iter().filter(|(name, _)| name != "authors").cloned().collect();
        self.title_block(&plain);
        let text = |name: &str| named(meta, name).and_then(string);
        if let Some(language) = text("language") {
            self.document.meta.language = match text("region") {
                Some(region) => format!("{language}-{region}"),
                None => language,
            };
        }
        self.document.meta.affiliations = named(meta, "affiliations").map(strings).unwrap_or_default();
        let authors = named(meta, "authors").map(items).unwrap_or_default();
        let authors = authors.into_iter().map(|author| {
            let facts = pairs(author);
            let text = |name: &str| named(&facts, name).and_then(string).unwrap_or_default();
            // Institutions count from 1 on the page.
            let ranks = named(&facts, "affiliations").map(items).unwrap_or_default();
            let affiliations = ranks.into_iter().filter_map(|rank| count(Some(rank))?.checked_sub(1)).collect();
            let corresponding = is_true(named(&facts, "corresponding"));
            Author {
                name: text("name"),
                email: text("email"),
                orcid: text("orcid"),
                affiliations,
                corresponding,
                ..Author::default()
            }
        });
        self.document.meta.authors = authors.collect();
    }

    /// The caption among the arguments of a call.
    fn caption(&mut self, args: &[(String, ast::Expr)]) -> Text {
        named(args, "caption").map(|caption| self.body_text(caption)).unwrap_or_default()
    }

    /// The text of a value: content in brackets, or a formula or a call alone, for which decker
    /// writes none.
    fn body_text(&mut self, value: ast::Expr) -> Text {
        match value {
            ast::Expr::None(_) => Text::new(),
            ast::Expr::ContentBlock(block) => self.text_of(&block.body().exprs().collect::<Vec<_>>()),
            other => self.text_of(&[other]),
        }
    }

    /// A figure of one picture or of several, with their captions and labels.
    fn decker_figure(&mut self, pictures: ast::Expr, args: &[(String, ast::Expr)]) -> Option<BlockKind> {
        let panels = named(args, "panels").map(items).unwrap_or_default();
        // Row by row, `((40%, 60%), (50%,))`: one after the other here.
        let rows = named(args, "widths").map(items).unwrap_or_default();
        let widths: Vec<Option<f64>> = rows.into_iter().flat_map(items).map(share).collect();
        let mut found = Vec::new();
        for (rank, picture) in items(pictures).into_iter().enumerate() {
            let mut call = call_in(picture)?;
            let mut credit = None;
            if callee(call) == "decker.credited" {
                let (inside, _) = arguments(call);
                credit = inside.get(1).copied().and_then(credit_of);
                call = call_in(*inside.first()?)?;
            }
            let (positional, facts) = arguments(call);
            let source = positional.first().copied().and_then(string)?;
            let alt = named(&facts, "alt").and_then(string).unwrap_or_default();
            let panel = panels.get(rank).map(|panel| pairs(*panel)).unwrap_or_default();
            let label = match named(&panel, "label") {
                Some(ast::Expr::Label(label)) => Some(label.get().to_string()),
                _ => None,
            };
            let caption = self.caption(&panel);
            if let Some(credit) = credit.clone() {
                let info = PictureInfo { file: source.clone(), credit, ..PictureInfo::default() };
                self.document.meta.set_picture(info);
            }
            found.push(Picture {
                source,
                alt,
                label,
                caption,
                width: widths.get(rank).copied().flatten(),
                crop: named(&facts, "crop").map(crop),
                credit: if credit.is_some() { CreditPlace::Under } else { CreditPlace::Hidden },
                unread: None,
            });
        }
        let width = named(args, "width").and_then(share);
        Some(BlockKind::Figure(Figure { pictures: found, caption: self.caption(args), width }))
    }

    /// A table, row by row: a cell is a content or, merged, `(colspan: 2, body: [text])`.
    fn decker_table(&mut self, cells: ast::Expr, args: &[(String, ast::Expr)]) -> BlockKind {
        let lines = items(cells);
        let width = Table::width(lines.len(), count(named(args, "columns")).unwrap_or(1));
        let mut columns = vec![Column::default(); width];
        aligns(named(args, "aligns"), &mut columns);
        let widths = named(args, "widths").map(items).unwrap_or_default();
        columns.iter_mut().zip(widths).for_each(|(column, width)| column.width = share(width));
        let mut rows = vec![vec![Text::new(); width]; lines.len()];
        let mut merges: Vec<Merge> = Vec::new();
        for (row, line) in lines.into_iter().enumerate() {
            let mut column = 0;
            for cell in items(line) {
                let facts = pairs(cell);
                let covered = |column: usize| {
                    merges.iter().any(|merge| {
                        (merge.row..merge.row + merge.rows).contains(&row)
                            && (merge.column..merge.column + merge.columns).contains(&column)
                    })
                };
                while column < width && covered(column) {
                    column += 1;
                }
                if column == width {
                    break;
                }
                rows[row][column] = self.body_text(named(&facts, "body").unwrap_or(cell));
                let spans = [count(named(&facts, "rowspan")), count(named(&facts, "colspan"))];
                let [rows, columns] = spans.map(|span| Table::width(1, span.unwrap_or(1)));
                if rows > 1 || columns > 1 {
                    merges.push(Merge { row, column, rows, columns });
                }
                column += 1;
            }
        }
        let header_rows = count(named(args, "header")).unwrap_or(0);
        BlockKind::Table(
            Table { columns, rows, header_rows, merges, caption: self.caption(args), ..Table::default() }.settled(),
        )
    }

    /// A list the document makes of itself, in the block decker puts it in.
    fn listing(&mut self, call: ast::FuncCall) -> Option<BlockKind> {
        let inner = call_in(ast::Expr::FuncCall(call))?;
        let (positional, _) = arguments(inner);
        Some(BlockKind::Listing(match callee(inner).as_str() {
            "notation-nomenclature" => Listing::Symbols,
            "notation-acronyms" => Listing::Acronyms,
            "bibliography" => {
                self.document.meta.bibliography = positional.first().map(|files| strings(*files)).unwrap_or_default();
                Listing::Bibliography
            }
            "decker.picture-credits" => Listing::Credits,
            "decker.listing" => match positional.first().copied().and_then(string)?.as_str() {
                "contents" => Listing::Contents,
                "figures" => Listing::Figures,
                "tables" => Listing::Tables,
                "listings" => Listing::Codes,
                "index" => Listing::Index,
                _ => return None,
            },
            _ => return None,
        }))
    }

    /// Makes a block of the first paragraph of a content; what follows in it continues the
    /// block. Whether there was a content.
    fn with_rest(&mut self, body: Option<ast::Expr>, make: impl FnOnce(Text) -> BlockKind) -> bool {
        let exprs: Vec<ast::Expr> = match body {
            Some(ast::Expr::ContentBlock(block)) => block.body().exprs().collect(),
            Some(other) => vec![other],
            None => return false,
        };
        let first = exprs.iter().take_while(|expr| super::inline::is_inline(**expr)).count();
        let text = self.text_of(&exprs[..first]);
        self.push(make(text));
        let start = self.blocks.len();
        self.row(&exprs[first..]);
        self.blocks[start..].iter_mut().for_each(|(attrs, _)| *attrs = std::mem::take(attrs).within());
        self.owner = start.checked_sub(1);
        true
    }

    /// Reads the blocks in a call that is around them: a page turned sideways or a figure's own, a block added or
    /// removed. Whether there were any.
    fn around_blocks(&mut self, name: &str, body: Option<ast::Expr>) -> bool {
        let start = self.blocks.len();
        match body {
            Some(ast::Expr::ContentBlock(block)) => self.markup(block.body()),
            Some(other) => self.row(&[other]),
            None => return false,
        }
        // Who changed it and when is not in the source.
        let change = if name == "decker.inserted-block" { Change::Inserted } else { Change::Deleted };
        for (attrs, _) in &mut self.blocks[start..] {
            if name == "decker.landscape" {
                attrs.landscape = true;
            } else if name == "decker.own-page" {
                attrs.place = Some(FloatPlace::Page);
            } else {
                attrs.revision = Some(Revision { change, author: String::new(), date: String::new() });
            }
        }
        true
    }

    /// A list written as a call, `#list[one][two]`, with the lists inside its items.
    fn list_call(&mut self, name: &str, items: &[ast::Expr], args: &[(String, ast::Expr)], level: u8) -> bool {
        let start = count(named(args, "start")).and_then(|start| u32::try_from(start).ok());
        for (rank, item) in items.iter().enumerate() {
            let exprs: Vec<ast::Expr> = match item {
                ast::Expr::ContentBlock(block) => block.body().exprs().collect(),
                other => vec![*other],
            };
            self.item_of(&exprs, level, name == "enum", start.filter(|_| rank == 0));
        }
        true
    }

    /// A list inside an item, written as a call. Whether the element was one.
    pub(super) fn inner_list(&mut self, expr: ast::Expr, level: u8) -> bool {
        let ast::Expr::FuncCall(call) = expr else { return false };
        let name = callee(call);
        let (positional, args) = arguments(call);
        matches!(name.as_str(), "list" | "enum") && self.list_call(&name, &positional, &args, level)
    }

    /// Writes a call of one of decker's functions in a text as Markdown; `None` when it is not
    /// one that can be.
    pub(super) fn decker_inline(&mut self, name: &str, call: ast::FuncCall) -> Option<String> {
        let (positional, args) = arguments(call);
        let word = positional.first().copied().and_then(string);
        Some(match name {
            "decker.missing" => format!("@{}", word?),
            "decker.broken-math" => format!("${}$", word?),
            "decker.anchor" | "decker.first-use" | "decker.indent" => String::new(),
            "decker.acronym" => {
                let key = word?;
                self.names.acronyms.insert(key.clone());
                match named(&args, "form").and_then(string) {
                    Some(form) if form != "auto" => format!("[@{key}]{{.{form}}}"),
                    _ => format!("@{key}"),
                }
            }
            "decker.page-of" | "decker.in-parens" => match positional.first()? {
                ast::Expr::Label(label) => {
                    let class = if name == "decker.page-of" { "page" } else { "parens" };
                    format!("[@{}]{{.{class}}}", label.get())
                }
                _ => return None,
            },
            "decker.in-sentence" => match positional.first()? {
                ast::Expr::Label(label) => format!("@{}", label.get()),
                _ => return None,
            },
            "decker.index" => {
                let parts: Vec<String> = positional.into_iter().filter_map(string).collect();
                format!("[]{{.index entry=\"{}\"}}", parts.join("!"))
            }
            "decker.endnote" => format!("^[{}]", self.inside(&positional).trim()),
            "decker.code" => {
                let words = positional.last().map(|words| self.body_text(*words)).unwrap_or_default();
                super::inline::code_words(&words.to_plain())
            }
            "decker.styled-text" => format!("[{}]{{style=\"{}\"}}", self.inside(&positional), word?),
            "decker.inserted" => format!("[{}]{{.insertion}}", self.inside(&positional)),
            "decker.deleted" => format!("[{}]{{.deletion}}", self.inside(&positional)),
            "decker.commented" => {
                let message = "A comment was left out: only the passage it is on is in the source.".to_string();
                self.mention(name, "typst.decker-comments", self.line(call.span()), message);
                self.inside(&positional)
            }
            _ => return None,
        })
    }

    /// The Markdown of the last argument of a call, in brackets or not.
    pub(super) fn inside(&mut self, positional: &[ast::Expr]) -> String {
        match positional.last() {
            Some(ast::Expr::ContentBlock(block)) => self.markdown(&block.body().exprs().collect::<Vec<_>>()),
            Some(ast::Expr::Str(_)) | None => String::new(),
            Some(other) => self.markdown(&[*other]),
        }
    }

    /// Adds a heading, the first of the appendices when the rule that starts them came before.
    pub(super) fn push_heading(&mut self, attrs: BlockAttrs, mut kind: BlockKind) {
        if let BlockKind::Heading(heading) = &mut kind {
            heading.appendix = std::mem::take(&mut self.appendix_next);
        }
        self.after_raw = false;
        self.owner = None;
        self.blocks.push((attrs, kind));
    }
}

/// What is cut off the edges of a picture, in points: `(left: 10pt, bottom: 5mm, …)`. decker writes
/// lengths in these two units.
fn crop(value: ast::Expr) -> Crop {
    let sides = pairs(value);
    let side = |name: &str| match named(&sides, name) {
        Some(ast::Expr::Numeric(length)) => match length.get() {
            (value, ast::Unit::Mm) => value * 72.0 / 25.4,
            (value, _) => value,
        },
        _ => 0.0,
    };
    Crop { left: side("left"), bottom: side("bottom"), right: side("right"), top: side("top") }
}

/// The credit a call of `credit-line` prints.
fn credit_of(call: ast::Expr) -> Option<Credit> {
    let (positional, facts) = arguments(call_in(call)?);
    let line = positional.first().copied().and_then(string)?;
    Some(Credit::of_line(&line, named(&facts, "address").and_then(string).as_deref()))
}
