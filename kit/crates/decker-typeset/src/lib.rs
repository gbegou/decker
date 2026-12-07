//! Typesetting with Typst: from a document or a presentation to pages.
//!
//! The crate builds Typst source through a typed builder (no string pasting), compiles it,
//! and returns pages, the place of every block and caret position on them, and PDF. It is
//! the only crate that uses Typst's internals.
//!
//! *Not built yet: this crate is written in stage 3 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
