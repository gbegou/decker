//! The tools whose effects reach outside the document: writing it in another format, and
//! running a macro. The person is asked before either.

use std::path::{Path, PathBuf};

use decker_doc::{FileMetadata, Solutions};
use decker_host::{Call, ExportFormat, MacroEntry, OpenedKind, OpenedPlace, Reply, SessionId};
use decker_session::{GivenMetadata, MacroOutcome, PdfChoices, Sheets, SlidesPdf};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Effect, Tool};
use crate::access;
use crate::consent::{Caller, Permission};
use crate::desk::{shown, Desk};
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// The formats a document or a presentation can be written in.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Format {
    /// A document's pages; a presentation's slides, a page for each click.
    Pdf,
    /// Presentation: a page for each slide.
    PdfHandout,
    /// Presentation: each slide with its notes.
    PdfNotes,
    /// Presentation: a folder of pictures.
    Png,
    /// The same, as drawings.
    Svg,
    /// Word (.docx).
    Word,
    /// PowerPoint (.pptx).
    Powerpoint,
    /// A folder with `main.tex` and what it needs.
    Latex,
    /// A folder with a Typst project.
    TypstProject,
    /// A folder with Markdown for Pandoc and its pictures.
    Pandoc,
    /// Presentation: its layouts and themes (.dkl), for others.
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
    /// PDF: for this file only; what is left out is as the document says.
    #[serde(default)]
    pdf: Option<PdfAsked>,
    /// Document: whether this file has the solutions, `show` or `hide`; as the document says if left out.
    #[serde(default)]
    solutions: Option<Solutions>,
    /// Document: the file of named values this file is written with, `values-B.toml`; `values.toml` if left out.
    #[serde(default)]
    values: Option<String>,
}

/// What is asked of one PDF.
#[derive(Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
struct PdfAsked {
    /// `a-2b` for archives, `ua-1` for screen readers, another PDF/A level, or empty.
    standard: Option<String>,
    /// The pages, such as `1-3, 7`.
    pages: String,
    /// `pdf_handout`: how many slides are on each A4 page, 2, 4 or 6; left out, each slide is a page.
    slides_per_page: Option<u8>,
    /// With `slides_per_page`: lines for taking notes next to each slide.
    lines: bool,
    /// Only a chapter kept in a file: its file or label.
    chapter: Option<String>,
    /// Whether it has accessibility tags; true if left out.
    tagged: bool,
    /// No metadata, and none in the pictures: for a blind review.
    anonymous: Option<bool>,
    /// Whether the pages leave the authors out.
    hide_authors: Option<bool>,
    /// What viewers show as its properties; an empty value for none.
    metadata: GivenMetadata,
}

impl Default for PdfAsked {
    /// A PDF as the document says.
    fn default() -> Self {
        PdfAsked {
            standard: None,
            pages: String::new(),
            slides_per_page: None,
            lines: false,
            chapter: None,
            tagged: true,
            anonymous: None,
            hide_authors: None,
            metadata: GivenMetadata::default(),
        }
    }
}

impl PdfAsked {
    /// The choices it makes for a document that asks `kept` of its metadata.
    fn choices(self, kept: FileMetadata) -> Result<PdfChoices, Stop> {
        if self.anonymous == Some(true) && self.metadata != GivenMetadata::default() {
            return Err(refuse("An anonymous file has no metadata: give `anonymous` or `metadata`, not both."));
        }
        Ok(PdfChoices {
            standard: self.standard,
            tagged: self.tagged,
            pages: self.pages,
            chapter: self.chapter,
            metadata: Some(self.metadata.over(kept, self.anonymous)),
            hide_authors: self.hide_authors,
            solutions: None,
            values: None,
        })
    }
}

/// What a PDF is written with.
#[derive(Default)]
struct PdfPlan {
    /// What the dialog of the apps would give for the same export.
    choices: Box<PdfChoices>,
    /// What the document has that the standard refuses, a line for each: Typst says less of it.
    problems: Vec<String>,
}

/// Works out what is asked of a PDF of an open document or presentation.
fn plan(desk: &Desk, opened: &OpenedPlace, asked: PdfAsked) -> Result<PdfPlan, Stop> {
    let session = opened.session;
    if asked.chapter.is_some() && opened.kind == OpenedKind::Presentation {
        return Err(refuse("`chapter` is for documents."));
    }
    let kept = if opened.kind == OpenedKind::Presentation {
        desk.read_presentation(session, |open| open.presentation().meta.file.clone())?
    } else {
        desk.read_document(session, |open| open.document().meta.file.clone())?
    };
    let choices = Box::new(asked.choices(kept)?);
    let problems = match desk.call(Call::PdfCheck { session, choices: choices.clone() })? {
        Reply::PdfCheck { problems, .. } => problems,
        _ => Vec::new(),
    };
    let problems = problems.iter().take(20).map(|problem| format!("- {}", problem.message)).collect();
    Ok(PdfPlan { choices, problems })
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
    if asked.pdf.is_some() && format.ending() != Some("pdf") {
        return Err(refuse("`pdf` is for a PDF."));
    }
    let handout = handout(&asked)?;
    let to = access::resolve(caller, &asked.to)?;
    check_target(&to, format)?;
    if (asked.solutions.is_some() || asked.values.is_some()) && slides {
        return Err(refuse("`solutions` and `values` are for documents."));
    }
    let PdfPlan { mut choices, problems } =
        asked.pdf.map(|pdf| plan(desk, &opened, pdf)).transpose()?.unwrap_or_default();
    (choices.solutions, choices.values) = (asked.solutions, asked.values);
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
    let done = desk.call(call_of((format, handout), slides, session, path, choices));
    let reply = match done {
        // The places of what the standard refuses, which Typst does not give.
        Err(Stop::Refused(why)) if !problems.is_empty() => {
            return Err(refuse(format!("{why}\n{}", problems.join("\n"))));
        }
        done => done?,
    };
    let mut lines = vec![format!("Written: {shown_to}")];
    lines.extend(problems);
    if let Reply::Exported(problems) = reply {
        lines.extend(problems.iter().take(20).map(|problem| format!("- {}", problem.message)));
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// The handout that is asked for: a page for each slide, or several slides on each page of paper.
fn handout(asked: &Exporting) -> Result<SlidesPdf, Stop> {
    let (per_page, lines) = asked.pdf.as_ref().map_or((None, false), |pdf| (pdf.slides_per_page, pdf.lines));
    match per_page {
        None if lines => Err(refuse("`lines` needs `slides_per_page`.")),
        None => Ok(SlidesPdf::Handout),
        Some(_) if asked.format != Format::PdfHandout => Err(refuse("`slides_per_page` is for `pdf_handout`.")),
        Some(per_page) if Sheets::PER_PAGE.contains(&per_page) => Ok(SlidesPdf::Sheets(Sheets { per_page, lines })),
        Some(_) => Err(refuse("`slides_per_page` is 2, 4 or 6.")),
    }
}

/// The call that writes a format.
fn call_of(
    (format, handout): (Format, SlidesPdf),
    slides: bool,
    session: SessionId,
    path: String,
    choices: Box<PdfChoices>,
) -> Call {
    // An assistant cannot have LaTeX run on what a document holds: what was not typeset is told.
    let (solutions, values) = (choices.solutions, choices.values.clone());
    let written =
        |format, path| Call::Export { session, format, path, drawings: None, chapter_only: None, solutions, values };
    match format {
        Format::Pdf if slides => Call::SlidesExportPdf { session, path, of: SlidesPdf::Talk, choices },
        Format::PdfHandout => Call::SlidesExportPdf { session, path, of: handout, choices },
        Format::PdfNotes => Call::SlidesExportPdf { session, path, of: SlidesPdf::Notes, choices },
        Format::Png => written(ExportFormat::Png, path),
        Format::Svg => written(ExportFormat::Svg, path),
        Format::Pdf => Call::ExportPdf { session, path, choices },
        Format::Word => written(ExportFormat::Word, path),
        Format::Powerpoint => written(ExportFormat::PowerPoint, path),
        Format::Latex => written(ExportFormat::Latex, path),
        Format::TypstProject => written(ExportFormat::TypstProject, path),
        Format::Layouts => Call::LayoutsSave { session, path },
        Format::Pandoc => written(ExportFormat::Pandoc, path),
    }
}

/// Refuses a target that is not of the format: what is written must be what its name says,
/// so that a yes to "write notes.pdf" is not a script put where programs are looked for.
fn check_target(to: &Path, format: Format) -> Result<(), Stop> {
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
