//! The entry points: a [`Reader`] holds the tables (signatures, macros known beforehand,
//! limits) and runs the three steps, tokenizing, expanding and building the tree.
//!
//! ```text
//! source --tokenize--> tokens --expand--> tokens --build--> nodes
//!                                 |
//!                                 +--> definitions recorded in the macro table
//! ```
//!
//! [`read`] and [`read_document`] do the same with the built-in tables.

use crate::document::{cut_after_document, split, Document};
use crate::expand::{expand_keeping, Limits};
use crate::kept::Kept;
use crate::macros::MacroTable;
use crate::parse::build;
use crate::problem::Problem;
use crate::signatures::Signatures;
use crate::token::tokenize;
use crate::tree::Node;

/// What reading a text gives.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    /// The tree.
    pub nodes: Vec<Node>,
    /// The macros known at the end: those given to the reader and those the text defines.
    pub macros: MacroTable,
    /// The problems met, in the order of the source.
    pub problems: Vec<Problem>,
}

/// Reads LaTeX with tables the caller may change.
///
/// ```
/// use decker_tex::Reader;
///
/// let mut reader = Reader::new();
/// // A command of a journal's class: an optional and a mandatory argument.
/// reader.signatures.add_command("affil", "om")?;
/// let parsed = reader.read("\\affil[1]{Observatory}");
/// let affil = parsed.nodes[0].as_command().unwrap();
/// assert_eq!(affil.optional_text(0).as_deref(), Some("1"));
/// assert_eq!(affil.mandatory_text(0).as_deref(), Some("Observatory"));
/// # Ok::<(), decker_tex::TexError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reader {
    /// How many arguments commands and environments take.
    pub signatures: Signatures,
    /// Macros known before reading (from a notations file, say). The text's own
    /// definitions are added to a copy, given back in [`Parsed::macros`].
    pub macros: MacroTable,
    /// The macros that stay in formulas by their name, with their arguments, instead of being
    /// replaced by their body (see [`Kept`]).
    pub kept: Kept,
    /// How far expansion and nesting may go.
    pub limits: Limits,
}

impl Reader {
    /// A reader with the built-in signatures, no macros, and the default limits.
    pub fn new() -> Reader {
        Reader {
            signatures: Signatures::builtin(),
            macros: MacroTable::new(),
            kept: Kept::new(),
            limits: Limits::default(),
        }
    }

    /// Reads a text: a fragment, a formula, or a whole document read as one tree.
    pub fn read(&self, source: &str) -> Parsed {
        let mut problems = Vec::new();
        let tokens = tokenize(source, &mut problems);
        self.finish(tokens, &mut problems)
    }

    /// Reads a document and splits it into preamble and body (see [`Document`]).
    ///
    /// ```
    /// let document = decker_tex::Reader::new().read_document(
    ///     "\\documentclass[11pt]{article}\n\\usepackage{amsmath,graphicx}\n\
    ///      \\begin{document}\nHello.\n\\end{document}\nNotes to self.",
    /// );
    /// assert_eq!(document.class.unwrap().options, ["11pt"]);
    /// assert_eq!(document.packages.len(), 2);
    /// assert_eq!(decker_tex::text_of(&document.body).trim(), "Hello.");
    /// ```
    pub fn read_document(&self, source: &str) -> Document {
        let mut problems = Vec::new();
        let tokens = cut_after_document(tokenize(source, &mut problems));
        let parsed = self.finish(tokens, &mut problems);
        let mut document = Document { macros: parsed.macros, problems: parsed.problems, ..Document::default() };
        split(parsed.nodes, &mut document);
        document
    }

    /// Expands the tokens and builds the tree.
    fn finish(&self, tokens: Vec<crate::token::Token>, problems: &mut Vec<Problem>) -> Parsed {
        let mut macros = self.macros.clone();
        let tokens = expand_keeping(tokens, &mut macros, &self.limits, (&self.kept, &self.signatures), problems);
        // Only now are the macros of the source itself known.
        let mut signatures = std::borrow::Cow::Borrowed(&self.signatures);
        for name in self.kept.keys() {
            // Its arguments go with it: groups, or single tokens.
            let count = macros.get(name).map_or(0, |definition| definition.parameters);
            // `m` is a letter of signatures: this cannot fail.
            let _ = signatures.to_mut().add_command(name, &"m".repeat(count));
        }
        let nodes = build(tokens, &signatures, self.limits.nesting, problems);
        // A stable sort keeps problems at the same place in the order they were found.
        problems.sort_by_key(|problem| problem.span.start);
        Parsed { nodes, macros, problems: std::mem::take(problems) }
    }
}

/// Reads a text with the built-in tables (see [`Reader::read`]).
pub fn read(source: &str) -> Parsed {
    Reader::new().read(source)
}

/// Reads a document with the built-in tables (see [`Reader::read_document`]).
pub fn read_document(source: &str) -> Document {
    Reader::new().read_document(source)
}
