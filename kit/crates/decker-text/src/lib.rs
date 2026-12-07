//! Rich text: what a paragraph, a caption, a table cell or a text box holds.
//!
//! A text is a sequence of inline elements: runs of styled characters, formulas, notes,
//! links, citations, cross-references, index marks, acronyms and line breaks. Each element
//! can carry a revision (who inserted or deleted it, and when), which is how tracked changes
//! are stored.
//!
//! This crate knows nothing of documents or slides: both are built on it.
//!
//! *Not built yet: this crate is written in stage 2 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
