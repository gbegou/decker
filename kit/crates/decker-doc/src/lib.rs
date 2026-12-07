//! The document: the model decker Write edits.
//!
//! A document is a list of blocks (headings, paragraphs, equations, figures, tables, lists
//! and the rest), each with an identity. Every change is an `Operation`; applying one gives
//! back its inverse, which is what undo, tracked changes and the comparison of two versions
//! are built on. The crate also reads and writes the file format, `document.md`: Markdown
//! with a TOML header, one sentence per line.
//!
//! It knows nothing of Typst or of windows.
//!
//! *Not built yet: this crate is written in stage 2 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
