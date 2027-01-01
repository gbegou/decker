//! `decker export` on a presentation: PowerPoint, a picture of each page, a Typst project.

use std::path::{Path, PathBuf};

use decker_convert::{pptx, typst_project, Cleaner};
use decker_session::{CopyOf, OpenPresentation, PictureFormat, SlidesPages};
use decker_typeset::Engine;

use crate::export::{Arguments, Format};
use crate::place::Named;
use crate::report::counted;
use crate::{presentation, report};

/// Runs the command on a presentation: opens it as the app does, writes it, and prints what
/// could not be written as the presentation has it.
pub fn run(arguments: &Arguments, named: &Named) -> Result<(), String> {
    let mut open = presentation::open(named.folder())?;
    let pages = if arguments.per_click { SlidesPages::Clicks } else { SlidesPages::Slides };
    let of = (pages, arguments.copied());
    // `unwrap_or_else` cannot pass an error on, so the place is chosen by a `match`.
    let to = |ending: &str| -> Result<PathBuf, String> {
        match &arguments.output {
            Some(output) => Ok(output.clone()),
            None => named.beside(ending),
        }
    };
    let folder = format!("-{}", arguments.to.suffix());
    match arguments.to {
        Format::Powerpoint => powerpoint(&open, of.1, &to(".pptx")?),
        Format::Svg => pictures(&mut open, of, PictureFormat::Svg, &to(&folder)?),
        Format::Png => pictures(&mut open, of, PictureFormat::Png, &to(&folder)?),
        Format::Typst => {
            let printed = open.for_file(of.0.audience(), of.1)?;
            let (files, options) = open.export_options(&printed, of.0);
            let (engine, to) = (Engine::new(), to(&folder)?);
            let written = typst_project::export_presentation(&engine, &printed, &files, &options, &to);
            let (files, problems) = written.map_err(|error| error.to_string())?;
            report::print_presentation(printed.with_names(), &problems);
            report::print_presentation(printed.with_names(), printed.left_out());
            said(&to, files.len());
            Ok(())
        }
        Format::Latex | Format::Pandoc | Format::Word => {
            Err("A presentation can be exported as powerpoint, svg, png or typst.".to_string())
        }
    }
}

/// Writes the PowerPoint file.
fn powerpoint(open: &OpenPresentation, copied: CopyOf<'_>, to: &Path) -> Result<(), String> {
    let printed = open.for_powerpoint(copied)?;
    let problems = pptx::export(&printed, open.folder().path(), to).map_err(|error| error.to_string())?;
    report::print_presentation(printed.with_names(), &problems);
    report::print_presentation(printed.with_names(), printed.left_out());
    println!("{}", to.display());
    Ok(())
}

/// Writes a picture of each page in a folder.
fn pictures(
    open: &mut OpenPresentation,
    of: (SlidesPages, CopyOf<'_>),
    format: PictureFormat,
    to: &Path,
) -> Result<(), String> {
    let engine = Engine::new();
    // The pages of every slide are the editor's: typeset first. It also says what is wrong.
    let delta = open.refresh(&engine);
    report::print_presentation(open.presentation(), &delta.diagnostics);
    let printed = open.for_file(of.0.audience(), of.1)?;
    let (mut cleaner, left_out) = (Cleaner::of(&printed), printed.left_out().to_vec());
    let files = open.pictures(&engine, of, format, to, &mut |name, content| cleaner.file(name, content))?;
    report::print_presentation(open.presentation(), &cleaner.finish());
    report::print_presentation(open.presentation(), &left_out);
    said(to, files.len());
    Ok(())
}

/// Says where files were written, and how many.
fn said(to: &Path, files: usize) {
    println!("{} ({})", to.display(), counted(files, "{count} file", "{count} files"));
}
