//! Reading LaTeX: a tokenizer (aware of comments and verbatim text), a table of macros with
//! real expansion, and a tree of groups, commands with their arguments, environments and
//! formulas.
//!
//! Everything that reads LaTeX (the importer, the layout reader, the notation reader, the
//! conversion of formulas to Typst) works on that tree. This crate only reads: what the
//! tree means for a decker document is decided by those readers.
//!
//! # Example
//!
//! ```
//! use decker_tex::{read_document, MathDelimiter};
//!
//! let source = r"\documentclass{article}
//! \newcommand{\vect}[1]{\mathbf{#1}}
//! \begin{document}
//! \section{Motion}
//! The force is $\vect{F} = m\vect{a}$, see~\cite{newton}.
//! \end{document}";
//!
//! let document = read_document(source);
//! assert!(document.problems.is_empty());
//! assert_eq!(document.class.as_ref().unwrap().name, "article");
//! // The definition is recorded, and taken out of the tree.
//! assert_eq!(document.macros.get("vect").unwrap().parameters, 1);
//!
//! // The body: a section, then a paragraph with a formula and a citation.
//! let body: Vec<_> = document.body.iter().filter(|node| node.as_text() != Some(" ")).collect();
//! let section = body[0].as_command().unwrap();
//! assert_eq!(section.name, "section");
//! assert_eq!(section.mandatory_text(0).as_deref(), Some("Motion"));
//!
//! let formula = body.iter().find_map(|node| node.as_math()).unwrap();
//! assert_eq!(formula.delimiter, MathDelimiter::Dollar);
//! // `\vect{F}` was expanded to `\mathbf{F}`.
//! assert!(formula.body[0].is_command("mathbf"));
//! assert_eq!(formula.body[0].text(), "F");
//!
//! let citation = body.iter().find(|node| node.is_command("cite")).unwrap();
//! assert_eq!(citation.as_command().unwrap().mandatory_text(0).as_deref(), Some("newton"));
//!
//! // Every node knows where it comes from.
//! assert_eq!(citation.span.slice(source), r"\cite{newton}");
//! assert_eq!(citation.span.line(source), 5);
//! ```
//!
//! # Reading order of the modules
//!
//! 1. `problem`: [`Span`], a place in the source, and [`Problem`], what went wrong there.
//! 2. `token`: the tokenizer, [`tokenize`], and what catcodes are.
//! 3. `macros`: the [`MacroTable`] of definitions.
//! 4. `expand`: macro [`expand()`]sion, and why it is bounded ([`Limits`]); `define` reads
//!    the definitions during it.
//! 5. `signatures`: how many arguments each command takes, as data ([`Signatures`]).
//! 6. `tree`: the [`Node`]s of the tree and their accessors.
//! 7. `parse`: building the tree from tokens, and how mistakes are recovered from.
//! 8. `document`: a whole [`Document`] split into preamble and body.
//! 9. `reader`: the entry points, [`Reader`], [`read`] and [`read_document`].
//! 10. `input`: [`inline_inputs`], putting `\input` files in place before reading.
//!
//! # Mistakes in the source
//!
//! Reading never fails. An unbalanced brace, an `\end` with no `\begin`, a macro that
//! calls itself: the tree is built as well as possible, and each problem is given in a
//! list ([`Parsed::problems`], [`Document::problems`]) with its place and a sentence.

mod define;
mod delimited;
mod document;
mod expand;
mod input;
mod kept;
mod macros;
mod parse;
mod problem;
mod reader;
mod signatures;
mod token;
mod tree;

pub use document::{Document, DocumentClass, Package};
pub use expand::{expand, Limits};
pub use input::{inline_inputs, Included, Inlined};
pub use kept::Kept;
pub use macros::{EnvironmentDefinition, Macro, MacroTable};
pub use problem::{Problem, ProblemKind, Span};
pub use reader::{read, read_document, Parsed, Reader};
pub use signatures::{ArgumentKind, Signature, Signatures};
pub use token::{tokenize, untokenize, Token, TokenKind, VERBATIM_ENVIRONMENTS};
pub use tree::{find_all, text_of, Argument, Command, Environment, Math, MathDelimiter, Node, NodeKind};

/// What can go wrong when using this crate. Reading LaTeX does not fail (see
/// [`Problem`]); only a table given by the caller can be wrong.
///
/// `thiserror` writes the code that turns each variant into the message given in its
/// `#[error("…")]` line; `{letters}` in a message is replaced by the field of that name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TexError {
    /// A signature holds a letter other than `s` (first), `o`, `m` and `g`.
    #[error("the signature `{letters}` holds `{letter}`; only `s` (first), `o`, `m` and `g` are known")]
    Signature {
        /// The whole signature.
        letters: String,
        /// The letter not understood.
        letter: char,
    },
}
