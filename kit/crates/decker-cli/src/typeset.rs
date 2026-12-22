//! `decker typeset`: a document or a presentation to PDF.

use std::path::{Path, PathBuf};

use decker_session::{is_presentation, pdf_notes, OpenDocument, SlidesPdf};
use decker_typeset::{write, Engine};

use crate::place::Named;
use crate::{presentation, report};

/// The arguments of `decker typeset`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The document or presentation: a `.dkw` or `.dks` file, a `document.md` or
    /// `presentation.toml` file, or the folder that holds one.
    document: PathBuf,
    /// Where to write the PDF. Without it, next to the document, with `.pdf`.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Prints the Typst source instead of writing a PDF.
    #[arg(long)]
    typst: bool,
    /// For a presentation, which PDF: `handout` (one page a slide, the slides of the
    /// handout), `talk` (one page a click, the slides of the talk), `everything` (one page
    /// a slide, drafts too, to proofread), or `notes` (each slide of the talk with the
    /// speaker's notes under it, to print).
    #[arg(long, value_enum, default_value = "handout")]
    of: Of,
    /// For a presentation, also writes the speaker's notes beside the PDF, page by page
    /// (`talk.notes.md` for `talk.pdf`): decker Talk shows them when it presents that PDF.
    #[arg(long)]
    notes: bool,
}

/// Which PDF of a presentation `decker typeset --of` makes.
// `clap::ValueEnum` makes the names of the variants, in small letters, the words the
// person types after `--of`.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Of {
    /// One page a slide, the slides of the handout.
    Handout,
    /// One page a click, the slides of the talk.
    Talk,
    /// One page a slide, every slide, drafts too.
    Everything,
    /// Each slide of the talk with the speaker's notes under it.
    Notes,
}

impl Of {
    /// The session's name for it.
    pub fn pdf(self) -> SlidesPdf {
        match self {
            Of::Handout => SlidesPdf::Handout,
            Of::Talk => SlidesPdf::Talk,
            Of::Everything => SlidesPdf::Everything,
            Of::Notes => SlidesPdf::Notes,
        }
    }
}

/// Runs the command. An error is a message for the person at the terminal.
///
/// The document is opened as an app opens it (`decker_session`), so that the command
/// line and the apps read the folder, mend the bibliography and report problems the
/// same way.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let named = Named::of(&arguments.document)?;
    if is_presentation(named.folder()) {
        return run_presentation(arguments, &named);
    }
    // The recovery copy, if any, is not used here: the command typesets what is saved.
    let (mut open, _) = OpenDocument::open(named.folder(), "").map_err(|error| error.to_string())?;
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
    let output = arguments.output.clone().unwrap_or_else(|| named.pdf(open.folder().file().with_extension("pdf")));
    save(&output, &pdf, delta.page_count)
}

/// Runs the command on a presentation.
fn run_presentation(arguments: &Arguments, named: &Named) -> Result<(), String> {
    let mut open = presentation::open(named.folder())?;
    let pages = arguments.of.pdf();
    if arguments.typst {
        println!("{}", presentation::source(&open, pages));
        return Ok(());
    }
    let engine = Engine::new();
    let delta = open.refresh(&engine);
    report::print_presentation(open.presentation(), &delta.diagnostics);
    let made = open.pdf(&engine, pages)?;
    let output = arguments.output.clone().unwrap_or_else(|| named.pdf(open.folder().path().join("presentation.pdf")));
    save(&output, &made.pdf, made.pages)?;
    if arguments.notes && !made.notes.is_empty() {
        let file = pdf_notes::file_of(&output);
        std::fs::write(&file, made.notes).map_err(|error| format!("{}: {error}", file.display()))?;
        println!("{}", file.display());
    }
    Ok(())
}

/// Writes a PDF and says where, with its number of pages.
fn save(output: &Path, pdf: &[u8], pages: usize) -> Result<(), String> {
    std::fs::write(output, pdf).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("{} ({pages} page{})", output.display(), if pages == 1 { "" } else { "s" });
    Ok(())
}
