//! A whole document split into its preamble and its body.
//!
//! ```text
//! \documentclass[twocolumn]{aa}           class: aa, options: twocolumn
//! \usepackage[utf8]{inputenc}             packages: inputenc (utf8),
//! \usepackage{amsmath,graphicx}                     amsmath, graphicx
//! \title{On stars}                        preamble: the \title command
//! \begin{document}
//! \maketitle Text.                        body: \maketitle, "Text."
//! \end{document}
//! ```
//!
//! What follows `\end{document}` is ignored, as TeX does: it is often notes the author
//! keeps out of the paper, and may not even be LaTeX. A fragment with no `document`
//! environment is all body.

use crate::macros::MacroTable;
use crate::problem::{Problem, Span};
use crate::token::{Token, TokenKind};
use crate::tree::{Node, NodeKind};

/// A document read whole.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    /// `\documentclass`, if the source has one.
    pub class: Option<DocumentClass>,
    /// The packages of `\usepackage` and `\RequirePackage`, in order, one for each name
    /// (`\usepackage{a,b}` gives two).
    pub packages: Vec<Package>,
    /// The rest of the preamble: what comes before `\begin{document}`, without the class
    /// and the packages (and without the definitions, which are in `macros`).
    pub preamble: Vec<Node>,
    /// What is inside `document`; all of it for a fragment.
    pub body: Vec<Node>,
    /// The macros defined, in the preamble or in the body.
    pub macros: MacroTable,
    /// The problems met while reading.
    pub problems: Vec<Problem>,
}

/// The class of a document: `\documentclass[options]{name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocumentClass {
    /// Its name: `article`, `aa`, `revtex4-2`.
    pub name: String,
    /// Its options, trimmed: `twocolumn`, `11pt`.
    pub options: Vec<String>,
    /// Where the command is.
    pub span: Span,
}

/// A package: `\usepackage[options]{name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Package {
    /// The name between the braces, `amsmath`; a command that names several gives one entry each.
    pub name: String,
    /// The options given with it.
    pub options: Vec<String>,
    /// Where the command is.
    pub span: Span,
}

/// The tokens up to `\end{document}` included: what comes after is not read.
pub(crate) fn cut_after_document(mut tokens: Vec<Token>) -> Vec<Token> {
    let end = tokens.windows(4).position(|window| {
        window[0].is_command("end")
            && window[1].kind == TokenKind::BeginGroup
            && window[2].is_text("document")
            && window[3].kind == TokenKind::EndGroup
    });
    if let Some(end) = end {
        tokens.truncate(end + 4);
    }
    tokens
}

/// The options of a `\documentclass` or a `\usepackage`: the text of the optional
/// argument, cut at commas.
fn options(node: &Node) -> Vec<String> {
    let text = node.as_command().and_then(|command| command.optional_text(0)).unwrap_or_default();
    split_list(&text)
}

/// The name of a class or of packages, as written: `usenix_2019` keeps its `_`,
/// which the tree reads as a subscript.
fn name_text(command: &crate::tree::Command) -> String {
    let mut out = String::new();
    name_into(command.mandatory(0).unwrap_or_default(), &mut out);
    out
}

/// Adds the characters of a name to `out` (see [`name_text`]).
fn name_into(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match &node.kind {
            NodeKind::Subscript(inside) => {
                out.push('_');
                name_into(inside, out);
            }
            NodeKind::Group(inside) => name_into(inside, out),
            _ => out.push_str(&node.text()),
        }
    }
}

/// A list separated by commas, each item trimmed, empty ones left out.
fn split_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|item| !item.is_empty()).map(str::to_string).collect()
}

/// Takes the class and the packages out of the top level of `nodes`, adding them to
/// `document`. Gives the nodes left.
fn take_class_and_packages(nodes: Vec<Node>, document: &mut Document) -> Vec<Node> {
    let mut rest = Vec::new();
    for node in nodes {
        let Some(command) = node.as_command() else {
            rest.push(node);
            continue;
        };
        match command.name.as_str() {
            "documentclass" => {
                let name = name_text(command).trim().to_string();
                document.class = Some(DocumentClass { name, options: options(&node), span: node.span });
            }
            "usepackage" | "RequirePackage" => {
                let names = name_text(command);
                for name in split_list(&names) {
                    document.packages.push(Package { name, options: options(&node), span: node.span });
                }
            }
            _ => rest.push(node),
        }
    }
    rest
}

/// Splits the nodes of a whole source into preamble and body, in `document`.
pub(crate) fn split(nodes: Vec<Node>, document: &mut Document) {
    let Some(at) = nodes.iter().position(|node| node.is_environment("document")) else {
        document.body = take_class_and_packages(nodes, document);
        return;
    };
    let mut nodes = nodes;
    // `drain(..)` takes items out of a list, leaving the others: here the preamble, then
    // the `document` environment; what follows it is dropped.
    let preamble: Vec<Node> = nodes.drain(..at).collect();
    document.preamble = take_class_and_packages(preamble, document);
    if let Some(Node { kind: NodeKind::Environment(environment), .. }) = nodes.into_iter().next() {
        document.body = environment.body;
    }
}
