//! What goes in and out of an open document as files of other formats: a picture taken in, a PDF
//! or another format written, a file of another format read as a new document.

use crate::messages::{ExportFormat, OutlineEntry, Reply};
use decker_doc::{BlockKind, Part};
use decker_session::{Folder, PdfChoices, SourceForm};
use decker_typeset::Engine;
use std::collections::BTreeMap;
use std::path::Path;
// For the links of the documentation only.
#[cfg(doc)]
use crate::messages::Call;

/// Writes a picture sent as bytes in base64 into a folder (see
/// [`Call::AddPictureData`]), and answers with its path as the folder's file names it.
pub(crate) fn picture_from(folder: &Folder, name: &str, data: &str) -> Reply {
    // `Engine` is a trait of the `base64` crate; `decode` comes from it.
    use base64::Engine as _;
    let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
        Ok(bytes) => bytes,
        Err(error) => return Reply::Failed(format!("Could not read the picture: {error}")),
    };
    match folder.take_in_bytes(name, &bytes) {
        Ok(inside) => Reply::Path(inside),
        Err(error) => Reply::Failed(error.to_string()),
    }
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
            let title = block.kind.text(&Part::Body).map(decker_text::Text::to_plain).unwrap_or_default();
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
    Reply::PdfCheck { problems, written: Box::new(choices.written(&document.meta)) }
}

/// Writes a document in another format. `chapter` is the file of the chapter whose window asks, if one
/// does.
pub(crate) fn export(
    open: &decker_session::OpenDocument,
    engine: &Engine,
    format: ExportFormat,
    path: &str,
    chapter: Option<&str>,
) -> Reply {
    let (document, companions) = (open.document(), open.companions());
    let done = match format {
        ExportFormat::TypstProject => {
            let files = companions.files(open.folder());
            let options = companions.options(&document.meta.language);
            decker_convert::typst_project::export(engine, document, &files, &options, Path::new(path))
                .map(|(_, problems)| problems)
        }
        ExportFormat::Latex => {
            let notations = companions.notations.as_ref();
            decker_convert::latex::export_for(document, notations, open.folder().path(), Path::new(path), chapter)
                .map(|(written, _)| written.diagnostics)
        }
        ExportFormat::Word => {
            let notations = companions.notations.as_ref();
            decker_convert::docx::export(document, notations, open.folder().path(), Path::new(path))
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
        Ok(problems) => Reply::Exported(problems),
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
        return match decker_convert::import_presentation(Path::new(source), Path::new(path)) {
            Ok((_, problems)) => Reply::Imported(problems),
            Err(error) => Reply::Failed(error.to_string()),
        };
    }
    match decker_convert::import(Path::new(source), Path::new(path)) {
        Ok((_, problems)) => Reply::Imported(problems),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
