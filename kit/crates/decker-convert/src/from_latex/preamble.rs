//! What a source says of its page, gathered in one place: the options of its class, the
//! packages it loads, and the commands that set lengths, columns and spacing.
//!
//! Many papers are written with a style of their conference or their own, a `.sty` file
//! beside the source (`acl2020.sty`, `icml2020.sty`, `arxiv.sty`), and it is that file
//! that sets the page: `\setlength\textwidth{16cm}`, `\twocolumn`, `\usepackage{times}`.
//! Such a file is part of the source: it is read too, as if its lines were written where
//! the source loads it.
//!
//! The commands are kept as [`Said`]: a name and its arguments written out as text,
//! which is all the page needs of them. TeX's own way of setting a length,
//! `\oddsidemargin -0.23in` or `\paperwidth=8.5in`, is kept as the `\setlength` it means.

use decker_tex::{Command, Document, Node, NodeKind, Package};

use super::page::source_of;

/// LaTeX's lengths that a preamble sets with TeX's own syntax (`\parskip 6pt`), without
/// `\setlength`, as styles do.
const LENGTHS: [&str; 14] = [
    "textwidth",
    "textheight",
    "oddsidemargin",
    "evensidemargin",
    "topmargin",
    "headheight",
    "headsep",
    "hoffset",
    "voffset",
    "columnsep",
    "paperwidth",
    "paperheight",
    "parindent",
    "parskip",
];

/// One command of a preamble, with its arguments written out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Said {
    /// The name, without its backslash: `setlength`, `geometry`, `twocolumn`.
    pub(super) name: String,
    /// The arguments given, in order, as LaTeX: `\textwidth`, `6.5in`.
    pub(super) arguments: Vec<String>,
}

impl Said {
    /// The argument at a rank, or an empty text.
    pub(super) fn argument(&self, rank: usize) -> &str {
        self.arguments.get(rank).map_or("", String::as_str)
    }
}

/// What a source says of its page.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Preamble {
    /// The options of the class.
    pub(super) class_options: Vec<String>,
    /// The packages loaded, by the source and by its own styles.
    pub(super) packages: Vec<Package>,
    /// The commands, in order: those of the styles, then those of the preamble.
    pub(super) said: Vec<Said>,
    /// The commands of the body outside any group (`\doublespacing` after
    /// `\begin{document}`). They count for the spacing of lines only: a `\onecolumn`
    /// there is for the pages that follow, an appendix, not for the whole document.
    pub(super) body: Vec<Said>,
    /// The font family of the text a style or the preamble names (`\rmdefault`,
    /// redefined to `ptm` for Times), if one does.
    pub(super) roman: Option<String>,
    /// What `\baselinestretch` is redefined to (`\def\baselinestretch{1.4}`, an old
    /// way of `\linespread`), if it is.
    pub(super) baselinestretch: Option<String>,
}

impl Preamble {
    /// What a document says of its page, with what its own styles say: `style` gives the
    /// text of a `.sty` file beside the source by the name of the package, or `None`.
    pub(super) fn of(tree: &Document, style: &dyn Fn(&str) -> Option<String>) -> Preamble {
        let mut preamble = Preamble {
            class_options: tree.class.as_ref().map(|class| class.options.clone()).unwrap_or_default(),
            ..Preamble::default()
        };
        for package in &tree.packages {
            let Some(text) = style(&package.name) else { continue };
            // The style read as the preamble of an empty document, so that its
            // `\usepackage` and `\RequirePackage` are found as packages.
            let read = super::reader().read_document(&format!("{text}\n\\begin{{document}}\\end{{document}}"));
            preamble.roman = defined(&read, "rmdefault").or(preamble.roman);
            preamble.baselinestretch = defined(&read, "baselinestretch").or(preamble.baselinestretch);
            preamble.said.extend(said(&read.preamble));
            preamble.packages.extend(read.packages);
        }
        preamble.packages.extend(tree.packages.iter().cloned());
        preamble.said.extend(said(&tree.preamble));
        preamble.body = said(&tree.body);
        preamble.roman = defined(tree, "rmdefault").or(preamble.roman);
        preamble.baselinestretch = defined(tree, "baselinestretch").or(preamble.baselinestretch);
        preamble
    }

    /// The options a package was loaded with; `None` when it was not loaded.
    pub(super) fn package(&self, name: &str) -> Option<&[String]> {
        self.packages.iter().find(|package| package.name == name).map(|package| package.options.as_slice())
    }
}

/// The text a macro without arguments is defined to in a document (`ptm` for
/// `\rmdefault`), if it is defined.
fn defined(tree: &Document, name: &str) -> Option<String> {
    let definition = tree.macros.get(name)?;
    let text: String = definition
        .body
        .iter()
        .filter_map(|token| match &token.kind {
            decker_tex::TokenKind::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    Some(text.trim().to_string())
}

/// The commands of a list of nodes, outside any group but those of `\AtBeginDocument`,
/// whose commands are said when the document starts.
fn said(nodes: &[Node]) -> Vec<Said> {
    let mut out = Vec::new();
    for (rank, node) in nodes.iter().enumerate() {
        let NodeKind::Command(command) = &node.kind else { continue };
        if command.name == "AtBeginDocument" {
            out.extend(said(command.mandatory(0).unwrap_or_default()));
        } else if LENGTHS.contains(&command.name.as_str()) && command.arguments.is_empty() {
            // `\parskip 6pt`, `\paperwidth=8.5in`: the length is the first word after.
            if let Some(value) = nodes.get(rank + 1).and_then(Node::as_text).and_then(first_word) {
                let arguments = vec![format!("\\{}", command.name), value];
                out.push(Said { name: String::from("setlength"), arguments });
            }
        } else {
            out.push(Said { name: command.name.clone(), arguments: arguments(command) });
        }
    }
    out
}

/// The arguments of a command that were given, written out.
fn arguments(command: &Command) -> Vec<String> {
    command.arguments.iter().filter_map(|argument| argument.value.as_deref()).map(source_of).collect()
}

/// The first word of a text, after an `=`: `-0.23in` of ` -0.23in plus 1pt`.
fn first_word(text: &str) -> Option<String> {
    let text = text.trim_start();
    let text = text.strip_prefix('=').unwrap_or(text).trim_start();
    text.split_whitespace().next().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_beside_the_source_is_read_before_the_preamble() {
        let source = "\\documentclass{article}\n\\usepackage{mystyle}\n\\setlength{\\textwidth}{6in}\n\
                      \\begin{document}\n\\doublespacing\nText.\n\\end{document}\n";
        let style = "\\RequirePackage{times}\n\\oddsidemargin -0.25in\n\\renewcommand{\\rmdefault}{ptm}\n\\def\\baselinestretch{1.4}\n\
                     \\AtBeginDocument{\\twocolumn}\n";
        let tree = super::super::reader().read_document(source);
        let given = |name: &str| (name == "mystyle").then(|| style.to_string());
        let preamble = Preamble::of(&tree, &given);
        assert!(preamble.package("times").is_some());
        assert_eq!(preamble.roman.as_deref(), Some("ptm"));
        assert_eq!(preamble.baselinestretch.as_deref(), Some("1.4"));
        let names: Vec<(&str, &str)> =
            preamble.said.iter().map(|said| (said.name.as_str(), said.argument(1))).collect();
        assert_eq!(names, [("setlength", "-0.25in"), ("twocolumn", ""), ("setlength", "6in")]);
        assert_eq!(preamble.body.iter().map(|said| said.name.as_str()).collect::<Vec<_>>(), ["doublespacing"]);
    }
}
