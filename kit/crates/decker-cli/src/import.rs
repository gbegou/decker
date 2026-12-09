//! `decker import`: a document of another format read as a decker document.
//!
//! ```text
//! decker import paper/main.tex              writes the folder paper-decker/
//! decker import paper/main.tex -o report    writes the folder report/
//! decker import thesis.docx                 writes the folder thesis/
//! ```
//!
//! The format is told by the ending of the file: `.tex` is LaTeX, `.md` pandoc Markdown,
//! `.typ` Typst and `.docx` Word.

use std::path::{Path, PathBuf};

use decker_doc::{Diagnostic, Document};

use crate::report;

/// The arguments of `decker import`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The file to read: the main `.tex` file of a LaTeX document, a pandoc Markdown
    /// file (`.md`), a Typst file (`.typ`) or a Word file (`.docx`).
    source: PathBuf,
    /// The folder to write the document in. Without it: for LaTeX, next to the folder
    /// of the source and named after it (`paper-decker`); for a single file, next to
    /// the file and named after it (`thesis.docx` gives `thesis`).
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command: reads the source, writes the folder of the document, and prints
/// what was not understood.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let source = &arguments.source;
    let format = Format::of(source)?;
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => default_folder(source, format)?,
    };
    // A document that is there is not written over: an import is a new document.
    if output.join("document.md").exists() {
        return Err(format!("{} already holds a document", output.display()));
    }
    let (document, diagnostics) = read(format, source, &output).map_err(|error| error.to_string())?;
    report::print(&document, &diagnostics);
    let remarks = diagnostics.len();
    println!("{} ({remarks} remark{})", output.display(), if remarks == 1 { "" } else { "s" });
    Ok(())
}

/// The formats `decker import` reads.
#[derive(Clone, Copy, PartialEq)]
enum Format {
    /// A LaTeX document: its main `.tex` file, with the files it names around it.
    Latex,
    /// A pandoc Markdown file.
    Pandoc,
    /// A Typst file written by hand.
    Typst,
    /// A Word file.
    Word,
}

impl Format {
    /// The format of a file, told by its ending (`.tex`, `.md`, `.typ`, `.docx`).
    fn of(source: &Path) -> Result<Format, String> {
        let ending = source.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
        match ending.as_str() {
            "tex" | "ltx" => Ok(Format::Latex),
            "md" | "markdown" => Ok(Format::Pandoc),
            "typ" => Ok(Format::Typst),
            "docx" => Ok(Format::Word),
            _ => Err(format!("{}: only .tex, .md, .typ and .docx files can be imported", source.display())),
        }
    }
}

/// The folder a document is written in when none is given.
///
/// A LaTeX document is a folder already, so the new one is named after that folder
/// (`paper` gives `paper-decker`). Any other source is one file, and the folder takes
/// its name (`thesis.docx` gives `thesis`).
fn default_folder(source: &Path, format: Format) -> Result<PathBuf, String> {
    // `canonicalize` gives the full path, so that the folder of `main.tex` has a name
    // even when the command is run inside it.
    let full = source.canonicalize().map_err(|error| format!("{}: {error}", source.display()))?;
    if format == Format::Latex {
        let folder = full.parent().ok_or("the source has no folder")?;
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(folder.with_file_name(format!("{name}-decker")))
    } else {
        Ok(full.with_extension(""))
    }
}

/// Reads the source with the importer of its format and writes the document in `output`.
/// Gives the document and what was not understood.
fn read(
    format: Format,
    source: &Path,
    output: &Path,
) -> Result<(Document, Vec<Diagnostic>), decker_convert::ConvertError> {
    use decker_convert::{from_docx, from_latex, from_pandoc, from_typst};
    // The Word importer gives its files with their content, the others by name: only
    // the document and the remarks are the same for all.
    Ok(match format {
        Format::Latex => {
            from_latex::import(source, output).map(|imported| (imported.document, imported.diagnostics))?
        }
        Format::Pandoc => {
            from_pandoc::import(source, output).map(|imported| (imported.document, imported.diagnostics))?
        }
        Format::Typst => {
            from_typst::import(source, output).map(|imported| (imported.document, imported.diagnostics))?
        }
        Format::Word => from_docx::import(source, output).map(|imported| (imported.document, imported.diagnostics))?,
    })
}
