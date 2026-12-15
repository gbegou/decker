//! `decker import`: a document of another format read as a decker document, or a
//! PowerPoint file read as a decker presentation.
//!
//! ```text
//! decker import paper/main.tex              writes the document paper.dkw, beside the folder paper/
//! decker import paper/main.tex -o report    writes the folder report/
//! decker import thesis.docx                 writes the document thesis.dkw
//! decker import thesis.docx -o thesis.dkw   the same, with the file named
//! decker import talk.pptx                   writes the presentation talk.dks
//! decker import talk.pptx -o talk           writes the folder talk/, with presentation.toml
//! ```
//!
//! A document is one file by default (`.dkw`, a presentation `.dks`); a place without that
//! ending is a folder, for those who want to read the text by hand or keep it with git.
//!
//! The format is told by the ending of the file: `.tex` is LaTeX, `.md` pandoc Markdown,
//! `.typ` Typst, `.docx` Word and `.pptx` PowerPoint.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use decker_container::{Area, Home, Kind, Working};
use decker_convert::{ConvertError, SourceFormat};
use decker_doc::Diagnostic;

use crate::report;

/// The arguments of `decker import`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The file to read: the main `.tex` file of a LaTeX document, a pandoc Markdown
    /// file (`.md`), a Typst file (`.typ`), a Word file (`.docx`) or a PowerPoint file
    /// (`.pptx`, read as a presentation).
    source: PathBuf,
    /// Where to write the document: a `.dkw` file (a `.dks` file for a presentation), or a
    /// folder. Without it, a file: for LaTeX, next to the folder of the source and named
    /// after it (`paper.dkw`); for a single file, next to it and named after it
    /// (`thesis.docx` gives `thesis.dkw`, `talk.pptx` `talk.dks`).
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
        None => default_file(source, format)?,
    };
    let diagnostics = write(source, format, &output)?;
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

/// Reads the source and writes the new document or presentation at `output`, a file when it
/// ends in `.dkw` or `.dks`, a folder otherwise. Prints what the reader says of the source
/// and gives it.
fn write(source: &Path, format: SourceFormat, output: &Path) -> Result<Vec<Diagnostic>, String> {
    let presentation = format.is_presentation();
    let kind = if presentation { Kind::Presentation } else { Kind::Document };
    let into_file = matches!(Home::of(output), Home::File { .. });
    if into_file && Kind::of_path(output) != Some(kind) {
        let what = if presentation { "A presentation is a .dks file" } else { "A document is a .dkw file" };
        return Err(format!("{}: {what}.", output.display()));
    }
    let mut remarks = Vec::new();
    // What is read is written into the folder `to`: the output itself, or a folder that is
    // packed as the output.
    let mut read = |to: &Path| -> Result<(), ConvertError> {
        if presentation {
            // A presentation's remarks name their slide in their message.
            let (read, found) = decker_convert::import_presentation(source, to)?;
            report::print_presentation(&read, &found);
            remarks = found;
        } else {
            let (read, found) = decker_convert::import(source, to)?;
            report::print(&read, &found);
            remarks = found;
        }
        Ok(())
    };
    if into_file {
        Working::create(&Area::standard(), output, kind, |folder| read(folder).map_err(Said::from))
            .map_err(|said| said.0)?;
    } else {
        read(output).map_err(|error| error.to_string())?;
    }
    Ok(remarks)
}

/// A failure told as a sentence: what a new file's maker returns.
struct Said(String);

impl From<ConvertError> for Said {
    /// The sentence of the error.
    fn from(error: ConvertError) -> Said {
        Said(error.to_string())
    }
}

impl From<decker_container::ContainerError> for Said {
    /// The sentence of the error.
    fn from(error: decker_container::ContainerError) -> Said {
        Said(error.to_string())
    }
}

/// The file a document is written in when none is given.
///
/// A LaTeX document is a folder already, so the new file is named after that folder
/// (`paper` gives `paper.dkw`, beside it). Any other source is one file, and the new
/// one takes its name (`thesis.docx` gives `thesis.dkw`, `talk.pptx` `talk.dks`).
fn default_file(source: &Path, format: SourceFormat) -> Result<PathBuf, String> {
    // `canonicalize` gives the full path, so that the folder of `main.tex` has a name
    // even when the command is run inside it.
    let full = source.canonicalize().map_err(|error| format!("{}: {error}", source.display()))?;
    let ending = if format.is_presentation() {
        decker_container::PRESENTATION_EXTENSION
    } else {
        decker_container::DOCUMENT_EXTENSION
    };
    if format == SourceFormat::Latex {
        let folder = full.parent().ok_or("the source has no folder")?;
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(folder.with_file_name(format!("{name}.{ending}")))
    } else {
        Ok(full.with_extension(ending))
    }
}
