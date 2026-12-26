//! The table of macros a document defines: what `\newcommand`, `\def`, `\let`,
//! `\DeclareMathOperator` and `\newenvironment` record.
//!
//! A macro is a name, a number of parameters and a body of tokens in which `#1`, `#2`, …
//! stand for the arguments. Where the macro is used, the expansion (see
//! [`expand`](crate::expand())) replaces the use by the body with the arguments put in.
//!
//! ```text
//! \newcommand{\norm}[1]{\lVert #1 \rVert}      defines: norm, 1 parameter
//! $\norm{x}$                                   reads as: $\lVert x \rVert$
//! ```
//!
//! The caller may also fill the table before reading, for macros defined elsewhere:
//!
//! ```
//! use decker_tex::Reader;
//!
//! let mut reader = Reader::new();
//! reader.macros.define("R", 0, "\\mathbb{R}");
//! let parsed = reader.read("$x \\in \\R$");
//! let formula = parsed.nodes[0].as_math().unwrap();
//! assert!(formula.body.iter().any(|node| node.is_command("mathbb")));
//! ```

use std::collections::{BTreeMap, BTreeSet};

use crate::problem::Span;
use crate::token::{tokenize, Token};

/// One macro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    /// Its name, without the backslash.
    pub name: String,
    /// How many arguments it takes, from 0 to 9.
    pub parameters: usize,
    /// When the first argument is optional (`\newcommand{\a}[2][x]{…}`), what it is when
    /// left out.
    pub default: Option<Vec<Token>>,
    /// What a use of it is replaced by, with [`TokenKind::Parameter`](crate::TokenKind)
    /// tokens where the arguments go.
    pub body: Vec<Token>,
    /// The parameter text of a `\def` that has more than `#1#2…`: what must come right
    /// after the name, then what ends each argument (`\def\upto#1.{…}` gives `[[], ["."]]`).
    /// Empty for every other macro, whose arguments are groups or single tokens.
    pub delimiters: Vec<Vec<Token>>,
    /// Whether the body is read again for macros once put in. It is not for `\let\a\b`
    /// when `\b` is not a macro of the document: `\a` then means what `\b` meant at that
    /// moment, even if `\b` is redefined later (a common idiom to wrap a command).
    pub rescan: bool,
    /// Where the definition is.
    pub span: Span,
}

/// One environment defined by `\newenvironment`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentDefinition {
    /// The word between the braces of `\begin{…}`.
    pub name: String,
    /// How many arguments `\begin{name}` takes.
    pub parameters: usize,
    /// When the first argument is optional, what it is when left out.
    pub default: Option<Vec<Token>>,
    /// What `\begin{name}` and its arguments are replaced by.
    pub begin: Vec<Token>,
    /// What `\end{name}` is replaced by.
    pub end: Vec<Token>,
    /// Where the definition is.
    pub span: Span,
}

/// The macros and environments known while reading.
///
/// Definitions are global: TeX forgets a definition made inside a group at the end of the
/// group, but papers almost never rely on that, and keeping every definition makes the
/// table simpler to read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroTable {
    /// Macros by name. A `BTreeMap` is a map kept sorted by its keys, so that listing the
    /// macros gives them in a stable order.
    macros: BTreeMap<String, Macro>,
    /// The commands whose definitions in the source are not taken.
    unchanged: BTreeSet<String>,
    /// Environments by name.
    environments: BTreeMap<String, EnvironmentDefinition>,
}

impl MacroTable {
    /// An empty table.
    pub fn new() -> MacroTable {
        MacroTable::default()
    }

    /// Defines a macro from LaTeX source: `define("norm", 1, "\\lVert #1 \\rVert")`.
    pub fn define(&mut self, name: &str, parameters: usize, body: &str) {
        let body = tokenize(body, &mut Vec::new());
        let definition = Macro {
            name: name.to_string(),
            parameters,
            default: None,
            body,
            delimiters: Vec::new(),
            rescan: true,
            span: Span::default(),
        };
        self.insert(definition);
    }

    /// Keeps the meaning of a command whatever the source defines it to be: a program that knows what
    /// `\section` is reads a document that changes its looks (`\renewcommand{\section}{\@startsection…}`).
    ///
    /// ```
    /// let mut reader = decker_tex::Reader::new();
    /// reader.macros.keep("section");
    /// let parsed = reader.read(r"\renewcommand{\section}{\bf}\section{Tides}");
    /// assert!(parsed.nodes.iter().any(|node| node.is_command("section")));
    /// ```
    pub fn keep(&mut self, name: &str) {
        self.macros.remove(name);
        self.unchanged.insert(name.to_string());
    }

    /// Adds a macro, or replaces the one of the same name; nothing for a command that keeps its meaning
    /// ([`MacroTable::keep`]).
    pub fn insert(&mut self, definition: Macro) {
        if self.unchanged.contains(&definition.name) {
            return;
        }
        self.macros.insert(definition.name.clone(), definition);
    }

    /// Adds an environment, or replaces the one of the same name.
    pub fn insert_environment(&mut self, definition: EnvironmentDefinition) {
        self.environments.insert(definition.name.clone(), definition);
    }

    /// The macro of that name (without the backslash), if defined.
    pub fn get(&self, name: &str) -> Option<&Macro> {
        self.macros.get(name)
    }

    /// The environment of that name, if defined.
    pub fn environment(&self, name: &str) -> Option<&EnvironmentDefinition> {
        self.environments.get(name)
    }

    /// Whether a macro of that name is defined.
    pub fn contains(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }

    /// The macros, sorted by name.
    pub fn macros(&self) -> Vec<&Macro> {
        self.macros.values().collect()
    }

    /// The environments, sorted by name.
    pub fn environments(&self) -> Vec<&EnvironmentDefinition> {
        self.environments.values().collect()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.macros.is_empty() && self.environments.is_empty()
    }
}
