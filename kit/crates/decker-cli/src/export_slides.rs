//! `decker export` on a presentation: PowerPoint, a picture of each page, a Typst project.

use std::path::{Path, PathBuf};

use decker_session::{OpenPresentation, PictureFormat, SlidesPdf};
use decker_typeset::Engine;

use crate::export::{Arguments, Format};
use crate::place::Named;
use crate::report::counted;
use crate::{presentation, report};

/// Runs the command on a presentation: opens it as the app does, writes it, and prints what
/// could not be written as the presentation has it.
pub fn run(arguments: &Arguments, named: &Named) -> Result<(), String> {
    let mut open = presentation::open(named.folder())?;
    let of = arguments.of.pdf();
    // `unwrap_or_else` cannot pass an error on, so the place is chosen by a `match`.
    let to = |ending: &str| -> Result<PathBuf, String> {
        match &arguments.output {
            Some(output) => Ok(output.clone()),
            None => named.beside(ending),
        }
    };
    let folder = format!("-{}", arguments.to.suffix());
    match arguments.to {
        Format::Powerpoint => powerpoint(&open, &to(".pptx")?),
        Format::Svg => pictures(&mut open, of, PictureFormat::Svg, &to(&folder)?),
        Format::Png => pictures(&mut open, of, PictureFormat::Png, &to(&folder)?),
        Format::Typst => {
            let (files, options) = open.typesetting_of(of);
            let (engine, to) = (Engine::new(), to(&folder)?);
            let written =
                decker_convert::typst_project::export_presentation(&engine, open.presentation(), &files, &options, &to);
            let (files, problems) = written.map_err(|error| error.to_string())?;
            report::print_presentation(open.presentation(), &problems);
            said(&to, files.len());
            Ok(())
        }
        Format::Latex | Format::Pandoc | Format::Word => {
            Err("A presentation can be exported as powerpoint, svg, png or typst.".to_string())
        }
    }
}

/// Writes the PowerPoint file.
fn powerpoint(open: &OpenPresentation, to: &Path) -> Result<(), String> {
    let (presentation, folder) = (open.presentation(), open.folder().path());
    let numbered = presentation.with_values(&open.companions().values);
    let problems = decker_convert::pptx::export(&numbered, open.companions().notations.as_ref(), folder, to)
        .map_err(|error| error.to_string())?;
    report::print_presentation(presentation, &problems);
    println!("{}", to.display());
    Ok(())
}

/// Writes a picture of each page in a folder.
fn pictures(open: &mut OpenPresentation, of: SlidesPdf, format: PictureFormat, to: &Path) -> Result<(), String> {
    let engine = Engine::new();
    // The pages of every slide are the editor's: typeset first. It also says what is wrong.
    let delta = open.refresh(&engine);
    report::print_presentation(open.presentation(), &delta.diagnostics);
    let mut cleaner = decker_convert::Cleaner::new(&open.presentation().meta);
    let files = open.pictures(&engine, of, format, to, &mut |name, content| cleaner.file(name, content))?;
    report::print_presentation(open.presentation(), &cleaner.finish());
    said(to, files.len());
    Ok(())
}

/// Says where files were written, and how many.
fn said(to: &Path, files: usize) {
    println!("{} ({})", to.display(), counted(files, "file"));
}
