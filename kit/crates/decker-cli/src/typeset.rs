//! `decker typeset`: a document or a presentation to PDF.
//!
//! A document with errors has a PDF all the same, where what is wrong shows as it is typed. The command then fails
//! once it is written, so that a script does not hand out such a file.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use decker_doc::{Diagnostic, Severity};
use decker_session::{
    check_pdf, check_slides_pdf, is_presentation, parts_left_out, pdf_notes, OpenDocument, PdfChoices, Sheets,
    SlidesPdf,
};
use decker_typeset::{write, Engine, Options};

use crate::pdf_options::PdfOptions;
use crate::place::Named;
use crate::report::{counted, outcome};
use crate::{presentation, report};

/// The arguments of `decker typeset`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Document or presentation: a `.dkw` or `.dks` file, or a folder
    document: PathBuf,
    /// Output file [default: next to the document, ending in `.pdf`]
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Print the Typst source instead of writing a PDF
    #[arg(long)]
    typst: bool,
    /// Which pages to write for a presentation: `handout` (one per slide), `talk` (one per click), `everything`
    /// (one per slide, drafts included) or `notes` (slides with speaker notes)
    #[arg(long, value_enum, default_value = "handout")]
    of: Of,
    /// Put several slides of the handout on each A4 page: 2, 4 or 6
    #[arg(long, value_name = "SLIDES", value_parser = ["2", "4", "6"])]
    per_page: Option<String>,
    /// With `--per-page`, add lines for taking notes next to each slide
    #[arg(long, requires = "per_page")]
    lines: bool,
    /// Also save a presentation's speaker notes next to the PDF, for decker Talk (`talk.notes.md`
    /// for `talk.pdf`)
    #[arg(long)]
    notes: bool,
    /// Typeset one chapter only, with the page and section numbers it has in the full document. Give
    /// its file, such as `chapters/tank.md`, or `tank`
    #[arg(long, conflicts_with_all = ["typst", "pages"])]
    chapter: Option<String>,
    /// The options of the PDF.
    #[command(flatten)]
    pdf: PdfOptions,
}

/// What is said of a PDF made of a document or a presentation that has errors.
const WITH_ERRORS: &str = "The PDF was written, but it has the errors above.";

/// Which PDF of a presentation `decker typeset --of` makes.
// `clap::ValueEnum` makes the names of the variants, in small letters, the words the
// person types after `--of`.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Of {
    /// One page per slide, for the slides in the handout.
    Handout,
    /// One page per click, for the slides in the talk.
    Talk,
    /// One page per slide, including drafts.
    Everything,
    /// Each slide with its speaker notes underneath, handout-only slides too, but not drafts.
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

impl Arguments {
    /// Which PDF of a presentation is asked for.
    fn slides(&self) -> Result<SlidesPdf, String> {
        match (self.per_page.as_deref().and_then(|count| count.parse().ok()), self.of) {
            (None, of) => Ok(of.pdf()),
            (Some(per_page), Of::Handout) => Ok(SlidesPdf::Sheets(Sheets { per_page, lines: self.lines })),
            _ => Err("--per-page is for the handout: leave out --of.".to_string()),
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
    let (mut open, named_chapter) = named.open()?;
    if arguments.typst {
        let file = open.for_file(arguments.pdf.edition.as_deref(), arguments.pdf.values.as_deref())?;
        let options = Options { values: file.values.clone(), ..open.companions().options_for(open.document()) };
        println!("{}", write(&file.document.as_printed(), &options).source);
        return Ok(());
    }
    let engine = Engine::new();
    let chapter = arguments.chapter.as_deref().map(|name| open.chapter_file(name)).transpose()?;
    // The pages of `chapters/tank.md` are those of the chapter.
    let chapter = chapter.or(named_chapter.filter(|_| arguments.pdf.is_whole()));
    let mut choices = PdfChoices { chapter, ..arguments.pdf.choices(&open.document().meta) };
    let output = arguments.output.clone().unwrap_or_else(|| match &choices.chapter {
        // Beside its text, or beside the `.dkw` file under its own name.
        Some(file) => match named.file() {
            Some(document) => document.with_file_name(pdf_name(file)),
            None => open.folder().path().join(file).with_extension("pdf"),
        },
        None => named.pdf(open.folder().file().with_extension("pdf")),
    });
    // When only the chapter changed since the last build, the others are not laid out again.
    if let Some(alone) = choices.chapter.as_deref().and_then(|file| open.chapter_as_built(file, &choices)) {
        open = alone;
        choices.chapter = None;
    }
    let delta = open.refresh(&engine);
    let mut errors = named.print(&open, &delta.diagnostics);
    errors |= named.print(&open, &check_pdf(open.document(), &choices));
    errors |= named.print(&open, &left_out_of_file(&open, &choices)?);
    // No pages at all: Typst refused the document, and the diagnostics just printed
    // say why.
    let (pdf, count) = open.pdf_and_pages(&engine, &choices).ok_or("Could not typeset the document.")??;
    // A `.dkw` file is read into a folder that is removed after.
    if named.file().is_none() {
        open.keep_build();
    }
    save(&output, &pdf, count)?;
    outcome(errors, WITH_ERRORS)
}

/// What to say of the parts that the file leaves out, and that Problems did not say already.
fn left_out_of_file(open: &OpenDocument, choices: &PdfChoices) -> Result<Vec<Diagnostic>, String> {
    // Problems speaks of the editions of the document; this one may be made for this file only.
    let asked = open.for_file(choices.edition.as_deref(), choices.values.as_deref())?.document;
    let is_new = |one: &Diagnostic| matches!(asked, Cow::Owned(_)) || one.severity == Severity::Note;
    Ok(parts_left_out(&asked).into_iter().filter(is_new).collect())
}

/// The name of the PDF of the chapter in `file`: `tank.pdf` for `chapters/tank.md`.
fn pdf_name(file: &str) -> PathBuf {
    Path::new(Path::new(file).file_name().unwrap_or_default()).with_extension("pdf")
}

/// Runs the command on a presentation.
fn run_presentation(arguments: &Arguments, named: &Named) -> Result<(), String> {
    let mut open = presentation::open(named.folder())?;
    let pages = arguments.slides()?;
    if arguments.typst {
        let (edition, values) = (arguments.pdf.edition.as_deref(), arguments.pdf.values.as_deref());
        let copied = decker_session::CopyOf { edition, values };
        println!("{}", presentation::source(&open, pages, copied)?);
        return Ok(());
    }
    let engine = Engine::new();
    let delta = open.refresh(&engine);
    let mut errors = report::print_presentation(open.presentation(), &delta.diagnostics);
    let choices = arguments.pdf.choices(&open.presentation().meta);
    errors |= report::print_presentation(open.presentation(), &check_slides_pdf(open.presentation(), &choices));
    let made = open.pdf(&engine, pages, &choices)?;
    let output = arguments.output.clone().unwrap_or_else(|| named.pdf(open.folder().path().join("presentation.pdf")));
    save(&output, &made.pdf, made.pages)?;
    if arguments.notes && !made.notes.is_empty() {
        let file = pdf_notes::file_of(&output);
        std::fs::write(&file, made.notes).map_err(|error| decker_disk::not_saved(&file, &error))?;
        println!("{}", file.display());
    }
    outcome(errors, WITH_ERRORS)
}

/// Writes a PDF and says where, with its number of pages. A folder that is not there is made, as
/// `decker export` does.
fn save(output: &Path, pdf: &[u8], pages: usize) -> Result<(), String> {
    let folder = output.parent().unwrap_or(Path::new(""));
    let written = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(output, pdf));
    written.map_err(|error| decker_disk::not_saved(output, &error))?;
    println!("{} ({})", output.display(), counted(pages, "page"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    /// The arguments alone, as the person types them.
    #[derive(clap::Parser)]
    struct Typed {
        /// Those of the command.
        #[command(flatten)]
        arguments: Arguments,
    }

    #[test]
    fn a_document_with_an_error_has_its_pdf_and_the_command_fails() {
        let place = tempfile::tempdir().unwrap();
        let output = place.path().join("out.pdf");
        let typeset = |body: &str| {
            std::fs::write(place.path().join("document.md"), body).unwrap();
            let words = ["typeset", place.path().to_str().unwrap(), "-o", output.to_str().unwrap()];
            let done = run(&Typed::parse_from(words).arguments);
            assert!(output.is_file());
            done
        };
        assert_eq!(typeset("Fine: $x$.\n"), Ok(()));
        assert_eq!(typeset("Not fine: $unknownname$.\n"), Err(WITH_ERRORS.to_string()));
    }
}
