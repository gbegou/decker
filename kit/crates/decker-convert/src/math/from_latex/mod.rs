//! LaTeX math to Typst math, for the LaTeX importer.
//!
//! A formula is read by decker-tex (macros already expanded, commands with their
//! arguments, environments) and its tree is written again as Typst math:
//!
//! - the symbols (`\alpha`, `\leq`, `\to`) are found in the table of the opposite
//!   conversion read backwards, so that a symbol goes back and forth unchanged; Typst's
//!   shorthands are preferred where a writer of Typst would use them (`<=`, `->`);
//! - the scripts, fractions and roots are written with the fewest parentheses Typst
//!   needs: `x^2`, `x_(i+1)`, `a/b`, `(a+b)/2`, `sqrt(x)`, `root(3, x)`;
//! - the letters of a formula are kept apart (`ab` is `a b`, since `ab` would be a name
//!   in Typst), and a name is kept apart from a parenthesis after it (`sin (x)`), which
//!   would otherwise call it;
//! - `\left( … \right)` is `lr(( … ))`, the matrices, `array` and `cases` are `mat(…)`
//!   and `cases(…)`, the alignments (`aligned`, `split`) lines of Typst (`&` and `\`);
//! - the fonts are Typst's styles (`\mathbf{x}` is `upright(bold(x))`, `\mathbb{R}` is
//!   `RR`), the texts are texts in quotes, the accents Typst's accents.
//!
//! **Nothing fails.** A command or an environment this conversion does not know is
//! written as its source in quotes (`"\\foo{" x "}"`), so that the formula is still
//! valid Typst and shows what is to be written again, and it is reported as a
//! [`Problem`] with a code that does not change and the command's name. So are the
//! commands converted only roughly (`\boxed`, `\phantom`) and the problems of reading.
//!
//! **Display.** The importer holds a formula as a [`decker_tex::Math`] node:
//! [`math_to_typst`] says whether it is displayed, numbered (`equation`, `align`, …
//! without a star and without `\nonumber` on every line, or with a `\tag`) and of
//! several lines, and gives its labels, taken out of it. [`to_typst`] does the same
//! with a source: a source that is one display environment (`\begin{align}…`) is read
//! as one. [`nodes_to_typst`] converts a body alone, inline.
//!
//! | file | holds |
//! |------|-------|
//! | `mod.rs` | the interface: [`to_typst`], [`nodes_to_typst`], [`math_to_typst`] |
//! | `sequence.rs` | the walk through a list of nodes: text, groups, scripts, `\left` |
//! | `commands.rs` | the commands: symbols, fractions, operators, the unknown ones |
//! | `styles.rs` | the styles of letters, the texts, the accents |
//! | `environments.rs` | matrices, cases, alignments, and the rows of all of them |
//! | `packages.rs` | physics, braket, nicefrac and siunitx (`\ket`, `\SI`…) |
//! | `items.rs` | the Typst being written, its spaces and its parentheses |
//! | `symbols.rs` | the tables: symbols, spaces, operators, delimiters |

mod commands;
mod environments;
mod items;
mod packages;
mod sequence;
mod styles;
mod symbols;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::rc::Rc;

use decker_tex::{Math, MathDelimiter, Node, Span};

use environments::rows;
use items::escape_unmatched;
use sequence::Converter;

/// The code of a command that is not known: written as its source.
pub const UNKNOWN_COMMAND: &str = "math.unknown-command";
/// The code of an environment that is not known: written as its source.
pub const UNKNOWN_ENVIRONMENT: &str = "math.unknown-environment";
/// The code of a command converted only roughly (`\boxed`, `\phantom`).
pub const APPROXIMATED: &str = "math.approximated";
/// The code of a reference in a formula (`\eqref`), written as its key.
pub const REFERENCE: &str = "math.reference";

/// A formula converted to Typst.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Converted {
    /// The Typst math, without `$`.
    pub typst: String,
    /// Whether the formula is displayed on a line of its own.
    pub display: bool,
    /// Whether the formula is numbered: an environment that numbers (`equation`,
    /// `align`…, not starred), unless every line says `\nonumber`; or a `\tag`.
    pub numbered: bool,
    /// Whether the formula has several lines (Typst's `\`).
    pub multiline: bool,
    /// The keys of its `\label`s, in order, taken out of the Typst.
    pub labels: Vec<String>,
    /// Its lines one by one, when several of them have a number of their own (`align`, `gather`); empty for
    /// a formula with one number or none.
    pub lines: Vec<FormulaLine>,
    /// The text of its `\tag`, if any, taken out of the Typst.
    pub tag: Option<String>,
    /// What could not be converted exactly, in the order met.
    pub problems: Vec<Problem>,
}

/// A line of a formula whose lines are numbered one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaLine {
    /// The Typst math, with the `&` it is lined up at.
    pub typst: String,
    /// Whether it has a number: it does unless it says `\nonumber`.
    pub numbered: bool,
    /// The keys of its `\label`s.
    pub labels: Vec<String>,
}

/// Something in a formula that could not be converted exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// A short name that does not change: [`UNKNOWN_COMMAND`], [`UNKNOWN_ENVIRONMENT`],
    /// [`APPROXIMATED`], [`REFERENCE`], or the code of a problem of reading
    /// ([`decker_tex::ProblemKind::code`]).
    pub code: &'static str,
    /// The command or the environment concerned, without its backslash, if any.
    pub name: Option<String>,
    /// What happened, as a sentence.
    pub message: String,
    /// Where, in the source the nodes were read from.
    pub span: Span,
}

impl Problem {
    /// A problem of a kind, about a command or not, at a place.
    pub(super) fn new(code: &'static str, name: Option<&str>, message: impl Into<String>, span: Span) -> Problem {
        Problem { code, name: name.map(str::to_string), message: message.into(), span }
    }
}

/// The environments that number their formula, without their star.
const NUMBERED: &[&str] = &["equation", "align", "gather", "multline", "flalign", "alignat", "eqnarray"];

/// Those of them that number each of their lines.
const NUMBERED_BY_LINE: &[&str] = &["align", "gather", "flalign", "alignat", "eqnarray"];

/// The Typst math of a LaTeX formula, given without its `$` (or as one display
/// environment, `\begin{align}…\end{align}`).
///
/// ```
/// use decker_convert::math::from_latex::to_typst;
///
/// let converted = to_typst(r"\frac{a+b}{2} + \sqrt[3]{x} \leq \mathbb{R}^n");
/// assert_eq!(converted.typst, "(a + b)/2 + root(3, x) <= RR^n");
/// assert!(converted.problems.is_empty());
///
/// let converted = to_typst(r"\begin{align} a &= b \label{eq:a} \\ c &= \foo{d} \end{align}");
/// assert_eq!(converted.typst, "a & = b \\\nc & = \"\\\\foo{\" d \"}\"");
/// assert!(converted.display && converted.numbered && converted.multiline);
/// assert_eq!(converted.labels, ["eq:a"]);
/// assert_eq!(converted.problems[0].code, "math.unknown-command");
/// assert_eq!(converted.problems[0].name.as_deref(), Some("foo"));
/// ```
pub fn to_typst(latex: &str) -> Converted {
    let parsed = decker_tex::read(latex);
    let content: Vec<&Node> =
        parsed.nodes.iter().filter(|node| node.as_text().is_none_or(|t| t.trim() != "")).collect();
    // Pattern matching on a slice: `[node]` is a list of exactly one node.
    let single = match content.as_slice() {
        [node] => node.as_math(),
        _ => None,
    };
    let mut converted = match single {
        Some(math) => math_to_typst(math),
        None => nodes_to_typst(&parsed.nodes),
    };
    let reading = parsed.problems.iter().map(|problem| Problem {
        code: problem.kind.code(),
        name: None,
        message: problem.message.clone(),
        span: problem.span,
    });
    // The problems of reading come first: they are met first.
    converted.problems.splice(0..0, reading);
    converted
}

/// The Typst math of the body of a formula, inline: not displayed, not numbered.
pub fn nodes_to_typst(nodes: &[Node]) -> Converted {
    let mut converter = Converter::default();
    let lines = lines(&mut converter, nodes);
    finish(converter, whole(&lines), false, false)
}

/// The Typst math of a formula of the tree, with what its delimiters or its environment
/// say: displayed, numbered.
///
/// ```
/// let parsed = decker_tex::read(r"\begin{equation*} E = mc^2 \end{equation*}");
/// let math = parsed.nodes[0].as_math().expect("a formula");
/// let converted = decker_convert::math::from_latex::math_to_typst(math);
/// assert_eq!(converted.typst, "E = m c^2");
/// assert!(converted.display && !converted.numbered);
/// ```
pub fn math_to_typst(math: &Math) -> Converted {
    math_with(math, &Rc::default())
}

/// As [`math_to_typst`], the commands of `notations` being names of the document's own: `\velocity`
/// is written `velocity`, `\norm{x}` is `norm(x)`.
pub(crate) fn math_with(math: &Math, notations: &Rc<BTreeSet<String>>) -> Converted {
    let mut converter = Converter { notations: Rc::clone(notations), ..Converter::default() };
    let lines = lines(&mut converter, &math.body);
    let name = match &math.delimiter {
        MathDelimiter::Environment(name) => name.as_str(),
        _ => "",
    };
    let numbered_lines = lines.iter().filter(|line| line.numbered).count();
    let numbered = (NUMBERED.contains(&name) && numbered_lines > 0) || converter.tag.is_some();
    // Columns of equations side by side (`a &= b & c &= d`) stay one formula.
    let most_cells = if name == "eqnarray" { 3 } else { 2 };
    let one_column = rows(&math.body).iter().all(|row| row.len() <= most_cells);
    let apart = NUMBERED_BY_LINE.contains(&name) && numbered_lines > 1 && one_column && converter.tag.is_none();
    let whole = whole(&lines);
    let converted = finish(converter, whole, math.display, numbered);
    let alone = |line: FormulaLine| FormulaLine { typst: escape_unmatched(&line.typst), ..line };
    Converted { lines: if apart { lines.into_iter().map(alone).collect() } else { Vec::new() }, ..converted }
}

/// Whether a command is one this conversion has a meaning for by its name alone: a symbol, an operator.
pub(crate) fn is_known(command: &str) -> bool {
    symbols::symbol(command).is_some()
        || symbols::OPERATORS.contains(&command)
        || symbols::delimiter_command(command).is_some()
        || symbols::SPACES.iter().any(|(name, _)| *name == command)
}

/// The lines of a formula. A bracket opened in one may be closed in another: none is escaped yet.
fn lines(converter: &mut Converter, nodes: &[Node]) -> Vec<FormulaLine> {
    let mut lines = Vec::new();
    for row in &rows(nodes) {
        converter.unnumbered = false;
        let before = converter.labels.len();
        let typst = converter.line(row);
        let labels = converter.labels[before..].to_vec();
        lines.push(FormulaLine { typst, numbered: !converter.unnumbered, labels });
    }
    while lines.last().is_some_and(|line| line.typst.is_empty()) && lines.len() > 1 {
        lines.pop();
    }
    lines
}

/// The Typst of a whole formula from its lines.
fn whole(lines: &[FormulaLine]) -> String {
    escape_unmatched(&lines.iter().map(|line| line.typst.as_str()).collect::<Vec<_>>().join(" \\\n"))
}

/// The result, from what the converter gathered.
fn finish(converter: Converter, typst: String, display: bool, numbered: bool) -> Converted {
    Converted {
        multiline: typst.contains("\\\n"),
        typst,
        display,
        numbered,
        labels: converter.labels,
        lines: Vec::new(),
        tag: converter.tag,
        problems: converter.problems,
    }
}
