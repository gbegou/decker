//! `decker typeset`: a document or a presentation to PDF.

use std::path::{Path, PathBuf};

use decker_session::OpenDocument;
use decker_typeset::slides::{self, Pages};
use decker_typeset::{write, Engine};

use crate::{presentation, report};

/// The arguments of `decker typeset`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document or presentation: a `document.md` or `presentation.toml` file, or the
    /// folder that holds one.
    document: PathBuf,
    /// Where to write the PDF. Without it, next to the document, with `.pdf`.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Prints the Typst source instead of writing a PDF.
    #[arg(long)]
    typst: bool,
    /// For a presentation: one page a click, with its builds, to present from. Without
    /// it, one page a slide.
    #[arg(long)]
    clicks: bool,
}

/// Runs the command. An error is a message for the person at the terminal.
///
/// The document is opened as an app opens it (`decker_session`), so that the command
/// line and the apps read the folder, mend the bibliography and report problems the
/// same way.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    if let Some(folder) = presentation::folder_of(&arguments.document) {
        return run_presentation(arguments, &folder);
    }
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
    let pdf = open.pdf().ok_or("the document cannot be typeset")?.map_err(|error| error.to_string())?;
    let output = arguments.output.clone().unwrap_or_else(|| open.folder().file().with_extension("pdf"));
    save(&output, &pdf, delta.page_count)
}

/// Runs the command on the presentation of a folder.
fn run_presentation(arguments: &Arguments, folder: &Path) -> Result<(), String> {
    let opened = presentation::open(folder)?;
    let pages = if arguments.clicks { Pages::Clicks } else { Pages::Slides };
    if arguments.typst {
        println!("{}", slides::write(&opened.presentation, &opened.options(pages)).source);
        return Ok(());
    }
    let typeset = opened.typeset(pages)?;
    report::print_all(&opened.diagnostics(&typeset));
    // A presentation has no standard of its own to meet (that is a document's layout).
    let pdf = typeset.compiled.pdf("", None).map_err(|error| error.to_string())?;
    let output = arguments.output.clone().unwrap_or_else(|| folder.join("presentation.pdf"));
    save(&output, &pdf, typeset.compiled.page_count())
}

/// Writes a PDF and says where, with its number of pages.
fn save(output: &Path, pdf: &[u8], pages: usize) -> Result<(), String> {
    std::fs::write(output, pdf).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("{} ({pages} page{})", output.display(), if pages == 1 { "" } else { "s" });
    Ok(())
}
