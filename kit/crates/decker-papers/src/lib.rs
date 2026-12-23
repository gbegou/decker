//! What the bibliography learns from a paper, beside what the person types.
//!
//! | Module | What it does | Touches the network |
//! |---|---|---|
//! | [`pdf`] | the title, the authors and the text of a PDF | no |
//! | [`identifier`] | finds a DOI or an arXiv number in a text | no |
//! | [`lookup`] | asks `doi.org` for the record of a DOI | yes, and it is the only place in decker |
//!
//! decker sends nothing over the network by itself. [`lookup`] is called only for a command
//! of the person, after they allowed it once in the settings (`decker-session/src/settings.rs`).
//! What is sent is the identifier and nothing else: see `docs/dev/architecture/managers.md`.

pub mod identifier;
pub mod lookup;
pub mod pdf;
