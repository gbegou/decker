//! `decker export`: a document written in another format.
//!
//! ```text
//! decker export report --to latex              writes the folder report-latex/
//! decker export report --to typst -o out/      writes the folder out/
//! decker export report --to pandoc             writes report-pandoc/main.md
//! decker export report --to word               writes report.docx
//! ```

use std::path::PathBuf;

use decker_session::OpenDocument;
use decker_typeset::Engine;

use crate::report;

/// A format `decker export` writes.
// `clap::ValueEnum` makes the names of the variants, in small letters, the words the
// person types after `--to`.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Format {
    /// A folder with `main.tex`, the notations, the bibliography and the pictures.
    Latex,
    /// A folder that Typst alone can typeset: `main.typ` and all it reads.
    Typst,
    /// A folder with `main.md` in pandoc's Markdown, the bibliography and the pictures.
    Pandoc,
    /// A Word file, with the tracked changes and the comments as Word's own.
    Word,
}

impl Format {
    /// What is added to the name of the document to name the folder of the export.
    fn suffix(self) -> &'static str {
        match self {
            Format::Latex => "latex",
            Format::Typst => "typst",
            Format::Pandoc => "pandoc",
            Format::Word => "word",
        }
    }
}

/// The arguments of `decker export`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document: a `document.md` file, or the folder that holds one.
    document: PathBuf,
    /// The format to write.
    #[arg(long, value_enum)]
    to: Format,
    /// The folder to write in (the file, for Word). Without it, next to the document's
    /// folder, named after it and the format (`report-latex`, `report.docx`).
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command: opens the document as an app does, writes it, and prints what
/// could not be written as the document has it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let (open, _) = OpenDocument::open(&arguments.document, "").map_err(|error| error.to_string())?;
    let (document, companions) = (open.document(), open.companions());
    let folder = open.folder().path();
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => {
            // `canonicalize` gives the full path, so that `decker export .` knows the
            // name of the folder it is in.
            let full = folder.canonicalize().map_err(|error| format!("{}: {error}", folder.display()))?;
            let name = full.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            full.with_file_name(format!("{name}-{}", arguments.to.suffix()))
        }
    };
    let files = match arguments.to {
        Format::Latex => {
            let exported = decker_convert::latex::export(document, companions.notations.as_ref(), folder, &output);
            let (written, files) = exported.map_err(|error| error.to_string())?;
            report::print(document, &written.diagnostics);
            files
        }
        Format::Word => {
            // One file, not a folder: `report-word` becomes `report.docx` when no
            // place is given.
            let to = if arguments.output.is_some() { output.clone() } else { word_file(&output) };
            let remarks = decker_convert::docx::export(document, companions.notations.as_ref(), folder, &to)
                .map_err(|error| error.to_string())?;
            report::print(document, &remarks);
            println!("{}", to.display());
            return Ok(());
        }
        Format::Pandoc => {
            let to = output.join(decker_convert::pandoc::MAIN_FILE);
            let exported = decker_convert::pandoc::export(document, companions.notations.as_ref(), folder, &to);
            let (written, files) = exported.map_err(|error| error.to_string())?;
            report::print(document, &written.diagnostics);
            files
        }
        Format::Typst => {
            let files = companions.files(open.folder());
            let options = companions.options(&document.meta.language);
            decker_convert::typst_project::export(&Engine::new(), document, &files, &options, &output)
                .map_err(|error| error.to_string())?
        }
    };
    println!("{} ({} file{})", output.display(), files.len(), if files.len() == 1 { "" } else { "s" });
    Ok(())
}

/// The Word file written when no place is given: beside the document's folder, with
/// its name (`report-word` is the name the other formats would give their folder).
fn word_file(folder: &std::path::Path) -> PathBuf {
    let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    folder.with_file_name(format!("{}.docx", name.trim_end_matches("-word")))
}
