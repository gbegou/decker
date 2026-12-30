//! What scientific writing shares between documents and slides: notations (the commands of
//! one's formulas), acronyms, the bibliography and the styles citations are printed in.
//!
//! The crate only handles data and text: it reads and writes the files, checks them,
//! changes them, and writes the Typst and LaTeX text made from them. It knows nothing of
//! documents, of windows, or of compiling Typst.
//!
//! | Module | Holds |
//! |---|---|
//! | [`notations`] | `notations.toml`: notations, acronyms, styles, groups; their Typst module and LaTeX file |
//! | [`bib`] | BibTeX files, read and written with nothing lost |
//! | [`csl`] | citation styles: the ones offered by name, and CSL files |
//! | [`words`] | the few words references print in the document's language |
//! | [`complete`] | what an editor offers while one types a name (completion) |
//!
//! # Example
//!
//! ```
//! use decker_science::{complete, BibFile, NotationSet};
//!
//! // A notation file: one notation, one acronym.
//! let set = NotationSet::from_toml(
//!     "[notations.velocity]\nsymbol = 'u'\ndescription = 'Velocity'\n\
//!      [acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
//! )?;
//! // The Typst module a document imports to write `$velocity$` and `#cfd`.
//! let typst = set.to_typst("en");
//! assert!(typst.contains("#let velocity = $u$"));
//! // Written back, the file reads as the same set.
//! assert_eq!(NotationSet::from_toml(&set.to_toml())?, set);
//!
//! // A bibliography, and what to offer someone who has typed "@kn".
//! let bib = BibFile::parse("@book{knuth1984, author = {Knuth, Donald E.}, title = {The TeXbook}, year = 1984}");
//! let offered = complete::references(&bib, "kn", 5);
//! assert_eq!(offered[0].insert, "knuth1984");
//! assert_eq!(offered[0].detail, "Knuth, 1984, The TeXbook");
//! # Ok::<(), decker_science::NotationError>(())
//! ```

pub mod bib;
pub mod complete;
pub mod csl;
pub mod notations;
pub mod values;
pub mod words;

pub use bib::{BibError, BibFile};
pub use complete::Candidate;
pub use notations::{NotationError, NotationSet};
pub use values::Values;
