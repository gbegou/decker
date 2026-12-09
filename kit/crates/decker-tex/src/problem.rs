//! Places in the source ([`Span`]) and the problems met while reading it ([`Problem`]).
//!
//! Reading LaTeX never stops on a mistake in the source: a brace left open, an `\end` with
//! no `\begin`, a macro that calls itself. The reader builds the tree as well as it can
//! and adds a [`Problem`] to a list, with the place and a sentence saying what happened.
//! A problem is data, not a Rust error; the caller turns it into a diagnostic for the
//! person.
//!
//! A place is a [`Span`]: two byte offsets into the source text. From it the line can be
//! found again:
//!
//! ```
//! use decker_tex::Span;
//!
//! let source = "first line\nsecond {line";
//! let brace = Span::new(18, 19);
//! assert_eq!(brace.slice(source), "{");
//! assert_eq!(brace.line(source), 2);
//! ```

use std::fmt;

/// A stretch of the source text, as byte offsets: `start` is the first byte, `end` the
/// byte after the last.
///
/// Offsets count bytes, not characters, because that is how Rust indexes a `String`; a
/// letter such as `é` takes two bytes. Tokens that come out of a macro carry the span of
/// the macro's use, so that every span points into the text the person wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Span {
    /// The offset of the first byte.
    pub start: usize,
    /// The offset just after the last byte.
    pub end: usize,
}

impl Span {
    /// A span from `start` to `end`.
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }

    /// The smallest span that covers both.
    #[must_use]
    pub fn join(self, other: Span) -> Span {
        Span { start: self.start.min(other.start), end: self.end.max(other.end) }
    }

    /// The text of the span in `source`, or an empty text when the span does not fit in it
    /// (a span from another file, say).
    pub fn slice(self, source: &str) -> &str {
        source.get(self.start..self.end).unwrap_or("")
    }

    /// The line the span starts on, counted from 1.
    pub fn line(self, source: &str) -> usize {
        let before = source.get(..self.start).unwrap_or(source);
        before.matches('\n').count() + 1
    }
}

/// What kind of problem was met. Each kind has a short code that does not change
/// ([`ProblemKind::code`]), for a caller that turns problems into diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProblemKind {
    /// A `{` with no `}` to close it.
    UnclosedGroup,
    /// A `}` with no `{` before it.
    UnexpectedClosingBrace,
    /// A `\begin{name}` with no `\end{name}`.
    UnclosedEnvironment,
    /// An `\end{name}` with no `\begin{name}` before it.
    EndWithoutBegin,
    /// A formula opened by `$`, `$$`, `\(` or `\[` and never closed.
    UnclosedMath,
    /// A `\)` or `\]` with no formula to close.
    UnexpectedMathClose,
    /// An optional argument opened by `[` and never closed.
    UnclosedOptionalArgument,
    /// A command that needs an argument and has none.
    MissingArgument,
    /// `\verb` or a verbatim environment whose end is not found.
    UnclosedVerbatim,
    /// A definition (`\newcommand`, `\def`, …) that cannot be read.
    MalformedDefinition,
    /// A definition of a form this reader does not support, such as `\def` with parameters
    /// numbered out of order. It is skipped.
    UnsupportedDefinition,
    /// Macro expansion went on too long: a macro calling itself, or growing without end.
    ExpansionLimit,
    /// Groups, environments or formulas nested deeper than the reader follows.
    NestingLimit,
    /// A file named by `\input` or `\include` that could not be read.
    MissingFile,
    /// `\input` inside `\input` deeper than allowed.
    InputDepthLimit,
}

impl ProblemKind {
    /// A short name for the kind, which does not change: `tex.unclosed-group`.
    pub fn code(self) -> &'static str {
        match self {
            ProblemKind::UnclosedGroup => "tex.unclosed-group",
            ProblemKind::UnexpectedClosingBrace => "tex.unexpected-closing-brace",
            ProblemKind::UnclosedEnvironment => "tex.unclosed-environment",
            ProblemKind::EndWithoutBegin => "tex.end-without-begin",
            ProblemKind::UnclosedMath => "tex.unclosed-math",
            ProblemKind::UnexpectedMathClose => "tex.unexpected-math-close",
            ProblemKind::UnclosedOptionalArgument => "tex.unclosed-optional-argument",
            ProblemKind::MissingArgument => "tex.missing-argument",
            ProblemKind::UnclosedVerbatim => "tex.unclosed-verbatim",
            ProblemKind::MalformedDefinition => "tex.malformed-definition",
            ProblemKind::UnsupportedDefinition => "tex.unsupported-definition",
            ProblemKind::ExpansionLimit => "tex.expansion-limit",
            ProblemKind::NestingLimit => "tex.nesting-limit",
            ProblemKind::MissingFile => "tex.missing-file",
            ProblemKind::InputDepthLimit => "tex.input-depth-limit",
        }
    }
}

/// One problem met while reading: its kind, its place and a sentence for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// What kind of problem it is.
    pub kind: ProblemKind,
    /// Where in the source.
    pub span: Span,
    /// What happened, as a sentence.
    pub message: String,
}

impl Problem {
    /// A problem of a kind at a place.
    ///
    /// `impl Into<String>` accepts a `&str` as well as a `String`: the function converts
    /// it, so callers need not write `.to_string()`.
    pub fn new(kind: ProblemKind, span: Span, message: impl Into<String>) -> Problem {
        Problem { kind, span, message: message.into() }
    }

    /// The line of the source the problem is on, counted from 1.
    pub fn line(&self, source: &str) -> usize {
        self.span.line(source)
    }
}

/// A problem prints as its message.
impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}
