//! `decker typeset`: a document or a presentation to PDF.
//!
//! A document with errors has a PDF all the same, where what is wrong shows as it is typed. The command then fails
//! once it is written, so that a script does not hand out such a file.

use std::path::{Path, PathBuf};

use decker_doc::{to_hand_out, Diagnostic, Edition, Severity};
use decker_session::{
    check_pdf, check_slides_pdf, is_presentation, pdf_notes, OpenDocument, OpenPresentation, PdfChoices, SlidesPages,
};
use decker_typeset::{write, Engine};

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
    #[arg(long, conflicts_with = "all_editions")]
    typst: bool,
    /// Presentation: write one page per click, with the builds, to present the PDF. Without `--edition`, the talk
    /// [default: one page per slide, the handout]
    #[arg(long, conflicts_with_all = ["with_notes", "per_page"])]
    per_click: bool,
    /// Presentation: write each slide with its speaker notes underneath, on A4. Without `--edition`, the talk
    #[arg(long, conflicts_with = "per_page")]
    with_notes: bool,
    /// Presentation: put several slides on each A4 page: 2, 4 or 6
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

impl Arguments {
    /// What a page of the PDF of a presentation is.
    fn slides(&self) -> Result<SlidesPages, String> {
        let per_page = self.per_page.as_deref().and_then(|count| count.parse().ok());
        SlidesPages::asked(self.per_click, self.with_notes, per_page, self.lines)
    }

    /// The files to write, one for each edition when asked so.
    fn copies(&self, editions: &[Edition], choices: &PdfChoices, output: &Path) -> Vec<Copy> {
        // A document without editions is one copy all the same.
        if !self.pdf.all_editions || editions.is_empty() {
            return vec![Copy { choices: choices.clone(), output: output.to_owned() }];
        }
        let copy = |edition: &Edition| Copy {
            choices: PdfChoices { edition: Some(edition.id.clone()).filter(|id| !id.is_empty()), ..choices.clone() },
            output: beside(output, &edition.id),
        };
        to_hand_out(editions).into_iter().map(copy).collect()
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
        let choices = arguments.pdf.choices(&open.document().meta);
        let printed = open.for_file(choices.copied(), None)?;
        println!("{}", write(printed.with_names(), &open.export_options(&printed)).source);
        return Ok(());
    }
    let engine = Engine::new();
    let chapter = arguments.chapter.as_deref().map(|name| open.chapter_file(name)).transpose()?;
    // The pages of `chapters/tank.md` are those of the chapter.
    let chapter = chapter.or(named_chapter.filter(|_| arguments.pdf.is_whole()));
    let choices = PdfChoices { chapter, ..arguments.pdf.choices(&open.document().meta) };
    let output = arguments.output.clone().unwrap_or_else(|| match &choices.chapter {
        // Beside its text, or beside the `.dkw` file under its own name.
        Some(file) => match named.file() {
            Some(document) => document.with_file_name(pdf_name(file)),
            None => open.folder().path().join(file).with_extension("pdf"),
        },
        None => named.pdf(open.folder().file().with_extension("pdf")),
    });
    let mut copies = arguments.copies(&open.editions(), &choices, &output);
    // When only the chapter changed since the last build, the others are not laid out again. That build is of one copy.
    if let ([copy], Some(file)) = (copies.as_mut_slice(), choices.chapter.as_deref()) {
        if let Some(alone) = open.chapter_as_built(file, &choices) {
            open = alone;
            copy.choices.chapter = None;
        }
    }
    let delta = open.refresh(&engine);
    let mut errors = named.print(&open, &delta.diagnostics);
    for copy in &copies {
        errors |= write_document(&open, &named, &engine, copy)?;
    }
    outcome(errors, WITH_ERRORS)
}

/// One file to write: of an edition, at a path.
struct Copy {
    /// What is chosen for it.
    choices: PdfChoices,
    /// Where it goes.
    output: PathBuf,
}

/// Where the copy of an edition goes when there is one for each: `exam-key.pdf` beside `exam.pdf`. The edition without an
/// id, which a document has when it has no editions of its own, keeps the plain name.
fn beside(output: &Path, edition: &str) -> PathBuf {
    if edition.is_empty() {
        return output.to_owned();
    }
    let stem = output.file_stem().unwrap_or_default().to_string_lossy();
    output.with_file_name(format!("{stem}-{edition}.pdf"))
}

/// Writes one copy of a document. Gives whether it has errors.
fn write_document(open: &OpenDocument, named: &Named, engine: &Engine, copy: &Copy) -> Result<bool, String> {
    let Copy { choices, output } = copy;
    let printed = open.for_file(choices.copied(), None)?;
    let mut errors = named.print(open, &check_pdf(&printed, choices));
    // The checks above speak of the editions of the document. This one may be made for this file only.
    let is_chosen = choices.edition.as_deref().is_some_and(|id| !id.is_empty());
    let is_new = |one: &&Diagnostic| is_chosen || one.severity == Severity::Note;
    errors |= named.print(open, &printed.left_out().iter().filter(is_new).cloned().collect::<Vec<_>>());
    // No pages at all: Typst refused the document, and the diagnostics already printed say why.
    let built = open.pdf_and_pages(engine, choices).ok_or("Could not typeset the document.")??;
    // A `.dkw` file is read into a folder that is removed after.
    if named.file().is_none() {
        open.keep_build(&built, choices);
    }
    save(output, &built.pdf, built.pages)?;
    Ok(errors)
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
        let choices = arguments.pdf.choices(&open.presentation().meta);
        println!("{}", presentation::source(&open, pages, choices.copied())?);
        return Ok(());
    }
    let engine = Engine::new();
    let delta = open.refresh(&engine);
    let mut errors = report::print_presentation(open.presentation(), &delta.diagnostics);
    let choices = arguments.pdf.choices(&open.presentation().meta);
    let output = arguments.output.clone().unwrap_or_else(|| named.pdf(open.folder().path().join("presentation.pdf")));
    for copy in arguments.copies(&open.presentation().editions(), &choices, &output) {
        errors |= write_presentation(&mut open, &engine, pages, arguments.notes, &copy)?;
    }
    outcome(errors, WITH_ERRORS)
}

/// Writes one copy of a presentation, with a file of its notes beside it when `notes`. Gives whether it has errors.
fn write_presentation(
    open: &mut OpenPresentation,
    engine: &Engine,
    pages: SlidesPages,
    notes: bool,
    copy: &Copy,
) -> Result<bool, String> {
    let Copy { choices, output } = copy;
    let printed = open.for_file(pages.audience(), choices.copied())?;
    let mut errors = report::print_presentation(open.presentation(), &check_slides_pdf(&printed, choices));
    errors |= report::print_presentation(open.presentation(), printed.left_out());
    let made = open.pdf(engine, pages, choices)?;
    save(output, &made.pdf, made.pages)?;
    if notes && !made.notes.is_empty() {
        let file = pdf_notes::file_of(output);
        std::fs::write(&file, made.notes).map_err(|error| decker_disk::not_saved(&file, &error))?;
        println!("{}", file.display());
    }
    Ok(errors)
}

/// Writes a PDF and says where, with its number of pages. A folder that is not there is made, as
/// `decker export` does.
fn save(output: &Path, pdf: &[u8], pages: usize) -> Result<(), String> {
    let folder = output.parent().unwrap_or(Path::new(""));
    let written = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(output, pdf));
    written.map_err(|error| decker_disk::not_saved(output, &error))?;
    println!("{} ({})", output.display(), counted(pages, "{count} page", "{count} pages"));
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

    /// The names of the PDFs that `--all-editions` writes for the file `name` with this content, in alphabetical order.
    fn all_editions(name: &str, content: &str) -> Vec<String> {
        let place = tempfile::tempdir().unwrap();
        let out = place.path().join("out");
        std::fs::write(place.path().join(name), content).unwrap();
        let output = out.join("exam.pdf");
        let words = ["typeset", place.path().to_str().unwrap(), "--all-editions", "-o", output.to_str().unwrap()];
        assert_eq!(run(&Typed::parse_from(words).arguments), Ok(()));
        let files = std::fs::read_dir(out).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap());
        let mut files: Vec<String> = files.collect();
        files.sort();
        files
    }

    #[test]
    fn all_editions_are_one_file_each_named_after_them() {
        let question = "Why?\n\n::: {.answer lines=\"2\"}\n:::\n\n::: {.solution}\nSo.\n:::\n";
        let paper = ["exam-all.pdf", "exam-booklet.pdf", "exam-questions.pdf", "exam.pdf"];
        assert_eq!(all_editions("document.md", question), paper);
        // With editions of its own, they are what the document is given as: not everything in it.
        let own = "+++\n[editions.paper]\nname = \"Paper\"\n\n[editions.key]\nshows = [\"solution\"]\n+++\n\n";
        let given = ["exam-booklet.pdf", "exam-key.pdf", "exam-paper.pdf"];
        assert_eq!(all_editions("document.md", &format!("{own}{question}")), given);
        // A document without any is one file, and a presentation has its two.
        assert_eq!(all_editions("document.md", "Plain.\n"), ["exam.pdf"]);
        let deck = "title = \"Tides\"\n\n[[slides]]\n";
        assert_eq!(all_editions("presentation.toml", deck), ["exam-handout.pdf", "exam-talk.pdf"]);
    }
}
