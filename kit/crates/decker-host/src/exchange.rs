//! What goes in and out of an open document as files of other formats: a picture taken in, a PDF
//! or another format written, a file of another format read as a new document.

use crate::messages::{Call, DrawingsAsked, ExportFormat, OutlineEntry, Reply};
use decker_doc::{BlockKind, Part};
use decker_session::{Folder, PdfChoices, SourceForm};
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

/// Writes a document as PDF.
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
        Ok(()) => Reply::Done,
        Err(error) => Reply::Failed(decker_disk::not_saved(path, &error)),
    }
}

/// What keeps a document from being the PDF chosen, and the metadata it would be written with.
pub(crate) fn pdf_check(open: &decker_session::OpenDocument, choices: &PdfChoices) -> Reply {
    let document = open.document();
    let problems = decker_session::check_pdf(document, choices);
    let (editions, value_files) = (open.editions(), open.folder().value_files());
    let mut meta = document.meta.clone();
    // An edition or a file that is not there is said by the export itself.
    if let Ok(file) = open.for_file(choices.edition.as_deref(), choices.values.as_deref()) {
        meta.put_values(&file.values);
    }
    Reply::PdfCheck { problems, written: Box::new(choices.written(&meta)), editions, value_files }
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
    let Exported { format, path, drawings, .. } = asked;
    let (format, drawings, chapter) = (*format, *drawings, asked.chapter.as_deref());
    let companions = open.companions();
    let file = match open.for_file(asked.edition.as_deref(), asked.values.as_deref()) {
        Ok(file) => file,
        Err(why) => return Reply::Failed(why),
    };
    let numbered = file.with_numbers();
    let document = numbered.as_ref();
    if format == ExportFormat::Latex && drawings == DrawingsAsked::Ask {
        let waiting = decker_convert::latex::drawings_to_typeset(document, open.folder().path());
        if !waiting.is_empty() {
            return Reply::DrawingsNeedConsent(waiting);
        }
    }
    let done = match format {
        ExportFormat::TypstProject => {
            let files = open.files();
            let options = open.export_options(&file);
            decker_convert::typst_project::export(engine, &file.document, &files, &options, Path::new(path))
                .map(|(_, problems)| problems)
        }
        ExportFormat::Latex => {
            let notations = companions.notations.as_ref();
            let asked = decker_convert::latex::Asked { chapter, typeset_drawings: drawings == DrawingsAsked::Agreed };
            decker_convert::latex::export_for(document, notations, open.folder().path(), Path::new(path), asked)
                .map(|(written, _)| written.diagnostics)
        }
        ExportFormat::Word => {
            let notations = companions.notations.as_ref();
            decker_convert::docx::export(document, chapter, notations, open.folder().path(), Path::new(path))
        }
        ExportFormat::Pandoc => {
            let (notations, to) =
                (companions.notations.as_ref(), Path::new(path).join(decker_convert::pandoc::MAIN_FILE));
            decker_convert::pandoc::export(document, notations, open.folder().path(), &to)
                .map(|(written, _)| written.diagnostics)
        }
        ExportFormat::PowerPoint | ExportFormat::Svg | ExportFormat::Png => {
            return Reply::Failed("This format is only for presentations.".to_string())
        }
    };
    match done {
        Ok(mut problems) => {
            problems.extend(decker_session::parts_left_out(document));
            Reply::Exported(problems)
        }
        Err(error) => Reply::Failed(error.to_string()),
    }
}

/// A source of a document, as the Source panel shows it. The LaTeX is what [`export`] writes: the session
/// does not know the other formats, so it is written here.
pub(crate) fn source_view(open: &decker_session::OpenDocument, engine: &Engine, form: SourceForm) -> Reply {
    if form != SourceForm::Latex {
        return open.source_view(engine, form).map_or_else(Reply::Failed, Reply::SourceView);
    }
    let notations = open.companions().notations.as_ref();
    let (text, places) = decker_convert::latex::source_to_show(open.document(), notations, open.folder().path());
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
