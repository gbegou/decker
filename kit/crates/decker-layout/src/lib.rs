//! Layouts: how a document looks on the page.
//!
//! A `Layout` is a set of grouped options (page, fonts, headings, numbering, running heads)
//! written as differences from a named base. Resolving it works out, once, everything the
//! outputs need (the text block, the numbering patterns, the heads); Typst, LaTeX and Word
//! then only print the resolved layout. A journal is one record here, read by every output.
//!
//! *Not built yet: this crate is written in stage 3 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
