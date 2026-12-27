//! Typst math to LaTeX math, for the LaTeX and pandoc exports.
//!
//! A formula is parsed with Typst's own parser of math mode, and its syntax tree is
//! written again in LaTeX, for the packages `amsmath`, `amssymb` and `bm`:
//!
//! - the symbols (`alpha`, `arrow.r`, `lt.eq`, the shorthands `<=`, `->`, the Unicode
//!   characters) are those of Typst's list, found by their character: every spelling
//!   Typst accepts gives the same LaTeX command;
//! - the attachments, fractions and roots drop their grouping parentheses exactly as
//!   Typst does, since the parser marks them;
//! - the functions of Typst's `math` module become the LaTeX commands or environments
//!   (`mat` a `pmatrix`, `cases` a `cases`, `bold` a `\bm`…);
//! - the names the caller declares as notations become the commands of the same name:
//!   `velocity` is `\velocity`, `blq.thickness` is `\blqthickness`, and the call
//!   `re(x)` is `\re{x}`.
//!
//! A name which is neither known to Typst nor a notation is an error, as is what LaTeX
//! cannot say (embedded code, a symbol without a command).
//!
//! **Delimiters.** Typst scales every matched pair to its content. Here a pair takes
//! `\left` and `\right` only when its content is taller than a line: when it holds a
//! fraction, a binomial, a matrix, a vector, cases, a big operator (`\sum`, `\int`…), an
//! operator with limits (`\lim_{…}`), a brace with its annotation, or a `mid`. `(a + b)`
//! and `(x^2)` stay plain. `lr(…)` always scales; `abs`, `norm`, `floor`, `ceil` and
//! `round` follow the rule.
//!
//! **Lines.** An alignment point is `&` and a line break is `\\`, so that a formula of
//! several lines is the content of an `aligned` or `align` environment (see
//! [`Converted`]).
//!
//! | file | holds |
//! |------|-------|
//! | `mod.rs` | the interface: [`to_latex`], [`to_latex_with`], [`convert`] |
//! | `converter.rs` | the walk through the syntax tree: text, symbols, attachments |
//! | `functions.rs` | the calls of notations and of Typst's functions (`frac`, `bold`…) |
//! | `fences.rs` | `lr`, the matrices and cases, the parentheses of a call |
//! | `arguments.rs` | the arguments of a call, sorted |
//! | `output.rs` | the LaTeX being written, and what is known of a piece of it |
//! | `tables.rs` | operators, functions, accents and delimiters |
//! | `symbols.rs` | the symbols of Typst and their LaTeX |

mod arguments;
mod converter;
mod fences;
mod functions;
mod output;
mod symbols;

// The table of symbols is read backwards by the conversion from LaTeX.
pub(crate) use symbols::SYMBOLS;
mod tables;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeSet;

use converter::Converter;
use decker_text::language::has_decimal_comma;

/// The packages every converted formula may need.
pub const PACKAGES: &[&str] = &["amsmath", "amssymb", "bm"];

/// A converted formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    /// The LaTeX source, without delimiters.
    pub latex: String,
    /// Whether the formula has several lines (`\\`): it then needs an environment of
    /// several lines, `aligned` inside an equation, or `align`, `gather` or `split`.
    pub multiline: bool,
    /// Whether the formula has alignment points (`&`): it then needs an environment
    /// that aligns, `aligned`, `align` or `split`.
    pub aligned: bool,
    /// The packages the formula needs: [`PACKAGES`], and `cancel` or `mathrsfs` when it
    /// uses them.
    pub packages: Vec<&'static str>,
}

/// Why a formula could not be written in LaTeX.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    /// The formula is not valid Typst, names something nobody defines, or holds what
    /// LaTeX cannot say. The text is a sentence naming the culprit; the reasons are too
    /// varied to be worth a variant each.
    #[error("{0}")]
    Formula(String),
}

/// The LaTeX source of a formula written in Typst math syntax (what is between the
/// `$`), without delimiters. No name is a notation.
///
/// ```
/// use decker_convert::math::latex::to_latex;
///
/// assert_eq!(to_latex("x_(i+1)^2 + alpha").expect("valid math"), "x_{i+1}^2 + \\alpha");
/// assert_eq!(to_latex("(a/b)").expect("valid math"), "\\left( \\frac{a}{b} \\right)");
/// ```
///
/// # Errors
///
/// When the formula does not parse, uses a name that is neither Typst's nor a notation,
/// or holds what LaTeX cannot say (embedded code, a symbol without a command).
pub fn to_latex(source: &str) -> Result<String, MathError> {
    to_latex_with(source, &|_| false)
}

/// As [`to_latex`], with the names that are notations (`velocity`, `blq.thickness`):
/// they become the LaTeX commands of the same name, and their calls take one group per
/// argument.
///
/// `&dyn Fn(&str) -> bool` is "any function from a name to yes or no", passed by
/// reference: a closure such as `&|name| name == "velocity"` will do.
///
/// ```
/// use decker_convert::math::latex::to_latex_with;
///
/// let latex = to_latex_with("velocity_i + re(x)", &|name| name == "velocity" || name == "re");
/// assert_eq!(latex.expect("valid math"), "{\\velocity}_i + \\re{x}");
/// ```
///
/// # Errors
///
/// As [`to_latex`].
pub fn to_latex_with(source: &str, is_notation: &dyn Fn(&str) -> bool) -> Result<String, MathError> {
    run(source, &|name| is_notation(name).then_some(Arity::Any)).map(|converted| converted.latex)
}

/// A formula as [`convert`] is to be given it when it stands in a text in `language`: where one half is
/// written `0,5`, such a number is put in quotes, which tells its comma from the one of a list. LaTeX puts a space after the latter.
///
/// ```
/// use decker_convert::math::latex::{convert, of_language};
///
/// assert_eq!(convert(&of_language("x = 0,5", "fr"), &|_| None)?.latex, "x = 0{,}5");
/// assert_eq!(convert(&of_language("x = 0,5", "en"), &|_| None)?.latex, "x = 0,5");
/// # Ok::<(), decker_convert::math::latex::MathError>(())
/// ```
pub fn of_language<'a>(formula: &'a str, language: &str) -> Cow<'a, str> {
    if has_decimal_comma(language) {
        decker_typeset::decimal_commas(formula, |number| format!("\"{number}\""))
    } else {
        Cow::Borrowed(formula)
    }
}

/// As [`to_latex_with`], with the number of arguments of each notation, and what the
/// formula needs. A notation without arguments followed by parentheses keeps them
/// (`velocity(x)` is `\velocity(x)`, as in Typst).
///
/// ```
/// use decker_convert::math::latex::convert;
///
/// let notation = |name: &str| (name == "velocity").then_some(0);
/// let converted = convert("a &= velocity(x) \\ &= cancel(b)", &notation).expect("valid math");
/// assert_eq!(converted.latex, "a &= \\velocity(x) \\\\\n&= \\cancel{b}");
/// assert!(converted.multiline && converted.aligned);
/// assert_eq!(converted.packages, ["amsmath", "amssymb", "bm", "cancel"]);
/// ```
///
/// # Errors
///
/// As [`to_latex`], and when a notation is called with the wrong number of arguments.
pub fn convert(source: &str, notation: &dyn Fn(&str) -> Option<usize>) -> Result<Converted, MathError> {
    run(source, &|name| notation(name).map(Arity::Exactly))
}

/// How many arguments a notation takes.
#[derive(Clone, Copy)]
enum Arity {
    /// Unknown: a call gives every argument its group.
    Any,
    /// This many: a call with another number is an error.
    Exactly(usize),
}

/// The question "is this name a notation, and of how many arguments?".
///
/// The `'a` is a lifetime: it says that the function is borrowed from the caller, and
/// that whatever holds it cannot outlive the caller's call.
type Notations<'a> = &'a dyn Fn(&str) -> Option<Arity>;

/// The conversion behind the three public functions.
fn run(source: &str, notation: Notations) -> Result<Converted, MathError> {
    if decker_text::nesting::formula_is_too_deep(source) {
        return Err(MathError::Formula(super::TOO_DEEP.to_string()));
    }
    let root = typst_syntax::parse_math(source);
    if let Some(error) = root.errors().first() {
        return Err(MathError::Formula(format!("the formula is not valid Typst: {}", error.message)));
    }
    let mut converter = Converter { notation, packages: BTreeSet::new(), unknown: Vec::new() };
    let mut out = converter.group(&root)?;
    // The unknown names are gathered rather than stopping at the first, so that the
    // person sees all of them at once.
    if !converter.unknown.is_empty() {
        let names = converter.unknown.join(", ");
        return Err(MathError::Formula(format!("unknown names, neither Typst's nor notations: {names}")));
    }
    if out.mid {
        // `mid` outside of delimiters: there is nothing to scale to.
        out.tex = out.tex.replace("\\middle", "");
    }
    // The lines of a matrix are not those of the formula; those between two brackets are.
    let mut packages = PACKAGES.to_vec();
    packages.extend(converter.packages);
    Ok(Converted { latex: out.tex, multiline: out.lines, aligned: out.aligns, packages })
}
