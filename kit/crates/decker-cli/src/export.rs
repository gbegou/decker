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

use decker_session::{is_presentation, OpenDocument};
use decker_typeset::Engine;

use crate::place::Named;
use crate::typeset::Of;
use crate::{export_slides, report};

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
    /// A PowerPoint file, from a presentation, with its builds and transitions.
    Powerpoint,
    /// A folder with a drawing of each page of a presentation.
    Svg,
    /// A folder with a picture in pixels of each page of a presentation.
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
    /// The document: a `.dkw` file, a `document.md` file, or the folder that holds one.
    /// Or the presentation: a `.dks` file, a `presentation.toml` file, or the folder that
    /// holds one.
    pub document: PathBuf,
    /// The format to write. A presentation is written as `powerpoint`, `svg`, `png` or
    /// `typst`; a document as `latex`, `word`, `pandoc` or `typst`.
    #[arg(long, value_enum)]
    pub to: Format,
    /// For a presentation written as `svg`, `png` or `typst`, which pages: those of the
    /// handout (one a slide), of the talk (one a click), or of everything, drafts too.
    #[arg(long, value_enum, default_value = "handout")]
    pub of: Of,
    /// The folder to write in (the file, for Word and PowerPoint). Without it, next to
    /// the document, named after it and the format (`report-latex`, `report.docx`,
    /// `talk.pptx`).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// Runs the command: opens the document as an app does, writes it, and prints what
/// could not be written as the document has it.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let named = Named::of(&arguments.document)?;
    if is_presentation(named.folder()) {
        return export_slides::run(arguments, &named);
    }
    let (open, _) = OpenDocument::open(named.folder(), "").map_err(|error| error.to_string())?;
    let (document, companions) = (open.document(), open.companions());
    let folder = open.folder().path();
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => named.beside(&format!("-{}", arguments.to.suffix()))?,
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
        Format::Powerpoint | Format::Svg | Format::Png => {
            return Err("a document is written as latex, word, pandoc or typst".to_string());
        }
    };
    println!("{} ({} file{})", output.display(), files.len(), if files.len() == 1 { "" } else { "s" });
    Ok(())
}

/// The Word file written when no place is given: beside the document's folder, with
/// its name (`report-word` is the name the other formats would give their folder).
fn word_file(folder: &Path) -> PathBuf {
    let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    folder.with_file_name(format!("{}.docx", name.trim_end_matches("-word")))
}
