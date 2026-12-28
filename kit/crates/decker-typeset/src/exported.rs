//! The source that is exported: written for a person to read, and sure to give decker's pages.
//!
//! An export is written another way than what decker typesets ([`write_readable`]). Rather than
//! trust the two ways to agree on every document there can be, the source is typeset and its
//! pages compared with decker's. If one differs, what decker typesets is exported instead: it
//! reads worse, and it is right.
//!
//! The chapters a document keeps in files are exported in files too (`included.rs`), on the same condition.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use decker_doc::{BlockId, Document};
use decker_slides::Presentation;

use crate::write::{modules, write_readable, write_readable_placed, WrittenText};
use crate::{included, slides, CompileError, Compiled, Engine, FileProblem, Files, Options, DEFINITIONS_FILE};

/// What is exported of a document or a presentation.
#[derive(Debug, Clone)]
pub struct Exported {
    /// The Typst source.
    pub source: String,
    /// Whether it is the one for a person to read; `false` when its pages were not decker's.
    pub readable: bool,
    /// Whether Typst refused the notations: the source does not use them.
    pub without_notations: bool,
    /// The person's own Typst files that Typst refused: the source does not use them.
    pub file_problems: Vec<FileProblem>,
    /// The fonts of this computer the source names: the pages are the same only where they are
    /// installed.
    pub borrowed: Vec<String>,
    /// The chapters kept in files of their own, which the source includes: the name of each file and
    /// its text.
    pub chapters: Vec<(String, String)>,
    /// Whether chapters that have a file of their own in the document are in the source all the same:
    /// in files, their pages were not decker's.
    pub in_one_file: bool,
}

/// Typesets a document and gives the source to export. What it reads of the folder is then in
/// [`Files::used`].
///
/// # Errors
///
/// As [`crate::typeset()`].
///
/// ```
/// use decker_doc::{BlockKind, Document, Paragraph};
/// use decker_text::Text;
/// use decker_typeset::{typeset_for_export, Engine, Files, Options};
///
/// let mut document = Document::new();
/// document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
/// let exported = typeset_for_export(&Engine::new(), &document, &Files::none(), &Options::default())?;
/// assert!(exported.readable);
/// assert_eq!(exported.source.trim_end().lines().last(), Some("Deep water."));
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn typeset_for_export(
    engine: &Engine,
    document: &Document,
    files: &Files,
    options: &Options,
) -> Result<Exported, CompileError> {
    let spoken = document.with_section_languages();
    let document = spoken.as_ref();
    let done = crate::typeset(engine, document, files, options)?;
    let mut options = options.clone();
    options.failed.clone_from(&done.failed);
    settle(&mut options, &done.written.texts, done.notations_problem.is_some(), &done.file_problems);
    options.scripts = engine.letters_of_others(&done.compiled);
    let chapters = document.exported_chapters(&included::own_names(&options));
    // The ways to write it, the best to read first. A rule or a path of the person's may only hold
    // in one file, and naming the fonts of rare letters can change how a line is cut.
    let mut ways = vec![(true, true), (false, true), (true, false), (false, false)];
    ways.retain(|(in_files, _)| !in_files || !chapters.is_empty());
    ways.retain(|(_, named)| *named || !options.scripts.is_empty());
    let named = std::mem::take(&mut options.scripts);
    let found = ways.into_iter().find_map(|(in_files, with_fonts)| {
        let scripts = if with_fonts { named.clone() } else { BTreeMap::new() };
        let options = Options { scripts, ..options.clone() };
        let (source, files_of) = if in_files {
            included::cut(document, &options, &chapters)
        } else {
            (write_readable(document, &options), Vec::new())
        };
        let same = same_pages(engine, (&source, &files_of), files, &options, &done.compiled);
        same.then(|| (source, files_of, of_the_computer(engine, options.scripts)))
    });
    let readable = found.is_some();
    let (source, chapters_written, borrowed) = found.unwrap_or_else(|| (done.written.source, Vec::new(), Vec::new()));
    Ok(Exported {
        source,
        in_one_file: chapters_written.is_empty() && !chapters.is_empty(),
        chapters: chapters_written,
        readable,
        without_notations: done.notations_problem.is_some(),
        file_problems: done.file_problems,
        borrowed,
    })
}

/// Typesets a presentation and gives the source to export, as [`typeset_for_export`] does a
/// document.
///
/// # Errors
///
/// As [`slides::typeset()`].
pub fn slides_for_export(
    engine: &Engine,
    presentation: &Presentation,
    files: &Files,
    options: &slides::Options,
) -> Result<Exported, CompileError> {
    let done = slides::typeset(engine, presentation, files, options)?;
    let mut options = options.clone();
    settle_slides(&mut options, &done);
    options.texts.scripts = engine.letters_of_others(&done.compiled);
    let mut source = slides::write_readable(presentation, &options);
    let mut readable = same_pages(engine, (&source, &[]), files, &options.texts, &done.compiled);
    if !readable && !options.texts.scripts.is_empty() {
        // Naming the fonts can change how a line is cut: a source without them still reads better.
        options.texts.scripts.clear();
        source = slides::write_readable(presentation, &options);
        readable = same_pages(engine, (&source, &[]), files, &options.texts, &done.compiled);
    }
    Ok(Exported {
        source: if readable { source } else { done.written.source },
        readable,
        without_notations: done.notations_problem.is_some(),
        file_problems: done.file_problems,
        borrowed: if readable { of_the_computer(engine, options.texts.scripts) } else { Vec::new() },
        chapters: Vec::new(),
        in_one_file: false,
    })
}

/// The source an export of this document would hold, and the place of each block in it, in bytes:
/// what a window shows beside the pages. `done` is the document as it was typeset last, which
/// says what must be set aside; nothing is typeset here, so this takes a moment only. An export
/// also compares the pages, and in rare cases writes another source ([`Exported::readable`]).
pub fn source_to_show(
    engine: &Engine,
    done: &crate::Typeset,
    document: &Document,
    options: &Options,
) -> (String, Vec<(BlockId, Range<usize>)>) {
    let mut options = options.clone();
    options.failed.clone_from(&done.failed);
    settle(&mut options, &done.written.texts, done.notations_problem.is_some(), &done.file_problems);
    options.scripts = engine.letters_of_others(&done.compiled);
    write_readable_placed(&document.with_section_languages(), &options)
}

/// The source an export of this presentation would hold, as [`source_to_show`] gives that of a
/// document.
pub fn slides_source_to_show(
    engine: &Engine,
    done: &slides::Typeset,
    presentation: &Presentation,
    options: &slides::Options,
) -> (String, Vec<slides::SlidePlace>) {
    let mut options = options.clone();
    settle_slides(&mut options, done);
    options.texts.scripts = engine.letters_of_others(&done.compiled);
    slides::write_readable_placed(presentation, &options)
}

/// Puts in the options what had to be set aside for the presentation to be typeset.
fn settle_slides(options: &mut slides::Options, done: &slides::Typeset) {
    options.failed.clone_from(&done.failed);
    options.leadings.clone_from(&done.leadings);
    options.without_preamble |= done.preamble_problem.is_some();
    let wrong = done.written.texts.iter().flat_map(|text| &text.wrong);
    options.texts.refused.extend(wrong.map(|wrong| (wrong.source.trim().to_string(), wrong.message.clone())));
    settle(&mut options.texts, &[], done.notations_problem.is_some(), &done.file_problems);
}

/// The fonts named that are of this computer, and not of decker.
fn of_the_computer(engine: &Engine, named: BTreeMap<String, BTreeSet<char>>) -> Vec<String> {
    named.into_keys().filter(|family| engine.is_borrowed(family)).collect()
}

/// Puts in the options what had to be set aside for the document to be typeset.
fn settle(options: &mut Options, texts: &[WrittenText], without_notations: bool, problems: &[FileProblem]) {
    let wrong = texts.iter().flat_map(|text| &text.wrong);
    options.refused.extend(wrong.map(|wrong| (wrong.source.trim().to_string(), wrong.message.clone())));
    if without_notations {
        options.notations = None;
    }
    for problem in problems {
        if problem.file == DEFINITIONS_FILE {
            options.definitions = None;
        } else {
            options.template = None;
        }
    }
}

/// Whether a source gives the pages wanted, as they are seen, with the files of its chapters.
fn same_pages(
    engine: &Engine,
    (source, chapters): (&str, &[(String, String)]),
    files: &Files,
    options: &Options,
    wanted: &Compiled,
) -> bool {
    let mut beside = modules(options);
    beside.extend(chapters.iter().map(|(name, text)| (name.as_str(), text.as_str())));
    let compiled = match engine.compile_after(source, files, &beside, None) {
        Ok(compiled) => compiled,
        Err(errors) => {
            log::warn!("Typst refuses the readable source, decker's own is exported: {errors}");
            return false;
        }
    };
    let difference = compiled.first_difference(wanted);
    if let Some(page) = difference {
        log::warn!("page {} of the readable source is not the same, decker's own is exported", page + 1);
    }
    difference.is_none()
}
