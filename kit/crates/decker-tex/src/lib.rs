//! Reading LaTeX: a tokenizer (aware of comments and verbatim text), a table of macros with
//! real expansion, and a small tree for text and for formulas.
//!
//! Everything that reads LaTeX (the importer, the layout reader, the notation reader, the
//! conversion of formulas to Typst) works on that tree.
//!
//! *Not built yet: this crate is written in stage 7 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
