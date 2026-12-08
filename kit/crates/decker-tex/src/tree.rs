//! The tree LaTeX is read into: [`Node`]s of text, groups, commands with their arguments,
//! environments, formulas, paragraph breaks and verbatim text.
//!
//! ```text
//! See \cite[p.~2]{knuth}: $x^2$.
//!
//!   Text "See "
//!   Command cite, arguments [optional: "p. 2"] [optional: absent] [mandatory: "knuth"]
//!   Text ": "
//!   Math (inline, $): Text "x", Superscript [Text "2"]
//!   Text "."
//! ```
//!
//! The types are plain enums and structs that own their data, so that a reader of the
//! tree (the importer, the conversion of formulas) can match on them, keep them and send
//! them between threads. Each node has the [`Span`] it was read from.
//!
//! The tree is *recursive*: a [`Node`] holds lists of nodes (the body of a group, of an
//! environment, the arguments of a command). A `Vec<Node>` inside a `Node` is fine for
//! Rust because a `Vec` keeps its items elsewhere in memory; the functions that walk the
//! tree ([`Node::text`]) call themselves on the children.

use crate::problem::Span;
use crate::signatures::ArgumentKind;

/// One piece of the tree and its place in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// What it is.
    pub kind: NodeKind,
    /// Where it was read from. For what a macro produced, the place of the macro's use.
    pub span: Span,
}

/// What a node is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// Text. Spaces and line breaks are one space each; `~` is an unbreakable space
    /// (U+00A0). Ligatures such as `--` and ``` `` ``` are kept as written.
    Text(String),
    /// A group in braces, `{…}`, that is not the argument of a command.
    Group(Vec<Node>),
    /// A command and its arguments: `\section{Introduction}`.
    Command(Command),
    /// `\begin{name}…\end{name}` for an environment that is not a formula.
    Environment(Environment),
    /// A formula: inline or displayed.
    Math(Math),
    /// A blank line.
    ParagraphBreak,
    /// `&`, which separates the cells of a table or an alignment.
    AlignmentTab,
    /// `^` and what it applies to: one character, a group or a command with its
    /// arguments. The base is the node before.
    Superscript(Vec<Node>),
    /// `_` and what it applies to, as for [`NodeKind::Superscript`].
    Subscript(Vec<Node>),
    /// Raw text: `\verb|…|`, or the body of a verbatim environment (which is then the
    /// only node of the environment's body).
    Verbatim(String),
}

/// A command and its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The name, without the backslash: `section`, `\` for `\\`.
    pub name: String,
    /// Whether a star followed the name (`\section*`).
    pub star: bool,
    /// The arguments, one for each in the command's signature, in order, whether given or
    /// not.
    pub arguments: Vec<Argument>,
}

/// An environment, `\begin{name}{arguments}…\end{name}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// The name, with its star if any: `figure*`.
    pub name: String,
    /// The arguments after `\begin{name}`, one for each in its signature.
    pub arguments: Vec<Argument>,
    /// What is between `\begin` and `\end`.
    pub body: Vec<Node>,
}

/// A formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Math {
    /// Whether it is displayed on a line of its own (`$$`, `\[`, `equation`, …) rather
    /// than inline (`$`, `\(`, `math`).
    pub display: bool,
    /// How it was written.
    pub delimiter: MathDelimiter,
    /// The arguments of its environment (`alignat{2}`); empty for the other forms.
    pub arguments: Vec<Argument>,
    /// The formula.
    pub body: Vec<Node>,
}

/// How a formula was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathDelimiter {
    /// `$…$`.
    Dollar,
    /// `$$…$$`.
    DoubleDollar,
    /// `\(…\)`.
    Parenthesis,
    /// `\[…\]`.
    Bracket,
    /// An environment: `equation`, `align*`, … by name.
    Environment(String),
}

/// One argument of a command or an environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argument {
    /// Optional or mandatory.
    pub kind: ArgumentKind,
    /// What was given, without its braces or brackets; `None` when it was left out.
    pub value: Option<Vec<Node>>,
    /// Where it is (empty when left out).
    pub span: Span,
}

impl Node {
    /// A node of a kind at a place.
    pub fn new(kind: NodeKind, span: Span) -> Node {
        Node { kind, span }
    }

    /// The plain text of the node: its text, and that of its groups, of the mandatory
    /// arguments of its commands, of the bodies of its environments and formulas, and its
    /// verbatim text. The commands themselves and optional arguments are left out; a
    /// paragraph break counts as a line break.
    ///
    /// ```
    /// let nodes = decker_tex::read("A \\emph{new} \\cite[p.~1]{knuth} method").nodes;
    /// assert_eq!(decker_tex::text_of(&nodes), "A new knuth method");
    /// ```
    pub fn text(&self) -> String {
        match &self.kind {
            NodeKind::Text(text) | NodeKind::Verbatim(text) => text.clone(),
            NodeKind::Group(nodes) | NodeKind::Superscript(nodes) | NodeKind::Subscript(nodes) => text_of(nodes),
            NodeKind::Command(command) => mandatory_text(&command.arguments),
            NodeKind::Environment(environment) => text_of(&environment.body),
            NodeKind::Math(math) => text_of(&math.body),
            NodeKind::ParagraphBreak => "\n".into(),
            NodeKind::AlignmentTab => " ".into(),
        }
    }

    /// The command, when the node is one.
    pub fn as_command(&self) -> Option<&Command> {
        match &self.kind {
            NodeKind::Command(command) => Some(command),
            _ => None,
        }
    }

    /// The environment, when the node is one.
    pub fn as_environment(&self) -> Option<&Environment> {
        match &self.kind {
            NodeKind::Environment(environment) => Some(environment),
            _ => None,
        }
    }

    /// The formula, when the node is one.
    pub fn as_math(&self) -> Option<&Math> {
        match &self.kind {
            NodeKind::Math(math) => Some(math),
            _ => None,
        }
    }

    /// The text, when the node is text.
    pub fn as_text(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Whether the node is the command of that name (without the backslash).
    pub fn is_command(&self, name: &str) -> bool {
        self.as_command().is_some_and(|command| command.name == name)
    }

    /// Whether the node is the environment of that name.
    pub fn is_environment(&self, name: &str) -> bool {
        self.as_environment().is_some_and(|environment| environment.name == name)
    }

    /// The nodes directly inside this one: a group's, the arguments' of a command (one
    /// after the other), an environment's arguments and body, a formula's body.
    pub fn children(&self) -> Vec<&Node> {
        let arguments = argument_nodes;
        match &self.kind {
            NodeKind::Group(nodes) | NodeKind::Superscript(nodes) | NodeKind::Subscript(nodes) => {
                nodes.iter().collect()
            }
            NodeKind::Command(command) => arguments(&command.arguments),
            NodeKind::Environment(environment) => {
                arguments(&environment.arguments).into_iter().chain(&environment.body).collect()
            }
            NodeKind::Math(math) => arguments(&math.arguments).into_iter().chain(&math.body).collect(),
            _ => Vec::new(),
        }
    }
}

/// The plain text of a list of nodes (see [`Node::text`]).
pub fn text_of(nodes: &[Node]) -> String {
    nodes.iter().map(Node::text).collect()
}

/// Every node of a list and, depth first, every node inside them that `wanted` accepts.
///
/// `&dyn Fn(&Node) -> bool` is any function, or closure, taking a node and saying yes or
/// no; `dyn` means which one is known only when the program runs.
///
/// ```
/// let nodes = decker_tex::read("\\section{A}\\label{a} {\\label{b}}").nodes;
/// let labels = decker_tex::find_all(&nodes, &|node| node.is_command("label"));
/// assert_eq!(labels.len(), 2);
/// ```
pub fn find_all<'a>(nodes: &'a [Node], wanted: &dyn Fn(&Node) -> bool) -> Vec<&'a Node> {
    // The lifetime `'a` says that the nodes found are borrowed from `nodes`.
    let mut found = Vec::new();
    let mut stack: Vec<&Node> = nodes.iter().rev().collect();
    while let Some(node) = stack.pop() {
        if wanted(node) {
            found.push(node);
        }
        stack.extend(node.children().into_iter().rev());
    }
    found
}

/// The nodes of the arguments given, one argument after the other.
fn argument_nodes(arguments: &[Argument]) -> Vec<&Node> {
    arguments.iter().filter_map(|argument| argument.value.as_ref()).flatten().collect()
}

/// The `index`-th argument of `kind` (counted from 0) among `arguments`, if given.
fn nth(arguments: &[Argument], kind: ArgumentKind, index: usize) -> Option<&[Node]> {
    arguments.iter().filter(|argument| argument.kind == kind).nth(index)?.value.as_deref()
}

/// The text of the mandatory arguments.
fn mandatory_text(arguments: &[Argument]) -> String {
    let mandatory = arguments.iter().filter(|argument| argument.kind == ArgumentKind::Mandatory);
    mandatory.filter_map(|argument| argument.value.as_deref()).map(text_of).collect()
}

impl Command {
    /// The `index`-th mandatory argument (from 0), if given.
    ///
    /// ```
    /// let nodes = decker_tex::read("\\frac{a}{b}").nodes;
    /// let fraction = nodes[0].as_command().unwrap();
    /// assert_eq!(fraction.mandatory_text(1).as_deref(), Some("b"));
    /// ```
    pub fn mandatory(&self, index: usize) -> Option<&[Node]> {
        nth(&self.arguments, ArgumentKind::Mandatory, index)
    }

    /// The `index`-th optional argument (from 0), if given.
    pub fn optional(&self, index: usize) -> Option<&[Node]> {
        nth(&self.arguments, ArgumentKind::Optional, index)
    }

    /// The plain text of the `index`-th mandatory argument, if given.
    pub fn mandatory_text(&self, index: usize) -> Option<String> {
        self.mandatory(index).map(text_of)
    }

    /// The plain text of the `index`-th optional argument, if given.
    pub fn optional_text(&self, index: usize) -> Option<String> {
        self.optional(index).map(text_of)
    }
}

impl Environment {
    /// The `index`-th mandatory argument (from 0), if given.
    pub fn mandatory(&self, index: usize) -> Option<&[Node]> {
        nth(&self.arguments, ArgumentKind::Mandatory, index)
    }

    /// The `index`-th optional argument (from 0), if given.
    pub fn optional(&self, index: usize) -> Option<&[Node]> {
        nth(&self.arguments, ArgumentKind::Optional, index)
    }

    /// The plain text of the `index`-th optional argument, if given (`ht` for
    /// `\begin{figure}[ht]`).
    pub fn optional_text(&self, index: usize) -> Option<String> {
        self.optional(index).map(text_of)
    }

    /// The plain text of the body.
    pub fn text(&self) -> String {
        text_of(&self.body)
    }
}

impl Math {
    /// The name of the environment, for a formula written as one.
    pub fn environment(&self) -> Option<&str> {
        match &self.delimiter {
            MathDelimiter::Environment(name) => Some(name),
            _ => None,
        }
    }
}
