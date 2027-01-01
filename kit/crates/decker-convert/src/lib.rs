//! Other formats, in and out: LaTeX, Word, pandoc Markdown, Typst projects, PowerPoint.
//!
//! Exporters share one walk of the document (numbering, references, captions) and print a
//! resolved layout; importers build the model directly.
//!
//! One module for each direction of each format:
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
//! | [`html`] | writes a selection as HTML for the clipboard, and reads the HTML of other programs as blocks |
//! | [`pptx`] | writes a presentation as a PowerPoint file, with its builds and transitions |
//! | [`from_pptx`] | reads a PowerPoint file (PowerPoint's, LibreOffice's, decker's) as a presentation |
//!
//! [`import`] reads a document of any format but PowerPoint; [`import_presentation`]
//! reads a PowerPoint file as a presentation. [`SourceFormat::is_presentation`] tells
//! which of the two a file needs. A drawing of a document (a presentation of one slide)
//! is exported as a picture the format takes: a PDF for LaTeX and pandoc, a PNG for
//! Word, the SVG of the pages for a Typst project (`drawings.rs`).
//!
//! A document that is to name nobody is made ready for it first (`anonymous`).
//!
//! What a format cannot say is never lost in silence: it is a `Diagnostic`, which the window
//! shows after the export or the import. `docs/dev/architecture/formats.md` tells more.

mod anonymous;
mod answers;
mod chapter_only;
mod chapters;
mod cited;
mod credits;
pub mod docx;
mod drawings;
mod files;
pub mod from_docx;
pub mod from_latex;
pub mod from_pandoc;
pub mod from_pptx;
pub mod from_typst;
pub mod html;
mod languages;
pub mod latex;
pub mod math;
mod metafile;
mod notation_latex;
mod painted;
pub mod pandoc;
pub mod pptx;
mod symbol_fonts;
mod tikz;
pub mod typst_project;
mod words;

pub use anonymous::Cleaner;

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
    /// source lists its entries itself and has no `.bib` file.
    pub made: Vec<(String, String)>,
    /// What was not understood, and what was done instead.
    pub diagnostics: Vec<decker_doc::Diagnostic>,
}

/// Why a conversion could not be done.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// A file could not be read or written.
    #[error("{}", decker_disk::refused(.path, .source))]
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
    #[error("{0} points outside the folder.")]
    Outside(String),
    /// A zip archive (a Word file is one) could not be made or read.
    #[error("Could not read or write the archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// The archive would unpack into more than anybody's document: it is damaged, or made to
    /// fill the memory.
    #[error("The file is too large once unpacked. It is damaged, or it is not a document.")]
    TooLarge,
    /// A part of the archive has too many things, or too deep in one another, to be written by anybody.
    #[error("The file cannot be read: its part {0} has too many elements, or too deep in one another. It is damaged, or made to stop what reads it.")]
    TooDeep(String),
    /// The file read is not a Word document.
    #[error("The file is not a Word document: {0}")]
    NotWord(String),
    /// The file read is not a PowerPoint presentation.
    #[error("The file is not a PowerPoint presentation: {0}")]
    NotPowerPoint(String),
    /// The file to import is of no format decker reads.
    #[error("Could not import {0}: decker imports .tex, .md, .typ, .docx and .pptx files.")]
    UnknownFormat(String),
    /// The file is a presentation, read with [`import_presentation`], not a document.
    #[error("{0} is a presentation, not a document.")]
    NotDocument(String),
    /// The file is a document, read with [`import`], not a presentation.
    #[error("{0} is a document, not a presentation.")]
    NotPresentation(String),
    /// No chapter of the document is kept in this file.
    #[error("{0} is not a chapter of this document.")]
    NoChapter(String),
    /// The file to import is a chapter of a decker document, whose pictures and entries are with the others.
    #[error("{file} is a chapter of the decker document {main}. Open it instead of importing it, or open {main} for the whole document.")]
    Chapter {
        /// The name of the file.
        file: String,
        /// The file of the document.
        main: String,
    },
    /// The folder to import into holds a document already: an import is a new
    /// document, it never writes over one.
    #[error("{0} already holds a document or a presentation. Choose another folder.")]
    Occupied(String),
}

/// The formats decker reads: as documents, and one (PowerPoint) as presentations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    /// A LaTeX document: its main `.tex` file, with the files it names around it.
    Latex,
    /// A pandoc Markdown file.
    Pandoc,
    /// A Typst file written by hand.
    Typst,
    /// A Word file.
    Word,
    /// A PowerPoint file: read as a presentation, by [`import_presentation`].
    PowerPoint,
}

impl SourceFormat {
    /// The format of a file, told by its ending (`.tex`, `.md`, `.typ`, `.docx`,
    /// `.pptx`, `.pptm`). `None` for any other ending.
    pub fn of(file: &std::path::Path) -> Option<SourceFormat> {
        let ending = file.extension()?.to_string_lossy().to_lowercase();
        match ending.as_str() {
            "tex" | "ltx" => Some(SourceFormat::Latex),
            "md" | "markdown" => Some(SourceFormat::Pandoc),
            "typ" => Some(SourceFormat::Typst),
            "docx" => Some(SourceFormat::Word),
            // With macros (`.pptm`) or not: the macros are left out.
            "pptx" | "pptm" => Some(SourceFormat::PowerPoint),
            _ => None,
        }
    }

    /// Whether files of this format are read as presentations ([`import_presentation`])
    /// rather than as documents ([`import`]).
    pub fn is_presentation(self) -> bool {
        self == SourceFormat::PowerPoint
    }
}

/// Reads a file of another format (see [`SourceFormat`]) and writes it as a decker
/// document in the folder `to`, with its pictures and its bibliography.
///
/// Gives the document and what was not understood. Refused when the format is not
/// known, when the file is a presentation ([`ConvertError::NotDocument`]: see
/// [`import_presentation`]), and when `to` holds a document already.
pub fn import(
    from: &std::path::Path,
    to: &std::path::Path,
) -> Result<(decker_doc::Document, Vec<decker_doc::Diagnostic>), ConvertError> {
    let format = SourceFormat::of(from).ok_or_else(|| ConvertError::UnknownFormat(from.display().to_string()))?;
    if format.is_presentation() {
        return Err(ConvertError::NotDocument(from.display().to_string()));
    }
    if to.join("document.md").exists() {
        return Err(ConvertError::Occupied(to.display().to_string()));
    }
    if let Some(main) = main_of_chapter(from).filter(|_| format == SourceFormat::Pandoc) {
        let file = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        return Err(ConvertError::Chapter { file, main });
    }
    log::info!("importing {} as {format:?}", from.display());
    // The Word importer gives its files with their content, the others by name: only
    // the document and the problems are the same for all.
    Ok(match format {
        SourceFormat::Latex => {
            let imported = from_latex::import(from, to)?;
            (imported.document, imported.diagnostics)
        }
        SourceFormat::Pandoc => {
            let imported = from_pandoc::import(from, to)?;
            (imported.document, imported.diagnostics)
        }
        SourceFormat::Typst => {
            let imported = from_typst::import(from, to)?;
            (imported.document, imported.diagnostics)
        }
        SourceFormat::Word => {
            let imported = from_docx::import(from, to)?;
            (imported.document, imported.diagnostics)
        }
        SourceFormat::PowerPoint => return Err(ConvertError::NotDocument(from.display().to_string())),
    })
}

/// The document that a file is a chapter of, as a path to show; `None` for any other file.
fn main_of_chapter(file: &std::path::Path) -> Option<String> {
    let main = decker_doc::format::main_of_chapter(&std::fs::read_to_string(file).ok()?)?;
    // `chapters/../document.md` is shown as `document.md`.
    let mut path = file.parent()?.to_path_buf();
    for step in std::path::Path::new(&main).components() {
        match step {
            std::path::Component::ParentDir if path.file_name().is_some() => {
                path.pop();
            }
            step => path.push(step),
        }
    }
    Some(path.display().to_string())
}

/// Reads a presentation of another format (a PowerPoint file) and writes it as a decker
/// presentation in the folder `to`: `presentation.toml` and its pictures.
///
/// Gives the presentation and what was not understood. Refused when the format is not
/// known, when the file is a document ([`ConvertError::NotPresentation`]: see [`import`]),
/// and when `to` holds a presentation already. `automatic` puts the numbers and the footers typed on every slide in
/// the layouts.
pub fn import_presentation(
    from: &std::path::Path,
    to: &std::path::Path,
    automatic: bool,
) -> Result<(decker_slides::Presentation, Vec<decker_doc::Diagnostic>), ConvertError> {
    let format = SourceFormat::of(from).ok_or_else(|| ConvertError::UnknownFormat(from.display().to_string()))?;
    if !format.is_presentation() {
        return Err(ConvertError::NotPresentation(from.display().to_string()));
    }
    if to.join(decker_slides::format::FILE_NAME).exists() {
        return Err(ConvertError::Occupied(to.display().to_string()));
    }
    log::info!("importing {} as {format:?}", from.display());
    let mut imported = from_pptx::import(from, to, automatic)?;
    let engine = decker_typeset::Engine::new();
    let missing =
        decker_typeset::missing_presentation_fonts(&engine, &decker_typeset::Files::none(), &imported.presentation);
    let said = missing
        .iter()
        .map(|font| decker_doc::Diagnostic::warning("pptx.font", decker_doc::Place::Document, font.message()));
    imported.compare_sizes(&engine);
    // First: a text that no longer fits its box is most often in another font.
    imported.diagnostics.splice(0..0, said);
    Ok((imported.presentation, imported.diagnostics))
}

#[cfg(test)]
mod tests_answers;
#[cfg(test)]
mod tests_captions;
#[cfg(test)]
mod tests_editions;
#[cfg(test)]
mod tests_notation_languages;

#[cfg(test)]
mod tests {
    //! The choice between documents and presentations.

    use super::*;

    /// A PowerPoint file is a presentation; the other formats are documents, and each
    /// import refuses the other kind.
    #[test]
    fn documents_and_presentations() {
        let deck = std::path::Path::new("talk.pptx");
        let paper = std::path::Path::new("paper.docx");
        assert_eq!(SourceFormat::of(deck), Some(SourceFormat::PowerPoint));
        assert!(SourceFormat::PowerPoint.is_presentation());
        assert!(!SourceFormat::Word.is_presentation());
        let out = std::path::Path::new("nowhere");
        assert!(matches!(import(deck, out), Err(ConvertError::NotDocument(_))));
        assert!(matches!(import_presentation(paper, out, false), Err(ConvertError::NotPresentation(_))));
        let unknown = import_presentation(std::path::Path::new("notes.txt"), out, false);
        assert!(matches!(unknown, Err(ConvertError::UnknownFormat(_))));
    }
}
