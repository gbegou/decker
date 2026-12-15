//! Notations, acronyms and abbreviations, defined once and used in every document.
//!
//! A notation has a name, a symbol and units written once per format (Typst, LaTeX) and a
//! description written once per language; an acronym a short and a long form per
//! language. Styles are templates applied to symbols (vectors in bold, changed in one
//! place); groups, a tree of sections, head the lists; tags select the entries of a
//! document. Entries refer to each other with `@{name}`.
//!
//! # The file
//!
//! A notation file (`notations.toml`, in the folder of a document or of a presentation)
//! holds them:
//!
//! ```toml
//! languages = ["en", "fr"]  # the first one is the default
//!
//! [styles.vect]
//! template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }
//!
//! [groups.symbols]
//! title = { en = "Symbols", fr = "Symboles" }
//!
//! [notations.velocity]
//! group = "symbols"
//! style = "vect"
//! symbol = 'u'
//! description = { en = "Velocity", fr = "Vitesse" }
//! units = { latex = '\si{\metre\per\second}', typst = 'm/s' }
//!
//! [acronyms.cfd]
//! short = { en = "CFD", fr = "MFN" }
//! long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }
//! ```
//!
//! Fields written per format (`symbol`, `units`, `template`) are a string, the same in
//! every format, or a table with one string per format. Fields written per language
//! (`description`, `title`, `short`, `long`) are such a value in the default language, or
//! a table with one per language.
//!
//! | Table | Fields of an entry |
//! |---|---|
//! | `[styles.name]` | `template` (`#1` is the symbol), `description` |
//! | `[groups.key]`, `[groups.key.sub]` | `title` |
//! | `[notations.name]` | `symbol`, `group`, `style`, `arguments` (0 to 9; when left out, the highest `#n` of the symbol), `sort`, `tags`, `description`, `units` |
//! | `[acronyms.name]`, `[abbreviations.name]` | `short`, `long`, `group`, `sort`, `tags`, `description` |
//!
//! A name may have a prefix (`[notations.blq.thickness]`): see [`valid_name`].
//!
//! # What is done with a set
//!
//! | File | Holds |
//! |---|---|
//! | `model.rs` | the types: [`NotationSet`], [`Notation`], [`Acronym`], [`Style`], [`Group`]… |
//! | `names.rs` | what a name may be |
//! | `references.rs` | `@{name}`: who uses whom, [`NotationSet::subset`] |
//! | `read.rs`, `write.rs` | the file: [`NotationSet::from_toml`], [`NotationSet::to_toml`] |
//! | `problems.rs` | what is wrong with a set: [`NotationSet::problems`] |
//! | `edit.rs` | changes that keep the set valid: [`NotationSet::put`], [`NotationSet::remove`]… |
//! | `lists.rs` | the nomenclature and the list of acronyms as data: [`NotationSet::list`] |
//! | `source.rs` | the text of the file changed entry by entry, keeping comments and order: [`NotationSource`] |
//! | `typst.rs` | the Typst module: [`NotationSet::to_typst`] |
//! | `latex/` | the LaTeX file: [`NotationSet::to_latex`] |
//!
//! # Example
//!
//! ```
//! use decker_science::notations::{LatexTarget, NotationSet};
//!
//! let set = NotationSet::from_toml(
//!     "[notations.velocity]\nsymbol = { latex = '\\vec{u}', typst = 'arrow(u)' }\ndescription = 'Velocity'\n",
//! )?;
//! assert!(set.to_typst("en").contains("#let velocity = $arrow(u)$"));
//! assert!(set.to_latex("en", LatexTarget::NomenclAcro, "")?.contains(r"\newcommand{\velocity}{\ensuremath{\vec{u}}}"));
//! # Ok::<(), decker_science::NotationError>(())
//! ```

mod edit;
mod latex;
mod lists;
mod model;
mod names;
mod problems;
mod read;
mod references;
mod source;
#[cfg(test)]
mod tests;
mod typst;
mod uses;
mod write;

pub use latex::LatexTarget;
pub use lists::ListSection;
pub use model::{Acronym, Entry, Group, Notation, NotationSet, Rendered, Style, Translated};
pub use names::{flat_name, namespace_of, valid_name};
pub use problems::{Place, Problem};
pub use references::references;
pub use source::NotationSource;
pub use uses::{formula_words, rename_in_formula, FormulaWord};

/// The name of the notation file, in the folder of a document or of a presentation.
pub const NOTATIONS_FILE: &str = "notations.toml";
/// The name of the Typst module generated from it, importable by that name.
pub const NOTATIONS_MODULE: &str = "notations.typ";
/// The version of the file format read and written.
pub const FILE_VERSION: i64 = 1;

/// What can go wrong with a set of notations: reading or writing its file, or asking for
/// a change it cannot take.
///
/// `thiserror` writes the code that turns each variant into the message given in its
/// `#[error("…")]` line; `{0}` in a message is the first value the variant holds, `{name}`
/// the field of that name.
#[derive(Debug, thiserror::Error)]
pub enum NotationError {
    /// The file could not be read or written: its path, and what the system said.
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    /// The text is not TOML: the message of the TOML reader, with the line.
    #[error("{0}")]
    Toml(String),
    /// The file, or the set after the change asked for, has problems: each names the
    /// entry and what is wrong with it.
    #[error("{}", problems::join(.0))]
    Invalid(Vec<Problem>),
    /// No style, notation or acronym has this name.
    #[error("no entry named {0}")]
    NoEntry(String),
    /// The entry cannot be removed: others refer to it.
    #[error("{name} is used by {}", .users.join(", "))]
    Used {
        /// The entry that was to be removed.
        name: String,
        /// The names of the entries that use it.
        users: Vec<String>,
    },
    /// The text cannot be the key of a group.
    #[error("{0:?} is not a usable group key: letters, digits, - and _, with dots between levels")]
    GroupKey(String),
    /// A group already has this key.
    #[error("a group {0} exists")]
    GroupExists(String),
    /// No group has this key.
    #[error("no group {0}")]
    NoGroup(String),
    /// A set needs a language.
    #[error("at least one language is needed")]
    NoLanguage,
    /// A language is not written as a code.
    #[error("a language is a code such as en, fr or pt-BR")]
    LanguageCode,
    /// nomencl cannot print this many groups (the number is how many have notations).
    #[error("{0} groups have notations: nomencl tells at most 25 apart (use glossaries)")]
    TooManyGroups(usize),
}
