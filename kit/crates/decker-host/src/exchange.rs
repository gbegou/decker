//! What goes in and out of an open document as files of other formats: a picture taken in, a PDF
//! or another format written, a file of another format read as a new document.

use crate::messages::{Call, DrawingsAsked, ExportFormat, OutlineEntry, Reply};
use decker_convert::{docx, latex, pandoc, typst_project};
use decker_doc::{BlockKind, Part, Printed, EVERYTHING};
use decker_session::{CopyOf, Folder, PdfChoices, SourceForm};
use decker_typeset::{computer_math_font, families_for_formulas, families_for_text, Engine, Files};
use std::collections::BTreeMap;
use std::path::Path;

/// Answers the calls about the pictures of a folder, the same for a document and a presentation: one
/// taken in from a file or from its bytes, and what a file says of itself.
pub(crate) fn about_picture(folder: &Folder, call: &Call) -> Reply {
    match call {
        Call::AddPicture { path, .. } => taken_in(folder.take_in_picture(Path::new(path))),
        Call::AddPictureData { name, data, .. } => picture_from(folder, name, data),
        Call::PictureSays { file, .. } => Reply::PictureSays(folder.picture_says(file).map(Box::new)),
        _ => Reply::Failed("This call is not about a picture.".to_string()),
    }
}

/// The answer once a file was taken in: its path in the folder.
pub(crate) fn taken_in(path: Result<String, decker_session::FolderError>) -> Reply {
    match path {
        Ok(inside) => Reply::Path(inside),
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// The fonts a document or a presentation in this folder can use.
pub(crate) fn fonts_of(engine: &Engine, folder: &Path) -> Reply {
    let files = Files::folder(folder);
    let math = families_for_formulas(engine, &files);
    Reply::Fonts { text: families_for_text(engine, &files), math: math.own, math_folder: math.folder }
}

/// Copies a font for formulas of this computer into the folder of a document (see [`Call::AddComputerFont`]).
pub(crate) fn font_taken_in(folder: &Folder, family: &str) -> Reply {
    match computer_math_font(family) {
        Some(file) => taken_in(folder.take_in_font(file)),
        None => Reply::Failed(format!("The font \"{family}\" is not on this computer.")),
    }
}

/// Writes a picture sent as bytes in base64 into a folder (see
/// [`Call::AddPictureData`]), and answers with its path as the folder's file names it.
fn picture_from(folder: &Folder, name: &str, data: &str) -> Reply {
    // `Engine` is a trait of the `base64` crate; `decode` comes from it.
    use base64::Engine as _;
    let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
        Ok(bytes) => bytes,
        Err(error) => return Reply::Failed(format!("Could not read the picture: {error}")),
    };
    taken_in(folder.take_in_bytes(name, &bytes))
}

/// The headings of a document.
pub(crate) fn outline(open: &decker_session::OpenDocument) -> Reply {
    let document = open.document();
    let chapters: BTreeMap<usize, usize> =
        document.chapters().into_iter().map(|chapter| (chapter.start, chapter.len())).collect();
    let files: BTreeMap<usize, &str> =
        document.chapter_files().iter().map(|chapter| (chapter.blocks.start, chapter.file)).collect();
    let headings = document.blocks().iter().enumerate().filter_map(|(rank, block)| match &block.kind {
        BlockKind::Heading(heading) => {
            let title = block.kind.text(&Part::Body).map(decker_text::Text::to_words_kept).unwrap_or_default();
            let length = chapters.get(&rank).copied().unwrap_or_default();
            let file = files.get(&rank).map(ToString::to_string);
            Some(OutlineEntry { block: block.id, level: heading.level, title, chapter: length > 0, length, file })
        }
        _ => None,
    });
    Reply::Outline(headings.collect())
}

/// Writes a document as PDF, and says what its edition leaves out.
pub(crate) fn export_pdf(
    open: &decker_session::OpenDocument,
    engine: &Engine,
    choices: &PdfChoices,
    path: &str,
) -> Reply {
    let pdf = match open.pdf(engine, choices) {
        Some(Ok(pdf)) => pdf,
        Some(Err(why)) => return Reply::Failed(why),
        None => return Reply::Failed("The document has no pages to export.".to_string()),
    };
    match std::fs::write(path, pdf) {
        Ok(()) => {
            let printed = open.for_file(choices.copied(), choices.chapter.as_deref());
            Reply::Exported(printed.map(|printed| printed.left_out().to_vec()).unwrap_or_default())
        }
        Err(error) => Reply::Failed(decker_disk::not_saved(path, &error)),
    }
}

/// What keeps a document from being the PDF chosen, and the metadata it would be written with.
pub(crate) fn pdf_check(open: &decker_session::OpenDocument, choices: &PdfChoices) -> Reply {
    // An edition or a file that is not there is said by the export itself.
    let printed = open.for_file(choices.copied(), None).unwrap_or_else(|_| Printed::of(open.document()));
    let problems = decker_session::check_pdf(&printed, choices);
    let (editions, value_files) = (open.editions(), open.folder().value_files());
    // `mut`: a copy of the title block, which is given the numbers of the values it names.
    let mut meta = open.document().meta.clone();
    meta.put_values(printed.values());
    let edition_names = decker_layout::words(&meta.language).editions.clone();
    Reply::PdfCheck { problems, written: Box::new(choices.written(&meta)), editions, value_files, edition_names }
}

/// What is asked of an export.
pub(crate) struct Exported {
    /// The format.
    pub format: ExportFormat,
    /// The file or the folder to write.
    pub path: String,
    /// The file of the only chapter to write, if one is.
    pub chapter: Option<String>,
    /// Whether the drawings in LaTeX's own words may be typeset.
    pub drawings: DrawingsAsked,
    /// The edition written, by its id; `None` for the one used by itself.
    pub edition: Option<String>,
    /// The file whose named values are written; `None` for that of the edition.
    pub values: Option<String>,
}

/// Writes a document in another format.
pub(crate) fn export(open: &decker_session::OpenDocument, engine: &Engine, asked: &Exported) -> Reply {
    let copied = CopyOf { edition: asked.edition.as_deref(), values: asked.values.as_deref() };
    let printed = match open.for_file(copied, asked.chapter.as_deref()) {
        Ok(printed) => printed,
        Err(why) => return Reply::Failed(why),
    };
    let (from, to) = (open.folder().path(), Path::new(&asked.path));
    if asked.format == ExportFormat::Latex && asked.drawings == DrawingsAsked::Ask {
        let waiting = latex::drawings_to_typeset(&printed, from);
        if !waiting.is_empty() {
            return Reply::DrawingsNeedConsent(waiting);
        }
    }
    let done = match asked.format {
        ExportFormat::TypstProject => {
            typst_project::export(engine, &printed, &open.files(), &open.export_options(&printed), to)
                .map(|(_, problems)| problems)
        }
        ExportFormat::Latex => {
            let is_agreed = asked.drawings == DrawingsAsked::Agreed;
            let drawings = if is_agreed { latex::Drawings::Typeset } else { latex::Drawings::Listed };
            latex::export_for(&printed, from, to, drawings).map(|(written, _)| written.diagnostics)
        }
        ExportFormat::Word => docx::export(&printed, from, to),
        ExportFormat::Pandoc => {
            pandoc::export(&printed, from, &to.join(pandoc::MAIN_FILE)).map(|(written, _)| written.diagnostics)
        }
        ExportFormat::PowerPoint | ExportFormat::Svg | ExportFormat::Png => {
            return Reply::Failed("This format is only for presentations.".to_string())
        }
    };
    match done {
        Ok(mut problems) => {
            problems.extend_from_slice(printed.left_out());
            Reply::Exported(problems)
        }
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// A source of a document, as the Source panel shows it. The LaTeX is what [`export`] writes: the session
/// does not know the other formats, so it is written here. `viewed` is the edition the window shows; without one the
/// source has everything, as the pages do.
pub(crate) fn source_view(
    open: &decker_session::OpenDocument,
    engine: &Engine,
    form: SourceForm,
    viewed: Option<&str>,
) -> Reply {
    if form != SourceForm::Latex {
        return open.source_view(engine, form, viewed).map_or_else(Reply::Failed, Reply::SourceView);
    }
    let printed = match open.for_file(CopyOf { edition: viewed.or(Some(EVERYTHING)), values: None }, None) {
        Ok(printed) => printed,
        Err(why) => return Reply::Failed(why),
    };
    let (text, places) = latex::source_to_show(&printed, open.folder().path());
    Reply::SourceView(open.view_of(text, places))
}

/// Reads a file of another format as a new document in the folder `path`; a
/// PowerPoint file as a new presentation there.
pub(crate) fn import(source: &str, path: &str) -> Reply {
    let format = decker_convert::SourceFormat::of(Path::new(source));
    if format.is_some_and(decker_convert::SourceFormat::is_presentation) {
        return match decker_convert::import_presentation(Path::new(source), Path::new(path), false) {
            Ok((_, problems)) => Reply::Imported(problems),
            Err(error) => Reply::Failed(error.to_string()),
        };
    }
    match decker_convert::import(Path::new(source), Path::new(path)) {
        Ok((_, problems)) => Reply::Imported(problems),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
