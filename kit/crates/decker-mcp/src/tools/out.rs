//! The tools whose effects reach outside the document: writing it in another format, and
//! running a macro. The person is asked before either.

use std::path::{Path, PathBuf};

use decker_host::{Call, ExportFormat, MacroEntry, OpenedKind, Reply};
use decker_session::{MacroOutcome, SlidesPdf};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Effect, Tool};
use crate::access;
use crate::consent::{Caller, Permission};
use crate::desk::{shown, Desk};
use crate::outcome::{refuse, Answer, Outcome};

/// The formats a document or a presentation can be written in.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Format {
    /// A document's pages; a presentation's slides, a page for each click.
    Pdf,
    /// Presentation: a page for each slide, for printing.
    PdfHandout,
    /// Presentation: each slide of the talk with the speaker's notes under it.
    PdfNotes,
    /// Presentation: a folder with a picture of each slide.
    Png,
    /// Presentation: a folder with a drawing of each slide.
    Svg,
    /// Word (.docx).
    Word,
    /// PowerPoint (.pptx).
    Powerpoint,
    /// A folder with the LaTeX source, `main.tex`, and what it needs.
    Latex,
    /// A folder with a Typst project.
    TypstProject,
    /// A folder with Markdown for Pandoc and its pictures.
    Pandoc,
    /// Presentation: its layouts and themes as a file (.dkl), for other presentations.
    Layouts,
}

impl Format {
    /// What the name of the file must end in; `None` for a folder.
    fn ending(self) -> Option<&'static str> {
        match self {
            Format::Pdf | Format::PdfHandout | Format::PdfNotes => Some("pdf"),
            Format::Word => Some("docx"),
            Format::Powerpoint => Some("pptx"),
            Format::Layouts => Some("dkl"),
            Format::TypstProject | Format::Latex | Format::Pandoc | Format::Png | Format::Svg => None,
        }
    }
}

/// The arguments of `export`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Exporting {
    /// The path of the document or presentation.
    document: String,
    /// The format.
    format: Format,
    /// The path of the file to write (one that is there is replaced), or of the folder to make.
    to: String,
}

/// The arguments of `run_macro`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Running {
    /// The path of the document or presentation.
    document: String,
    /// The name of the macro's file, as `list_references` with `macros` gives it.
    name: String,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "export",
            "Export",
            Effect::Overwrites,
            "Writes a document as PDF, Word, LaTeX, Typst or Pandoc Markdown, or a presentation as PDF, PowerPoint, pictures or Typst. \
             The person may be asked to allow it.",
            export,
        ),
        Tool::new(
            "run_macro",
            "Run macro",
            Effect::Overwrites,
            "Runs one of the person's Python macros on the document, as one step of undo, and answers with what it \
             printed. The person is asked to allow it, since a macro can do anything on their computer. There is no \
             way to run code of yours.",
            run_macro,
        ),
    ]
}

/// Writes a document in another format.
fn export(desk: &Desk, caller: &Caller, asked: Exporting) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let slides = opened.kind == OpenedKind::Presentation;
    let format = asked.format;
    let fits = match format {
        Format::Pdf | Format::TypstProject => true,
        Format::PdfHandout | Format::PdfNotes | Format::Powerpoint | Format::Png | Format::Svg | Format::Layouts => {
            slides
        }
        _ => !slides,
    };
    if !fits {
        let (what, others) = if slides {
            ("presentation", "pdf, pdf_handout, pdf_notes, powerpoint, png, svg, typst_project, layouts")
        } else {
            ("document", "pdf, word, latex, typst_project, pandoc")
        };
        return Err(refuse(format!("A {what} is written as one of: {others}.")));
    }
    let to = access::resolve(caller, &asked.to)?;
    check_target(&to, format)?;
    let shown_to = shown(caller, &to);
    let known = if to.exists() { ", replacing what is there" } else { "" };
    if caller.allowed.contains(&Permission::Export) {
        // Allowed in the folders given; elsewhere it is asked like any other file.
        access::permit(caller, &to, "write")?;
    } else {
        caller.permit(
            Permission::Export,
            format!("write {format:?} {}", to.display()),
            format!("Allow {} to write {}{known}?", caller.name, to.display()),
        )?;
    }
    // What was edited just now must be in the pages.
    desk.typeset(opened.session)?;
    let (session, path) = (opened.session, to.display().to_string());
    let reply = desk.call(match format {
        Format::Pdf if slides => Call::SlidesExportPdf { session, path, of: SlidesPdf::Talk, choices: Box::default() },
        Format::PdfHandout => Call::SlidesExportPdf { session, path, of: SlidesPdf::Handout, choices: Box::default() },
        Format::PdfNotes => Call::SlidesExportPdf { session, path, of: SlidesPdf::Notes, choices: Box::default() },
        Format::Png => Call::Export { session, format: ExportFormat::Png, path },
        Format::Svg => Call::Export { session, format: ExportFormat::Svg, path },
        Format::Pdf => Call::ExportPdf { session, path, choices: Box::default() },
        Format::Word => Call::Export { session, format: ExportFormat::Word, path },
        Format::Powerpoint => Call::Export { session, format: ExportFormat::PowerPoint, path },
        Format::Latex => Call::Export { session, format: ExportFormat::Latex, path },
        Format::TypstProject => Call::Export { session, format: ExportFormat::TypstProject, path },
        Format::Layouts => Call::LayoutsSave { session, path },
        Format::Pandoc => Call::Export { session, format: ExportFormat::Pandoc, path },
    })?;
    let mut lines = vec![format!("Written: {shown_to}")];
    if let Reply::Exported(problems) = reply {
        lines.extend(problems.iter().take(20).map(|problem| format!("- {}", problem.message)));
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// Refuses a target that is not of the format: what is written must be what its name says,
/// so that a yes to "write notes.pdf" is not a script put where programs are looked for.
fn check_target(to: &Path, format: Format) -> Result<(), crate::outcome::Stop> {
    let ending = to.extension().map(|end| end.to_string_lossy().to_lowercase());
    match format.ending() {
        Some(wanted) if ending.as_deref() != Some(wanted) => {
            return Err(refuse(format!("The name of the file must end in .{wanted}.")));
        }
        None if to.exists() => return Err(refuse("This format goes to a folder that is not there yet.")),
        _ => {}
    }
    if to.is_dir() {
        return Err(refuse("There is a folder of that name."));
    }
    if !to.parent().is_some_and(Path::is_dir) {
        return Err(refuse("The folder to write in does not exist."));
    }
    Ok(())
}

/// Runs a macro of the person or of the document, once they agreed to its very text.
fn run_macro(desk: &Desk, caller: &Caller, asked: Running) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let Reply::MacroList(list) = desk.call(Call::MacroList { session: opened.session })? else {
        return Err(refuse("The macros could not be listed."));
    };
    let named: Vec<&MacroEntry> = list.macros.iter().filter(|entry| entry.file == asked.name).collect();
    let entry = match named[..] {
        [entry] => entry,
        [] => return Err(refuse("There is no such macro: `list_references` with `macros` lists them.")),
        _ => return Err(refuse("Two macros have this name: the person runs the one they mean in decker.")),
    };
    let path = PathBuf::from(&entry.path);
    let text = std::fs::read_to_string(&path).map_err(|error| refuse(decker_disk::not_opened(&entry.path, &error)))?;
    caller.permit(
        Permission::Macros,
        // The whole text: a yes is for what the macro is now, not for what it may become.
        format!("run {} {text}", entry.path),
        format!(
            "Allow {} to run the macro {} ({}) on {}? A macro can do anything on this computer.",
            caller.name,
            entry.file,
            path.display(),
            shown(caller, &opened.place)
        ),
    )?;
    let (end, printed) = desk.host().run_macro_once(opened.session, &entry.path, &text).map_err(refuse)?;
    let printed = if printed.is_empty() { String::new() } else { format!("\nIt printed:\n{}", printed.join("\n")) };
    if end.outcome == MacroOutcome::Done {
        return Ok(Outcome::text(format!("The macro is done.{printed}")));
    }
    let line = end.line.map(|line| format!(" (line {line})")).unwrap_or_default();
    let left = if end.restored { "The document is as it was before." } else { "The document may be half changed." };
    Err(refuse(format!("The macro failed{line}: {} {left}{printed}", end.message)))
}
