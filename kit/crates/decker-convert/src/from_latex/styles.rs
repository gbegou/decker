//! The macros of the author's own styles: `.sty` files beside the source.
//!
//! Many authors keep their macros in a file of their own, `\usepackage{mymacros}`. Such a file
//! is part of the paper. A style of a conference is one too, and there most macros are parts of
//! LaTeX itself, written again to change the page (`\maketitle`, `\section`): expanded, they would
//! turn a document into TeX's inner language.
//!
//! So the document is read without them first. Then come only the macros it lacked: those it
//! uses and nothing knows, when they need nothing of LaTeX's inside. What a style sets of the
//! page is read elsewhere (`preamble.rs`).

use std::collections::BTreeSet;

use decker_tex::{find_all, Document, MacroTable, Node, Package, Reader, TokenKind};

use super::macros::expanded;

/// How many styles may load one another before reading stops: one that loads itself would
/// otherwise never end.
const DEPTH: usize = 8;

/// What the styles beside a source define.
#[derive(Debug, Default)]
pub(super) struct Styles {
    /// Their macros; one defined twice means what the last style says, as in LaTeX.
    macros: MacroTable,
    /// Their `\newtheorem`s.
    theorems: Vec<Node>,
}

impl Styles {
    /// Reads the styles of `packages` that are beside the source: `file` gives the text of a file by
    /// its name.
    pub(super) fn of(packages: &[Package], file: &dyn Fn(&str) -> Option<String>) -> Styles {
        let mut styles = Styles::default();
        styles.load(packages, file, &mut BTreeSet::new(), 0);
        styles
    }

    /// Reads the styles of `packages`, and before each the styles it loads itself.
    fn load(
        &mut self,
        packages: &[Package],
        file: &dyn Fn(&str) -> Option<String>,
        seen: &mut BTreeSet<String>,
        depth: usize,
    ) {
        for package in packages {
            if depth > DEPTH || !seen.insert(package.name.clone()) {
                continue;
            }
            let Some(text) = file(&format!("{}.sty", package.name)) else { continue };
            // Read as the preamble of an empty document, so that what it loads is found.
            let read = super::reader().read_document(&format!("{text}\n\\begin{{document}}\\end{{document}}"));
            self.load(&read.packages, file, seen, depth + 1);
            for definition in read.macros.macros() {
                self.macros.insert(definition.clone());
            }
            let theorems = find_all(&read.preamble, &|node| node.is_command("newtheorem"));
            self.theorems.extend(theorems.into_iter().cloned());
        }
    }

    /// Whether they define nothing.
    pub(super) fn is_empty(&self) -> bool {
        self.macros.is_empty()
    }

    /// The theorems declared, for the preamble of the document.
    pub(super) fn theorems(&self) -> &[Node] {
        &self.theorems
    }

    /// Gives `reader` the macros of `names` that the styles define and that stand by themselves,
    /// their bodies expanded. Says whether there was one.
    pub(super) fn lend(&self, names: &BTreeSet<String>, reader: &mut Reader) -> bool {
        let mut lent = false;
        for name in names {
            let Some(definition) = self.macros.get(name) else { continue };
            let Some(body) = expanded(&definition.body, &self.macros) else { continue };
            // A name with `@` is LaTeX's own workings, and a condition is a program.
            let inner = |kind: &TokenKind| {
                matches!(kind, TokenKind::Command(name) if name.contains('@') || name.starts_with("if")
                    || ["else", "fi", "csname", "expandafter", "futurelet"].contains(&name.as_str()))
            };
            if body.iter().any(|token| inner(&token.kind)) {
                continue;
            }
            // Its place was in the style: the source has none for it.
            let span = decker_tex::Span::default();
            reader.macros.insert(decker_tex::Macro { body, span, ..definition.clone() });
            lent = true;
        }
        lent
    }
}

/// Puts the theorems of the styles in the preamble of `tree`, before its own.
pub(super) fn add_theorems(styles: &Styles, tree: &mut Document) {
    tree.preamble.splice(0..0, styles.theorems().iter().cloned());
}
