//! `decker export`: a document or a presentation written in another format.
//!
//! ```text
//! decker export report --to latex              writes the folder report-latex/
//! decker export report --to typst -o out/      writes the folder out/
//! decker export report --to pandoc             writes report-pandoc/main.md
//! decker export report --to word               writes report.docx
//! decker export talk --to powerpoint           writes talk.pptx
//! decker export talk --to png --of talk        writes talk-png/slide-01-0.png…
//! decker export talk --to typst                writes the folder talk-typst/
//! ```
//!
//! What is written is told by what the source holds: a `document.md` or a
//! `presentation.toml` (`export_slides.rs`).

use std::path::{Path, PathBuf};

use decker_session::{is_presentation, parts_left_out, CopyOf, OpenDocument};
use decker_typeset::Engine;

use crate::place::Named;
use crate::report::counted;
use crate::typeset::Of;
use crate::{export_slides, report};

/// A format `decker export` writes.
// `clap::ValueEnum` makes the names of the variants, in small letters, the words the
// person types after `--to`.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Format {
    /// A folder with `main.tex`, the notations, the bibliography and the pictures.
    Latex,
    /// A folder that Typst can typeset without decker: `main.typ` and everything it needs.
    Typst,
    /// A folder with `main.md` in pandoc's Markdown, the bibliography and the pictures.
    Pandoc,
    /// A Word file, with tracked changes and comments as Word's own.
    Word,
    /// A PowerPoint file, from a presentation, with its builds and transitions.
    Powerpoint,
    /// A folder with one SVG per page, from a presentation.
    Svg,
    /// A folder with one PNG per page, from a presentation.
    Png,
}

impl Format {
    /// What is added to the name of the document to name the folder of the export.
    pub fn suffix(self) -> &'static str {
        match self {
            Format::Latex => "latex",
            Format::Typst => "typst",
            Format::Pandoc => "pandoc",
            Format::Word => "word",
            Format::Powerpoint => "powerpoint",
            Format::Svg => "svg",
            Format::Png => "png",
        }
    }
}

/// The arguments of `decker export`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Document or presentation: a `.dkw` or `.dks` file, or a folder
    pub document: PathBuf,
    /// Format: `latex`, `word`, `pandoc` or `typst` for a document; `powerpoint`, `svg`, `png` or
    /// `typst` for a presentation
    #[arg(long, value_enum)]
    pub to: Format,
    /// Which pages of a presentation to export as `svg`, `png` or `typst`: `handout` (one per slide),
    /// `talk` (one per click) or `everything` (drafts included)
    #[arg(long, value_enum, default_value = "handout")]
    pub of: Of,
    /// Output folder, or file for Word and PowerPoint [default: next to the document, such as
    /// `report-latex` or `report.docx`]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// With `latex`: typeset drawings written in LaTeX code (TikZ) with the LaTeX installed on this computer. Such
    /// drawings are programs, so only use this for documents you trust
    #[arg(long)]
    pub typeset_drawings: bool,
    /// Write this edition, such as `key`; `all` leaves nothing out [default: the first edition of a document, the
    /// handout of a presentation, its talk for PowerPoint]
    #[arg(long, value_name = "EDITION")]
    pub edition: Option<String>,
    /// Print the named values of another file in the document folder, such as `values-B.toml` [default:
    /// those of the edition, or `values.toml`]
    #[arg(long, value_name = "FILE")]
    pub values: Option<String>,
}

impl Arguments {
    /// The edition and the values of a file of a presentation.
    pub fn copied(&self) -> CopyOf<'_> {
        CopyOf { edition: self.edition.as_deref(), values: self.values.as_deref() }
    }
}

/// Runs the command: opens the document as an app does, writes it, and prints what
/// could not be written as the document has it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let named = Named::of(&arguments.document)?;
    if is_presentation(named.folder()) {
        return export_slides::run(arguments, &named);
    }
    let (open, chapter) = named.open()?;
    let companions = open.companions();
    let file = open.for_file(arguments.edition.as_deref(), arguments.values.as_deref())?;
    let numbered = file.with_numbers();
    let document = numbered.as_ref();
    let folder = open.folder().path();
    report::print(document, &parts_left_out(document));
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => match &chapter {
            Some(file) => named.beside_chapter(file, &format!("-{}", arguments.to.suffix()))?,
            None => named.beside(&format!("-{}", arguments.to.suffix()))?,
        },
    };
    let files = match arguments.to {
        Format::Latex => {
            let notations = companions.notations.as_ref();
            let asked = decker_convert::latex::Asked {
                chapter: chapter.as_deref(),
                typeset_drawings: arguments.typeset_drawings,
            };
            let exported = decker_convert::latex::export_for(document, notations, folder, &output, asked);
            let (written, files) = exported.map_err(|error| error.to_string())?;
            named.print(&open, &written.diagnostics);
            files
        }
        Format::Word => {
            // One file, not a folder: `report-word` becomes `report.docx` when no
            // place is given.
            let to = if arguments.output.is_some() { output.clone() } else { word_file(&output) };
            let problems =
                decker_convert::docx::export(document, chapter.as_deref(), companions.notations.as_ref(), folder, &to)
                    .map_err(|error| error.to_string())?;
            named.print(&open, &problems);
            println!("{}", to.display());
            return Ok(());
        }
        Format::Pandoc => {
            let to = output.join(decker_convert::pandoc::MAIN_FILE);
            let exported = decker_convert::pandoc::export(document, companions.notations.as_ref(), folder, &to);
            let (written, files) = exported.map_err(|error| error.to_string())?;
            named.print(&open, &written.diagnostics);
            files
        }
        Format::Typst => typst_project(arguments, &named, &output)?,
        Format::Powerpoint | Format::Svg | Format::Png => {
            return Err("A document can be exported as latex, word, pandoc or typst.".to_string());
        }
    };
    println!("{} ({})", output.display(), counted(files.len(), "file"));
    Ok(())
}

/// Writes the Typst project, and gives the names of its files.
fn typst_project(arguments: &Arguments, named: &Named, output: &Path) -> Result<Vec<String>, String> {
    // A chapter is written as it is when it's open alone.
    let alone = OpenDocument::open(named.folder(), "").map_err(|error| error.to_string())?.0;
    let file = alone.for_file(arguments.edition.as_deref(), arguments.values.as_deref())?;
    let (files, options) = (alone.files(), alone.export_options(&file));
    let exported = decker_convert::typst_project::export(&Engine::new(), &file.document, &files, &options, output);
    let (files, problems) = exported.map_err(|error| error.to_string())?;
    report::print(&file.document, &problems);
    Ok(files)
}

/// The Word file written when no place is given: beside the document's folder, with
/// its name (`report-word` is the name the other formats would give their folder).
fn word_file(folder: &Path) -> PathBuf {
    let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    folder.with_file_name(format!("{}.docx", name.trim_end_matches("-word")))
}
