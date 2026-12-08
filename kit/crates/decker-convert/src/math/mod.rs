//! Formulas in other notations.
//!
//! In a decker document a formula is Typst math (`x^2 + alpha`). Other formats want
//! it otherwise: LaTeX wants `x^{2} + \alpha`, Word wants its own XML (OMML). Both
//! conversions parse the formula with Typst's own parser of math mode and write its
//! syntax tree again; neither goes through a third-party converter.
//!
//! | module | writes a formula as |
//! |--------|---------------------|
//! | [`latex`] | LaTeX math, for the LaTeX and pandoc exports |
//! | [`omml`] | Office Math Markup, for the Word export |

pub mod latex;
pub mod omml;
mod symbols;
