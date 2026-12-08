//! `decker typeset`: a document to PDF.

use std::path::PathBuf;

use decker_session::OpenDocument;
use decker_typeset::{write, Engine, Moment};

use crate::report;

/// The arguments of `decker typeset`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document: a `document.md` file, or the folder that holds one.
    document: PathBuf,
    /// Where to write the PDF. Without it, next to the document, with `.pdf`.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Prints the Typst source instead of writing a PDF.
    #[arg(long)]
    typst: bool,
}

/// Runs the command. An error is a message for the person at the terminal.
///
/// The document is opened as an app opens it (`decker_session`), so that the command
/// line and the apps read the folder, mend the bibliography and report problems the
/// same way.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    // The recovery copy, if any, is not used here: the command typesets what is saved.
    let (mut open, _) = OpenDocument::open(&arguments.document, "").map_err(|error| error.to_string())?;
    if arguments.typst {
        let options = open.companions().options(&open.document().meta.language);
        println!("{}", write(open.document(), &options).source);
        return Ok(());
    }
    let delta = open.refresh(&Engine::new());
    report::print(open.document(), &delta.diagnostics);
    // No pages at all: Typst refused the document, and the diagnostics just printed
    // say why.
    let compiled = open.view().compiled().ok_or("the document cannot be typeset")?;
    let standard = &open.document().layout.output.pdf_standard;
    let pdf = compiled.pdf(standard, Moment::now()).map_err(|error| error.to_string())?;
    let output = arguments.output.clone().unwrap_or_else(|| open.folder().file().with_extension("pdf"));
    std::fs::write(&output, pdf).map_err(|error| format!("{}: {error}", output.display()))?;
    let pages = delta.page_count;
    println!("{} ({pages} page{})", output.display(), if pages == 1 { "" } else { "s" });
    Ok(())
}
