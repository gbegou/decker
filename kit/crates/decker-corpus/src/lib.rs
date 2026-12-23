//! The corpus: test cases kept as files, one case per file.
//!
//! Much of what decker must get right is data: this LaTeX formula becomes that Typst
//! formula, this document is written as that file. Such cases live under `tests/corpus/`,
//! one per file, so that adding a case needs no Rust, and so that a failing case is named by
//! its file. This crate reads those files ([`Case`]) and runs a check over a folder of them
//! ([`check_folder`]). Tests use it, and the speed benchmark, for which it also makes long
//! documents ([`long`]) and long talks ([`talk`]).
//!
//! # The format of a case
//!
//! A case is a text file whose name ends in `.case`. It starts with a description, one or
//! more lines saying what the case shows. Then come named parts, each opened by a line
//! `=== name`:
//!
//! ```text
//! A fraction is written with a slash.
//!
//! === latex
//! \frac{a}{b}
//! === typst
//! a/b
//! ```
//!
//! The text of a part is everything up to the next `===` line, without the final line
//! break. Which parts a case must have depends on its folder: the test that runs the folder
//! asks for them with [`Case::part`].
//!
//! A part named `pending` marks a case the code is known not to pass yet; its text says
//! why. [`check_folder`] counts such a case instead of failing on it, and fails when it
//! starts passing, so that the mark is removed.
//!
//! # Example
//!
//! ```
//! use decker_corpus::Case;
//!
//! let case = Case::parse("fraction", "A fraction.\n\n=== latex\n\\frac{a}{b}\n=== typst\na/b\n")?;
//! assert_eq!(case.description, "A fraction.");
//! assert_eq!(case.part("latex")?, "\\frac{a}{b}");
//! assert_eq!(case.part("typst")?, "a/b");
//! # Ok::<(), decker_corpus::CaseError>(())
//! ```

mod case;
pub mod long;
mod run;
pub mod talk;

pub use case::{Case, CaseError, Part};
pub use run::{check_folder, corpus_root, read_folder, Outcome};
