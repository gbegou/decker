//! The languages of a Typst source: `#set text(lang: "fr", region: "CA")` for a document
//! or the rest of a scope, and `#text(lang: "fr")[…]` for a passage or a stretch of blocks.
//!
//! The document's language is the tag of the top-level `#set text`; inside a content block
//! the same rule gives the language of the blocks that follow it in that block. A call of
//! `text` that holds only words is a run in that language; one that holds blocks (several
//! paragraphs, a heading, a list) is a block language for each of them. A language that is
//! the one in force is not written: "as around it".
//!
//! The templates decker writes carry the document's language in a dictionary
//! (`meta: ("language": "en", "region": "GB")`), which is read too.

use typst_syntax::ast::{self, AstNode};

use super::inline::is_inline;
use super::{arguments, callee, is_space, named, string, Importer};
use crate::languages::{parse, same};

impl Importer<'_> {
    /// The language in force where the reading is: that of the enclosing `text` call or
    /// scope, else the document's.
    pub(super) fn language_in_force(&self) -> String {
        self.block_language.clone().unwrap_or_else(|| self.document.meta.language.clone())
    }

    /// The tag a call or a rule of `text` gives, from its `lang` and `region` arguments,
    /// completed with what is in force. `None` when it names neither.
    pub(super) fn text_language(&self, args: &[(String, ast::Expr)], current: &str) -> Option<String> {
        let (lang, region) = (named(args, "lang"), named(args, "region"));
        if lang.is_none() && region.is_none() {
            return None;
        }
        let was = parse(current);
        let language = match lang.and_then(string) {
            Some(language) => language,
            // A `region` alone: the language goes on.
            None => was.as_ref().map_or_else(|| String::from("en"), |tag| tag.language.clone()),
        };
        let region = match region {
            Some(expr) => string(expr),
            // The region of a language that goes on is kept; a new language has none yet.
            None if lang.is_none() => was.and_then(|tag| tag.region),
            None => None,
        };
        Some(match region {
            Some(region) => format!("{language}-{region}"),
            None => language,
        })
    }

    /// A rule `#set text(lang:, region:)`: the document's language at the top level, the
    /// language of the blocks that follow when it is inside a content block.
    pub(super) fn set_language(&mut self, args: &[(String, ast::Expr)]) {
        let Some(tag) = self.text_language(args, &self.language_in_force()) else { return };
        if self.scope == 0 {
            self.document.meta.language = tag;
        } else {
            let start = self.blocks.len();
            self.block_language = Some(tag.clone());
            self.scope_language = Some((start, tag));
        }
    }

    /// Reads a content block, `[…]` among blocks: a `#set text` inside it holds to its end.
    pub(super) fn scoped(&mut self, markup: ast::Markup) {
        let outer = (self.block_language.clone(), self.scope_language.take());
        self.scope += 1;
        self.markup(markup);
        self.scope -= 1;
        if let Some((start, tag)) = self.scope_language.take() {
            self.mark_language(start, &tag);
        }
        (self.block_language, self.scope_language) = outer;
    }

    /// Whether a call is `#text(lang: …)[…]` around blocks: it gives its language to each of
    /// them. One that holds words only is a run, read in the text.
    pub(super) fn is_language_block(&self, call: ast::FuncCall) -> bool {
        if callee(call) != "text" {
            return false;
        }
        let (positional, args) = arguments(call);
        let Some(ast::Expr::ContentBlock(block)) = positional.last() else { return false };
        named(&args, "lang").is_some()
            && block.body().exprs().any(|expr| !is_inline(expr) && !is_space(expr.to_untyped()))
    }

    /// Reads the blocks of a `#text(lang: …)[…]` and gives them its language.
    pub(super) fn language_block(&mut self, call: ast::FuncCall) {
        let (positional, args) = arguments(call);
        let Some(ast::Expr::ContentBlock(block)) = positional.last() else { return };
        let tag = self.text_language(&args, &self.language_in_force());
        let outer = self.block_language.clone();
        let start = self.blocks.len();
        if let Some(tag) = &tag {
            self.block_language = Some(tag.clone());
        }
        self.markup(block.body());
        self.block_language = outer;
        if let Some(tag) = tag {
            self.mark_language(start, &tag);
        }
    }

    /// Gives a language to the blocks from `start` on that have none, unless it is the one
    /// in force around them.
    fn mark_language(&mut self, start: usize, tag: &str) {
        if same(tag, &self.document.meta.language) && self.block_language.is_none() {
            return;
        }
        for (attrs, _) in self.blocks.iter_mut().skip(start) {
            if attrs.language.is_none() {
                attrs.language = Some(tag.to_string());
            }
        }
    }

    /// The language of a template's `meta: ("language": "en", "region": "GB")`.
    pub(super) fn meta_language(&mut self, args: &[(String, ast::Expr)]) {
        let Some(ast::Expr::Dict(dict)) = named(args, "meta") else { return };
        let mut pairs: Vec<(String, ast::Expr)> = Vec::new();
        for item in dict.items() {
            if let ast::DictItem::Named(pair) = item {
                let name = match pair.name().as_str() {
                    "language" => "lang",
                    other => other,
                };
                pairs.push((name.to_string(), pair.expr()));
            }
        }
        // Keys written as strings (`"language": …`) are not names in Typst's syntax.
        for item in dict.items() {
            if let ast::DictItem::Keyed(pair) = item {
                let key = string(pair.key()).unwrap_or_default();
                let name = if key == "language" { String::from("lang") } else { key };
                pairs.push((name, pair.expr()));
            }
        }
        if let Some(tag) = self.text_language(&pairs, &self.document.meta.language) {
            self.document.meta.language = tag;
        }
    }
}
