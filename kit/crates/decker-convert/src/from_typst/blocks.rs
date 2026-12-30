//! The markup of a Typst document, block by block: paragraphs, headings, lists,
//! formulas, code, and the rules (`#set`, `#show`) that give the title block or are kept.
//!
//! Typst's tree has no paragraphs: words, spaces, formulas and calls follow each other in one row.
//! [`Importer::markup`] goes through the row and gathers what belongs to a text, until an empty line
//! or an element that is a block by itself ends the paragraph. A label comes after what it names, so it
//! is given to the block just made.

use typst_syntax::ast::{self, AstNode};

use decker_doc::{Author, BlockAttrs, BlockKind, Code, Equation, Heading, ListItem, Paragraph};
use decker_text::Text;
use decker_typeset::{DEFINITIONS_FILE, TEMPLATE_FILE};

use super::calls::is_block_call;
use super::inline::is_inline;
use super::{arguments_of, callee, formula_of, is_space, source_of, string, Importer};

impl Importer<'_> {
    /// Reads markup as blocks. The elements of a text follow each other up to an empty
    /// line (a "parbreak") or up to an element that is a block by itself.
    pub(super) fn markup(&mut self, markup: ast::Markup) {
        self.row(&markup.exprs().collect::<Vec<_>>());
    }

    /// Reads a row of elements as blocks.
    pub(super) fn row(&mut self, exprs: &[ast::Expr]) {
        let mut text: Vec<ast::Expr> = Vec::new();
        for expr in exprs.iter().copied() {
            match expr {
                ast::Expr::Parbreak(_) => self.paragraph(&mut text),
                // The mark of a first use says nothing: it must not make a sentence of the equation after it.
                ast::Expr::FuncCall(call) if callee(call) == "decker.first-use" => {}
                // A label after a block, on its line or the next, is the block's.
                ast::Expr::Label(label) if text.iter().all(|expr| is_space(expr.to_untyped())) => {
                    text.clear();
                    self.label_last(label);
                }
                // `#text(lang: "fr")[…]` around blocks gives each its language.
                ast::Expr::FuncCall(call)
                    if self.is_language_block(call) && text.iter().all(|expr| is_space(expr.to_untyped())) =>
                {
                    text.clear();
                    self.language_block(call);
                }
                _ if is_inline(expr) => text.push(expr),
                // A call decker does not know, in the middle of a sentence, stays in it.
                ast::Expr::FuncCall(call)
                    if !is_block_call(call) && !text.iter().all(|expr| is_space(expr.to_untyped())) =>
                {
                    text.push(expr)
                }
                _ => {
                    self.paragraph(&mut text);
                    let from = self.blocks.len();
                    self.block(expr);
                    let start = self.source.range(expr.span()).map_or(0, |range| range.start);
                    self.chapters.keep(start, &mut self.blocks, from);
                }
            }
        }
        self.paragraph(&mut text);
    }

    /// Makes a paragraph of the elements of a text gathered so far, and empties them.
    fn paragraph(&mut self, text: &mut Vec<ast::Expr>) {
        let elements = std::mem::take(text);
        if elements.iter().all(|expr| is_space(expr.to_untyped())) {
            return;
        }
        let text = self.text_of(&elements);
        if !text.is_empty() {
            self.push(BlockKind::Paragraph(Paragraph { text }));
        }
    }

    /// Gives a label to the last block, or reports it when there is none.
    fn label_last(&mut self, label: ast::Label) {
        let block = match self.owner {
            Some(owner) => self.blocks.get_mut(owner),
            None => self.blocks.last_mut(),
        };
        match block {
            Some((attrs, _)) if attrs.label.is_none() => attrs.label = Some(label.get().to_string()),
            _ => {
                let message = format!("The label <{}> is on unsupported content: it was left out.", label.get());
                self.report("typst.label", self.line(label.span()), message);
            }
        }
    }

    /// Reads an element that is a block by itself.
    fn block(&mut self, expr: ast::Expr) {
        match expr {
            ast::Expr::Heading(heading) => self.heading(heading),
            ast::Expr::ListItem(item) => self.item(item.body(), 0, None),
            ast::Expr::EnumItem(item) => self.item(item.body(), 0, Some(item.number())),
            ast::Expr::TermItem(item) => {
                let text = self.term(item);
                self.push(BlockKind::Paragraph(Paragraph { text }));
            }
            ast::Expr::Equation(equation) => {
                let source = formula_of(equation);
                self.push(BlockKind::Equation(Equation {
                    source,
                    numbered: self.numbered_equations,
                    ..Equation::default()
                }));
            }
            ast::Expr::Raw(raw) => {
                let source = raw.lines().map(|line| line.get().to_string()).collect::<Vec<_>>().join("\n");
                let language = raw.lang().map(|lang| lang.get().to_string()).unwrap_or_default();
                self.push(BlockKind::Code(Code { source, language, ..Code::default() }));
            }
            ast::Expr::FuncCall(call) => self.call(call),
            ast::Expr::SetRule(rule) => self.set_rule(rule),
            ast::Expr::ShowRule(rule) if self.decker_rule(rule) => {}
            ast::Expr::ShowRule(rule) => {
                self.template(rule);
                self.keep(expr.to_untyped());
            }
            ast::Expr::ModuleImport(import) if is_own_import(import) => {}
            // A block of raw Typst that decker exported, its rules kept inside.
            ast::Expr::ContentBlock(block) if is_raw_of_decker(block) => {
                // It is a block of its own, not joined to those before and after.
                self.after_raw = false;
                self.keep(expr.to_untyped());
                self.after_raw = false;
            }
            ast::Expr::ContentBlock(block) => self.scoped(block.body()),
            _ => self.keep(expr.to_untyped()),
        }
    }

    /// A heading, `= Title <label>`: the label in its title is the heading's.
    fn heading(&mut self, heading: ast::Heading) {
        let mut label = None;
        let exprs: Vec<ast::Expr> = heading
            .body()
            .exprs()
            .filter(|expr| match expr {
                ast::Expr::Label(found) => {
                    label = Some(found.get().to_string());
                    false
                }
                _ => true,
            })
            .collect();
        let text = self.text_of(&exprs);
        // The depth of a heading is the number of its `=`, a small number.
        let level = u8::try_from(heading.depth().get()).unwrap_or(u8::MAX);
        let kind = BlockKind::Heading(Heading { level, text, ..Heading::default() });
        self.push_heading(BlockAttrs { label, ..BlockAttrs::default() }, kind);
    }

    /// A list item at `level`, numbered when `number` is given (`Some(None)` for `+`,
    /// which numbers itself): its text, then the items nested in it, then the
    /// paragraphs that continue it.
    fn item(&mut self, body: ast::Markup, level: u8, number: Option<Option<u64>>) {
        let start = number.flatten().and_then(|number| u32::try_from(number).ok());
        self.item_of(&body.exprs().collect::<Vec<_>>(), level, number.is_some(), start);
    }

    /// A list item made of these elements.
    pub(super) fn item_of(&mut self, exprs: &[ast::Expr], level: u8, ordered: bool, start: Option<u32>) {
        let split = exprs.iter().position(ends_text).unwrap_or(exprs.len());
        let text = self.text_of(&exprs[..split]);
        self.push(BlockKind::ListItem(ListItem { level, ordered, start, text }));
        let mut rest: Vec<ast::Expr> = Vec::new();
        for expr in &exprs[split..] {
            match expr {
                expr if is_list_call(*expr) => {
                    self.continuing(&mut rest);
                    self.inner_list(*expr, level.saturating_add(1));
                }
                ast::Expr::ListItem(item) => self.item(item.body(), level.saturating_add(1), None),
                ast::Expr::EnumItem(item) => self.item(item.body(), level.saturating_add(1), Some(item.number())),
                ast::Expr::Parbreak(_) => self.continuing(&mut rest),
                other => rest.push(*other),
            }
        }
        self.continuing(&mut rest);
    }

    /// What continues the list item before it: a paragraph, a formula, a figure, from the
    /// elements gathered.
    fn continuing(&mut self, text: &mut Vec<ast::Expr>) {
        let elements = std::mem::take(text);
        if elements.iter().all(|expr| is_space(expr.to_untyped())) {
            return;
        }
        let start = self.blocks.len();
        self.row(&elements);
        self.blocks[start..].iter_mut().for_each(|(attrs, _)| *attrs = std::mem::take(attrs).within());
    }

    /// A term and its description, `/ Term: description`, as a paragraph that starts
    /// with the term in bold.
    fn term(&mut self, item: ast::TermItem) -> Text {
        let term: Vec<ast::Expr> = item.term().exprs().collect();
        let description: Vec<ast::Expr> = item.description().exprs().collect();
        let mut markdown = format!("**{}**: ", self.markdown(&term).trim());
        markdown.push_str(self.markdown(&description).trim());
        decker_text::markdown::read(&markdown, &self.names)
    }

    /// A `#set` rule: those of the title block are read, the others kept.
    fn set_rule(&mut self, rule: ast::SetRule) {
        let target = source_of(rule.target().to_untyped());
        let (_, args) = arguments_of(rule.args());
        let names: Vec<&str> = args.iter().map(|(name, _)| name.as_str()).collect();
        match target.as_str() {
            "document" => self.title_block(&args),
            // Read before the blocks, for the numbers of the formulas.
            "math.equation" if names == ["numbering"] => {}
            "text" if names.iter().all(|name| *name == "lang" || *name == "region") => self.set_language(&args),
            _ => {
                if target == "text" {
                    self.set_language(&args);
                }
                self.keep(rule.to_untyped());
            }
        }
    }

    /// The arguments of `#show: template.with(…)` that give the title block, as most
    /// templates name them.
    fn template(&mut self, rule: ast::ShowRule) {
        let ast::Expr::FuncCall(call) = rule.transform() else { return };
        if !callee(call).ends_with(".with") {
            return;
        }
        let (_, args) = arguments_of(call.args());
        self.title_block(&args);
        self.meta_language(&args);
    }

    /// The title block, from the arguments of `#set document(…)` or of a template:
    /// `title`, `author` or `authors`, `abstract`, `keywords`, `date`.
    pub(super) fn title_block(&mut self, args: &[(String, ast::Expr)]) {
        for (name, value) in args {
            match name.as_str() {
                "title" => self.document.meta.title = self.value_text(*value),
                "abstract" => self.document.meta.summary = self.value_text(*value),
                "author" | "authors" => self.document.meta.authors = self.authors(*value),
                "keywords" => self.document.meta.keywords = strings(*value),
                "date" => {
                    if let Some(date) = string(*value) {
                        self.document.meta.date = date;
                    }
                }
                _ => {}
            }
        }
    }

    /// A text given as a value: content in brackets, or a string.
    fn value_text(&mut self, value: ast::Expr) -> Text {
        match value {
            ast::Expr::ContentBlock(block) => {
                let exprs: Vec<ast::Expr> = block.body().exprs().collect();
                self.text_of(&exprs)
            }
            other => Text::plain(&string(other).unwrap_or_default()),
        }
    }

    /// The authors: a name, a list of names, or a list of dictionaries with a `name`, an
    /// `email` and an `affiliation`.
    fn authors(&mut self, value: ast::Expr) -> Vec<Author> {
        let items: Vec<ast::Expr> = match value {
            ast::Expr::Array(array) => array
                .items()
                .filter_map(|item| match item {
                    ast::ArrayItem::Pos(expr) => Some(expr),
                    ast::ArrayItem::Spread(_) => None,
                })
                .collect(),
            other => vec![other],
        };
        let mut authors = Vec::new();
        for item in items {
            let ast::Expr::Dict(dict) = item else {
                authors.push(Author { name: self.value_text(item).to_plain(), ..Author::default() });
                continue;
            };
            let mut author = Author::default();
            for entry in dict.items() {
                let ast::DictItem::Named(pair) = entry else { continue };
                let value = self.value_text(pair.expr()).to_plain();
                match pair.name().as_str() {
                    "name" => author.name = value,
                    "email" => author.email = value,
                    "orcid" => author.orcid = value,
                    "affiliation" | "organization" => {
                        let affiliations = &mut self.document.meta.affiliations;
                        let rank = affiliations.iter().position(|known| *known == value).unwrap_or_else(|| {
                            affiliations.push(value.clone());
                            affiliations.len() - 1
                        });
                        author.affiliations.push(rank);
                    }
                    _ => {}
                }
            }
            authors.push(author);
        }
        authors
    }
}

/// Whether an element ends the text of an item: what follows is a block.
fn ends_text(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::Parbreak(_) | ast::Expr::ListItem(_) | ast::Expr::EnumItem(_) | ast::Expr::TermItem(_) => true,
        ast::Expr::Equation(_) | ast::Expr::Raw(_) => !is_inline(*expr),
        ast::Expr::FuncCall(call) => {
            is_list_call(*expr) || is_block_call(*call) || !is_inline(*expr) && callee(*call).starts_with("decker.")
        }
        _ => false,
    }
}

/// Whether an element is a list written as a call.
fn is_list_call(expr: ast::Expr) -> bool {
    matches!(expr, ast::Expr::FuncCall(call) if matches!(callee(call).as_str(), "list" | "enum"))
}

/// Whether a content block, `#[…]`, is one that keeps in the rules of a block of raw Typst.
fn is_raw_of_decker(block: ast::ContentBlock) -> bool {
    let source = format!("#{}", source_of(block.to_untyped()));
    decker_typeset::raw_as_typed(&source).is_some()
}

/// Whether an import is one decker writes in what it exports for what it brings by itself:
/// its template, and the definitions beside the document.
fn is_own_import(import: ast::ModuleImport) -> bool {
    string(import.source()).is_some_and(|name| [TEMPLATE_FILE, DEFINITIONS_FILE].contains(&name.as_str()))
}

/// A string or an array of strings, as a list.
pub(super) fn strings(value: ast::Expr) -> Vec<String> {
    match value {
        ast::Expr::Array(array) => array
            .items()
            .filter_map(|item| match item {
                ast::ArrayItem::Pos(expr) => string(expr),
                ast::ArrayItem::Spread(_) => None,
            })
            .collect(),
        other => string(other).into_iter().collect(),
    }
}
