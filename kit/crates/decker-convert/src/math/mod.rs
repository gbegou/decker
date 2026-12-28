//! Formulas in other notations.
//!
//! In a decker document a formula is Typst math (`x^2 + alpha`). Other formats want
//! it otherwise: LaTeX wants `x^{2} + \alpha`, Word wants its own XML (OMML). Both
//! conversions parse the formula with Typst's own parser of math mode and write its
//! syntax tree again; neither goes through a third-party converter. The way in, from
//! LaTeX, works on the tree of decker-tex in the same manner.
//!
//! | module | converts |
//! |--------|----------|
//! | [`latex`] | a formula to LaTeX math, for the LaTeX and pandoc exports |
//! | [`omml`] | a formula to Office Math Markup, for the Word export |
//! | [`from_latex`] | LaTeX math to a formula, for the LaTeX importer |
//! | [`from_omml`] | Word's math to a formula, for the Word importer |
//! | `looks` | the color of a formula, and whether it is displayed |

pub mod from_latex;
pub mod from_omml;
pub mod latex;
pub(crate) mod looks;
pub mod omml;
pub(crate) mod symbols;

/// What is said of a formula with more levels than is safe to read.
const TOO_DEEP: &str = "the formula is nested too deeply";

/// What Typst says is wrong with a formula that an importer made, or `None` when it can be
/// read as it is.
pub(crate) fn mistake(source: &str) -> Option<String> {
    if decker_text::nesting::formula_is_too_deep(source) {
        return Some(TOO_DEEP.to_string());
    }
    typst_syntax::parse_math(source).errors().first().map(|error| error.message.to_string())
}
