//! Other formats, in and out: LaTeX, Word, pandoc Markdown, Typst projects, PowerPoint.
//!
//! Exporters share one walk of the document (numbering, references, captions) and print a
//! resolved layout; importers build the model directly.
//!
//! What is built so far:
//!
//! | module | does |
//! |--------|------|
//! | [`typst_project`] | writes a document as a Typst project that Typst alone can typeset |
//! | [`latex`] | writes a document as LaTeX, with its bibliography and its pictures |
//! | [`pandoc`] | writes a document as pandoc Markdown, with its bibliography and its pictures |
//! | [`from_latex`] | reads a LaTeX document as a decker document |
//! | [`from_pandoc`] | reads a pandoc Markdown file as a decker document |
//! | [`from_typst`] | reads a Typst document written by hand as a decker document |
//! | [`docx`] | writes a document as a Word file, with tracked changes and comments |
//! | [`from_docx`] | reads a Word file as a decker document, with its tracked changes and comments |
//! | [`math`] | writes a formula as LaTeX or as Word's math, and reads LaTeX math |
//!
//! *The other formats are being written: stage 7 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*

pub mod docx;
mod files;
pub mod from_docx;
pub mod from_latex;
pub mod from_pandoc;
pub mod from_typst;
pub mod latex;
pub mod math;
pub mod pandoc;
pub mod typst_project;

/// A document read from another format, by one of the importers ([`from_latex`],
/// [`from_pandoc`], [`from_typst`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The document.
    pub document: decker_doc::Document,
    /// The files the document names: its pictures and its bibliographies, as they are
    /// written in the document (relative to its folder).
    pub files: Vec<String>,
    /// The files the import makes, with the text of each: the bibliography, when a LaTeX
    /// source lists its works itself and has no `.bib` file.
    pub made: Vec<(String, String)>,
    /// What was not understood, and what was done instead.
    pub diagnostics: Vec<decker_doc::Diagnostic>,
}

/// Why a conversion could not be done.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// A file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// The document cannot be typeset, so what it needs is not known.
    #[error(transparent)]
    Typeset(#[from] decker_typeset::CompileError),
    /// A file of the document would be written outside the folder of the export.
    #[error("{0}: this path leads out of the folder")]
    Outside(String),
    /// A zip archive (a Word file is one) could not be made or read.
    #[error("the archive could not be made or read: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// The file read is not a Word document.
    #[error("the file is not a Word document: {0}")]
    NotWord(String),
}
