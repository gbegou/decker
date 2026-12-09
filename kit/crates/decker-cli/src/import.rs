//! `decker import`: a document of another format read as a decker document, or a
//! PowerPoint file read as a decker presentation.
//!
//! ```text
//! decker import paper/main.tex              writes the folder paper-decker/
//! decker import paper/main.tex -o report    writes the folder report/
//! decker import thesis.docx                 writes the folder thesis/
//! decker import talk.pptx                   writes the folder talk/, with presentation.toml
//! ```
//!
//! The format is told by the ending of the file: `.tex` is LaTeX, `.md` pandoc Markdown,
//! `.typ` Typst, `.docx` Word and `.pptx` PowerPoint.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use decker_convert::{ConvertError, SourceFormat};

use crate::report;

/// The arguments of `decker import`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The file to read: the main `.tex` file of a LaTeX document, a pandoc Markdown
    /// file (`.md`), a Typst file (`.typ`), a Word file (`.docx`) or a PowerPoint file
    /// (`.pptx`, read as a presentation).
    source: PathBuf,
    /// The folder to write the document in. Without it: for LaTeX, next to the folder
    /// of the source and named after it (`paper-decker`); for a single file, next to
    /// the file and named after it (`thesis.docx` gives `thesis`, `talk.pptx` `talk`).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Also print how many remarks there are of each kind, one kind a line
    /// (`latex.unknown-command<TAB>3`): what the run over the arXiv set counts.
    #[arg(long)]
    tally: bool,
}

/// Runs the command: reads the source, writes the folder of the document, and prints
/// what was not understood.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let source = &arguments.source;
    let unknown = || ConvertError::UnknownFormat(source.display().to_string()).to_string();
    let format = SourceFormat::of(source).ok_or_else(unknown)?;
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => default_folder(source, format)?,
    };
    let diagnostics = if format.is_presentation() {
        // A presentation's remarks name their slide in their message.
        let (presentation, diagnostics) =
            decker_convert::import_presentation(source, &output).map_err(|error| error.to_string())?;
        report::print_presentation(&presentation, &diagnostics);
        diagnostics
    } else {
        let (document, diagnostics) = decker_convert::import(source, &output).map_err(|error| error.to_string())?;
        report::print(&document, &diagnostics);
        diagnostics
    };
    let remarks = diagnostics.len();
    println!("{} ({remarks} remark{})", output.display(), if remarks == 1 { "" } else { "s" });
    if arguments.tally {
        // A `BTreeMap` keeps its keys in order: the kinds are printed sorted.
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for diagnostic in &diagnostics {
            *kinds.entry(diagnostic.code).or_default() += 1;
        }
        for (kind, count) in kinds {
            println!("{kind}\t{count}");
        }
    }
    Ok(())
}

/// The folder a document is written in when none is given.
///
/// A LaTeX document is a folder already, so the new one is named after that folder
/// (`paper` gives `paper-decker`). Any other source is one file, and the folder takes
/// its name (`thesis.docx` gives `thesis`).
fn default_folder(source: &Path, format: SourceFormat) -> Result<PathBuf, String> {
    // `canonicalize` gives the full path, so that the folder of `main.tex` has a name
    // even when the command is run inside it.
    let full = source.canonicalize().map_err(|error| format!("{}: {error}", source.display()))?;
    if format == SourceFormat::Latex {
        let folder = full.parent().ok_or("the source has no folder")?;
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(folder.with_file_name(format!("{name}-decker")))
    } else {
        Ok(full.with_extension(""))
    }
}
