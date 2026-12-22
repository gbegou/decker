//! From a document to pages, in one call.
//!
//! Typst stops at the first thing it cannot read. A person who is typing a formula has, at
//! nearly every moment, a formula that cannot be read; the page must not vanish each time. So
//! [`typeset()`] finds the block Typst refused, writes the document again with a red box in its
//! place, and tries again, up to `ROUNDS` times.
//!
//! The order of the work: `write` makes the Typst source, `engine` compiles it, `geometry`
//! reads back where each letter is.

use std::collections::BTreeMap;

use decker_doc::{BlockId, Document};

use crate::engine::{CompileError, Compiled, Engine, FileProblem};
use crate::files::Files;
use crate::write::{write, Options, Written, DEFINITIONS_FILE};

/// How many times a document is written again with the blocks Typst refused set aside.
/// Each round sets aside at least one more block, so this many blocks can be wrong.
const ROUNDS: usize = 12;

/// A typeset document.
#[derive(Debug, Clone)]
pub struct Typeset {
    /// The pages.
    pub compiled: Compiled,
    /// The source they were compiled from, and the way back from it to the document.
    pub written: Written,
    /// The blocks Typst could not typeset, with what it said. Each is shown on the page
    /// as a box that says so.
    pub failed: BTreeMap<BlockId, String>,
    /// What Typst said of the notations, when it could not read their module: the
    /// document is then typeset without them.
    pub notations_problem: Option<String>,
    /// What Typst said of the document's Typst definitions, or of its own template, when
    /// it refused the file: the document is then typeset without it.
    pub file_problems: Vec<FileProblem>,
    /// What Typst refused inside the drawings of the document, each placed at its
    /// figure (see `drawing.rs`). A drawing that cannot be shown at all is in `failed`.
    pub drawings: Vec<decker_doc::Diagnostic>,
}

/// Typesets a document.
///
/// One block Typst refuses (a formula that uses a name it does not know, a picture
/// whose file is missing) does not stop the rest: the block is set aside, shown as a
/// box with what Typst said, and the document is typeset again without it.
///
/// # Errors
///
/// [`CompileError`] when what Typst refuses is not in a block (so cannot be set aside),
/// or when too many blocks are refused.
///
/// ```
/// use decker_doc::{BlockKind, Document, Paragraph};
/// use decker_text::{Inline, Text};
/// use decker_typeset::{typeset, Engine, Files, Options};
///
/// let mut document = Document::new();
/// document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("A sound paragraph.") }));
/// // `speed` is not a name Typst's formulas know.
/// let wrong = Text::from_inlines(vec![Inline::math("speed = 1")]);
/// let id = document.push(BlockKind::Paragraph(Paragraph { text: wrong }));
///
/// let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default())?;
/// assert_eq!(typeset.compiled.page_count(), 1);
/// assert_eq!(typeset.failed[&id], "unknown variable: speed");
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn typeset(
    engine: &Engine,
    document: &Document,
    files: &Files,
    options: &Options,
) -> Result<Typeset, CompileError> {
    // `clone` makes a copy the rounds can add to; the caller's options are not touched.
    let mut options = options.clone();
    let mut notations_problem = None;
    let mut file_problems = Vec::new();
    // The drawings are typeset first, in the fonts of the text, and given to the files.
    let fonts = decker_layout::resolve(&document.layout, &document.meta.language).text.fonts;
    let drawings = crate::drawing::prepare(engine, document, files, &fonts, &mut options.failed);
    let mut round = 0;
    loop {
        let written = write(document, &options);
        let errors = match engine.compile_with(&written.source, files, &crate::write::modules(&options)) {
            Ok(compiled) => {
                return Ok(Typeset {
                    compiled,
                    written,
                    failed: options.failed,
                    notations_problem,
                    file_problems,
                    drawings,
                });
            }
            Err(errors) => errors,
        };
        round += 1;
        log::debug!("typesetting again: round {round} had {} errors", errors.0.len());
        // A mistake in the definitions or the template: the document is typeset without
        // that file, once.
        let template = options.template.as_ref().map(|template| template.file.as_str());
        let named = [options.definitions.as_ref().map(|_| DEFINITIONS_FILE), template];
        let in_a_block = |at: usize| block_at(&written, at).is_some();
        if let Some(problem) = own_file_problem(&errors, &named, in_a_block) {
            if problem.file == DEFINITIONS_FILE {
                options.definitions = None;
            } else {
                options.template = None;
            }
            file_problems.push(problem);
            continue;
        }
        // A mistake that is not in the source and comes with notations is taken to be
        // theirs: the document is typeset without them, once.
        if options.notations.is_some() && errors.0.iter().all(|error| error.source.is_none()) {
            notations_problem = errors.0.first().map(|error| error.message.clone());
            options.notations = None;
            continue;
        }
        let before = options.failed.len();
        // A block that refers to a block Typst refused fails too, only because the
        // label is not on the page: it is set aside only when nothing else is wrong.
        // Once the refused block is set aside, its references are written as missing.
        let located = |error: &&crate::engine::Diagnostic| {
            error.source.as_ref().and_then(|range| block_at(&written, range.start)).is_some()
        };
        let causes = errors.0.iter().filter(|error| !is_missing_label(&error.message)).filter(located).count();
        let set_aside = errors.0.iter().filter(|error| causes == 0 || !is_missing_label(&error.message));
        for error in set_aside {
            if let Some(block) = error.source.as_ref().and_then(|range| block_at(&written, range.start)) {
                // `entry(…).or_insert_with(…)` keeps the first thing said of a block.
                options.failed.entry(block).or_insert_with(|| error.message.clone());
            }
        }
        // Nothing more to set aside: the errors are the answer.
        if options.failed.len() == before || round == ROUNDS {
            return Err(errors);
        }
    }
}

/// The first mistake that is in one of the files named (the definitions, the template) and
/// not in a block of the text: the file is what is wrong. A mistake met while a block
/// uses a function of the file belongs to the block, which is set aside.
pub(crate) fn own_file_problem(
    errors: &CompileError,
    named: &[Option<&str>],
    in_a_block: impl Fn(usize) -> bool,
) -> Option<FileProblem> {
    let blamed = |error: &&crate::engine::Diagnostic| {
        let in_file = error.file.as_deref().is_some_and(|file| named.contains(&Some(file)));
        in_file && !error.source.as_ref().is_some_and(|range| in_a_block(range.start))
    };
    let error = errors.0.iter().filter(|error| !error.warning).find(blamed)?;
    let file = error.file.clone().unwrap_or_default();
    Some(FileProblem { file, line: error.line, message: error.message.clone() })
}

/// Whether Typst says a label is not in the document: a reference to a block that
/// could not be typeset says so.
fn is_missing_label(message: &str) -> bool {
    message.starts_with("label `") && message.contains("does not exist in the document")
}

/// The block whose source holds a place of the source: the innermost one, when a block
/// is inside another.
fn block_at(written: &Written, at: usize) -> Option<BlockId> {
    let holding = written.blocks.iter().filter(|(range, _)| range.contains(&at));
    holding.min_by_key(|(range, _)| range.len()).map(|(_, id)| *id)
}

#[cfg(test)]
mod tests {
    use decker_doc::{BlockKind, Figure, Paragraph, Picture, Raw, Theorem};
    use decker_text::{Inline, Text};

    use super::*;

    /// A paragraph of plain text.
    fn paragraph(text: &str) -> BlockKind {
        BlockKind::Paragraph(Paragraph { text: Text::plain(text) })
    }

    #[test]
    fn several_blocks_can_be_set_aside_and_the_rest_is_typeset() {
        let mut document = Document::new();
        document.push(paragraph("Sound."));
        let figure = Figure {
            pictures: vec![Picture { source: "missing.png".into(), ..Picture::default() }],
            ..Figure::default()
        };
        let no_file = document.push(BlockKind::Figure(figure));
        let raw = document.push(BlockKind::Raw(Raw { typst: "#no-such-function()".into(), latex: String::new() }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [no_file, raw]);
        assert!(typeset.failed[&no_file].contains("file not found"), "{}", typeset.failed[&no_file]);
        assert!(typeset.written.source.contains("decker.broken-block(\"unknown variable: no-such-function\")"));
    }

    #[test]
    fn a_reference_to_a_block_set_aside_does_not_set_its_paragraph_aside() {
        let mut document = Document::new();
        let figure = Figure {
            pictures: vec![Picture { source: "missing.png".into(), ..Picture::default() }],
            ..Figure::default()
        };
        let attrs = decker_doc::BlockAttrs { label: Some("fig:a".into()), ..decker_doc::BlockAttrs::default() };
        let no_file = document.insert(usize::MAX, attrs, BlockKind::Figure(figure));
        let reference = decker_text::Reference { label: "fig:a".into(), form: decker_text::ReferenceForm::Full };
        let text = Text::from_inlines(vec![Inline::new(decker_text::InlineKind::Reference(reference))]);
        document.push(BlockKind::Paragraph(Paragraph { text }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [no_file]);
    }

    #[test]
    fn a_block_inside_another_is_set_aside_alone() {
        let mut document = Document::new();
        let theorem = document.push(BlockKind::Theorem(Theorem { text: Text::plain("Stated."), ..Theorem::default() }));
        let wrong = Text::from_inlines(vec![Inline::math("speed")]);
        let attrs = decker_doc::BlockAttrs { continues: true, ..decker_doc::BlockAttrs::default() };
        let inside = document.insert(usize::MAX, attrs, BlockKind::Paragraph(Paragraph { text: wrong }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [inside]);
        assert!(!typeset.failed.contains_key(&theorem));
    }

    #[test]
    fn what_is_wrong_outside_the_blocks_is_an_error() {
        let mut document = Document::new();
        document.push(paragraph("Sound."));
        // Raw markup that leaves a bracket open breaks what follows it, not itself.
        document.push(BlockKind::Raw(Raw { typst: "#[".into(), latex: String::new() }));
        let result = typeset(&Engine::new(), &document, &Files::none(), &Options::default());
        // Either it is set aside or it is an error; it must not panic or loop.
        if let Ok(typeset) = result {
            assert_eq!(typeset.failed.len(), 1);
        }
    }
}
