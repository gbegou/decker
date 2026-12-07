//! Other formats, in and out: LaTeX, Word, pandoc Markdown, Typst projects, PowerPoint.
//!
//! Exporters share one walk of the document (numbering, references, captions) and print a
//! resolved layout; importers build the model directly.
//!
//! *Not built yet: this crate is written in stage 7 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
