//! Typst math to Office Math Markup (OMML), the formulas of Word.
//!
//! The Word export writes each formula of a document as OMML, so that it stays a
//! formula in Word, which the reader can edit, rather than a picture.
//!
//! # OMML in brief
//!
//! OMML is XML in the namespace `m:`. A formula is an `m:oMath` element; inside it:
//!
//! - `m:r` is a *run*, a piece of text set in one style, its characters in `m:t`; its
//!   properties `m:rPr` say upright (`m:sty`), double-struck or script (`m:scr`), or not
//!   math at all (`m:nor`);
//! - `m:f` is a fraction, its numerator in `m:num` and its denominator in `m:den`;
//! - `m:sSup`, `m:sSub` and `m:sSubSup` are a base (`m:e`) with a superscript (`m:sup`),
//!   a subscript (`m:sub`) or both;
//! - `m:rad` is a root, `m:d` delimiters that grow with their content, `m:acc` an
//!   accent, `m:m` a matrix, `m:nary` a big operator (sum, integral) with its operand,
//!   `m:func` a named operator (`sin`) with its operand, `m:eqArr` lines one under the
//!   other.
//!
//! `x^2` is:
//!
//! ```xml
//! <m:oMath>
//!   <m:sSup>
//!     <m:e><m:r><m:t xml:space="preserve">x</m:t></m:r></m:e>
//!     <m:sup><m:r><m:t xml:space="preserve">2</m:t></m:r></m:sup>
//!   </m:sSup>
//! </m:oMath>
//! ```
//!
//! # How
//!
//! A formula is parsed with Typst's own parser of math mode, and its syntax tree is
//! written again as OMML:
//!
//! - the symbols are their characters, which is what Word wants;
//! - attachments are `m:sSub`, `m:sSup` and `m:sSubSup`; fractions `m:f`; roots `m:rad`;
//!   delimiters `m:d`; accents `m:acc`; matrices `m:m`;
//! - a big operator (`sum`, `integral`…) takes what follows it, up to the next relation
//!   or sum, as its operand (`m:nary`); a named operator (`sin`, `lim`…) takes the next
//!   term (`m:func`);
//! - a notation of the document (`velocity`, `dd(f, x)`) is replaced by its definition,
//!   with its arguments.
//!
//! A formula of several lines is an `m:eqArr`, its alignment points (`&`) kept.
//!
//! | file | holds |
//! |------|-------|
//! | `mod.rs` | the interface: [`to_omml`], [`Definition`], [`OmmlError`], [`xml`] |
//! | `write.rs` | the walk of the syntax tree: sequences, symbols, attachments, notations |
//! | `calls.rs` | the functions of Typst's math (`frac`, `mat`, `bold`…) |
//! | `elements.rs` | the OMML elements that hold others (`m:f`, `m:d`, `m:nary`…) |
//! | `arguments.rs` | the arguments of a call, sorted |
//! | `symbols.rs` | the names of Typst besides its symbols: operators, spaces, accents |

mod arguments;
mod calls;
mod elements;
mod symbols;
mod write;

#[cfg(test)]
mod tests;

use typst_syntax::SyntaxNode;

/// What a notation of the document stands for: `velocity` for `bold(u)`, or `dd(f, x)`
/// for `(dif f)/(dif x)`.
#[derive(Debug, Clone, Default)]
pub struct Definition {
    /// How many arguments it takes: 0 for a name alone (`velocity`), 2 for `dd(f, x)`.
    pub arguments: usize,
    /// Its Typst math source, `#1`, `#2`… standing for the arguments.
    pub source: String,
    /// The name of a style applied to all of it: another notation, of one argument,
    /// which receives the result as its argument.
    pub style: Option<String>,
}

/// Finds a notation of the document by its name, or `None` if there is none.
///
/// `dyn Fn(&str) -> Option<Definition>` is any function or closure taking a name and
/// giving a definition; [`to_omml`] takes it as `&Lookup`, a reference to one, so that
/// the caller can pass a closure that reads its own table of notations.
pub type Lookup = dyn Fn(&str) -> Option<Definition>;

/// Why a formula could not be written as OMML.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OmmlError {
    /// The formula is not valid Typst math.
    #[error("the formula is not valid Typst: {0}")]
    Invalid(String),
    /// The definition of a notation is not valid Typst math.
    #[error("the notation {name}: the formula is not valid Typst: {message}")]
    InvalidNotation {
        /// The name of the notation.
        name: String,
        /// What Typst's parser said.
        message: String,
    },
    /// A notation is defined, directly or not, by itself, so it would never end.
    #[error("the notation {0} is defined by itself")]
    Recursive(String),
    /// Names that are neither Typst's nor notations of the document.
    #[error("unknown names, neither Typst's nor notations: {}", .0.join(", "))]
    Unknown(Vec<String>),
    /// Something Word math has no equivalent for, or a call with the wrong arguments.
    #[error("{0}")]
    Unconvertible(String),
}

/// The OMML of a formula in Typst math: the content of its `m:oMath` element.
///
/// `notation` gives the notations of the document; a formula without any passes a
/// closure that always answers `None`.
///
/// ```
/// use decker_convert::math::omml::{to_omml, Definition};
///
/// let notations = |name: &str| match name {
///     "velocity" => Some(Definition { arguments: 0, source: "bold(u)".into(), style: None }),
///     _ => None,
/// };
/// let omml = to_omml("velocity^2", &notations)?;
/// assert!(omml.starts_with("<m:sSup>"));
/// assert!(omml.contains("<m:sty m:val=\"bi\"/>"));
/// # Ok::<(), decker_convert::math::omml::OmmlError>(())
/// ```
///
/// # Errors
///
/// When the formula is not valid Typst, uses names neither Typst nor `notation` knows
/// ([`OmmlError::Unknown`], which lists them all), or uses what Word math cannot show,
/// as embedded code (`#…`).
pub fn to_omml(source: &str, notation: &Lookup) -> Result<String, OmmlError> {
    let root = parse(source).map_err(OmmlError::Invalid)?;
    write::formula(&root, notation)
}

/// The syntax tree of a formula, or the first error of Typst's parser.
fn parse(source: &str) -> Result<SyntaxNode, String> {
    if decker_text::nesting::formula_is_too_deep(source) {
        return Err(super::TOO_DEEP.to_string());
    }
    let root = typst_syntax::parse_math(source);
    match root.errors().first() {
        Some(error) => Err(error.message.to_string()),
        None => Ok(root),
    }
}

/// Text made safe for XML, its `&`, `<`, `>` and `"` written as entities.
///
/// ```
/// assert_eq!(decker_convert::math::omml::xml("a < b & \"c\""), "a &lt; b &amp; &quot;c&quot;");
/// ```
pub fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}
