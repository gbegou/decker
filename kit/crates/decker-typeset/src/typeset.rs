//! From a document to pages, in one call.
//!
//! Typst stops at the first thing it cannot read. A person who is typing a formula has, at
//! nearly every moment, a formula that cannot be read; the page must not vanish each time. So
//! [`typeset()`] finds the block Typst refused, writes the document again with a red box in its
//! place, and tries again, up to `ROUNDS` times.
//!
//! The order of the work: `write` makes the Typst source, `engine` compiles it, `geometry`
//! reads back where each letter is.

use std::borrow::Cow;
use std::collections::BTreeMap;

use decker_doc::{BlockId, Document};

use crate::engine::{CompileError, Compiled, Engine, FileProblem, Origin};
use crate::files::Files;
use crate::parts::{can_be_cut, Apart, Cutting, Early};
use crate::said::{missing_value, said_in, typed_in};
use crate::source::Placed;
use crate::write::{write, ByParts, Held, Options, Written, DEFINITIONS_FILE};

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
    /// Whether the numbers printed are those given ([`Options::held`]), not those Typst counts:
    /// nothing links to what they name.
    pub held: bool,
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
/// document.push(BlockKind::Paragraph(Paragraph { text: wrong }));
/// let raw = decker_doc::Raw { typst: "#speed".into(), ..decker_doc::Raw::default() };
/// let id = document.push(BlockKind::Raw(raw));
///
/// let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default())?;
/// assert_eq!(typeset.compiled.page_count(), 1);
/// // The formula alone is shown as its source; the raw block is replaced by a box.
/// assert_eq!(typeset.written.texts[1].wrong[0].message, "unknown variable: speed");
/// assert_eq!(typeset.failed[&id], "unknown variable: speed");
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn typeset(
    engine: &Engine,
    document: &Document,
    files: &Files,
    options: &Options,
) -> Result<Typeset, CompileError> {
    typeset_after(engine, document, files, options, None)
}

/// Typesets a document as [`typeset()`] does, starting from its pages of a moment ago, which
/// makes it much quicker (see [`Engine::compile_after`]).
///
/// # Errors
///
/// As [`typeset()`].
pub fn typeset_after(
    engine: &Engine,
    document: &Document,
    files: &Files,
    options: &Options,
    before: Option<&Typeset>,
) -> Result<Typeset, CompileError> {
    typeset_showing(engine, document, files, options, before, None)
}

/// Takes the notations away when a mistake is not in the source and comes with them: it is taken to be theirs, and
/// the document is typeset without them, once. Gives whether it did.
fn without_notations(errors: &CompileError, options: &mut Options) -> bool {
    let theirs = options.notations.is_some() && errors.0.iter().all(|error| error.source.is_none());
    if theirs {
        options.notations = None;
    }
    theirs
}

/// Typesets a document as [`typeset_after()`] does. `early` is called at most once, when chapters
/// are typeset apart ([`ByParts`]) and what was edited changes others: with pages where what was
/// edited is right, while the numbers in the others are still those of before.
///
/// # Errors
///
/// As [`typeset()`].
pub fn typeset_showing(
    engine: &Engine,
    document: &Document,
    files: &Files,
    options: &Options,
    before: Option<&Typeset>,
    early: Option<&(dyn Fn(Typeset) + Sync)>,
) -> Result<Typeset, CompileError> {
    let spoken = document.with_section_languages();
    let document = spoken.as_ref();
    // `clone` makes a copy the rounds can add to; the caller's options are not touched.
    let mut options = options.clone();
    let (mut notations_problem, mut file_problems) = (None, Vec::new());
    // The drawings are typeset first, in the fonts of the text, and given to the files.
    let fonts = decker_layout::resolve(&document.layout, &document.meta.language).text.fonts;
    let drawings = crate::drawing::prepare(engine, document, files, &fonts, &mut options.failed);
    let held = options.held.take();
    let mut way = Way::new(document, before);
    let mut round = 0;
    loop {
        let (written, parted) = source_of(document, &mut options, held.as_ref(), &way);
        let modules = crate::write::modules(&options);
        let done = |compiled| Typeset {
            compiled,
            written: written.clone(),
            failed: options.failed.clone(),
            notations_problem: notations_problem.clone(),
            file_problems: file_problems.clone(),
            drawings: drawings.clone(),
            held: options.held.is_some(),
        };
        let show = |compiled| early.map_or((), |early| early(done(compiled)));
        let show = early.map(|_| &show as Early<'_>);
        let hold = held.as_ref().is_some_and(|held| !held.is_update());
        let cut = parted.then(|| Parted { shortest: shortest(&options, &written), hold, early: show });
        let (compiled, parted) = way.compile(engine, &written, files, &modules, cut);
        let errors = match compiled {
            Ok(compiled) => return Ok(done(from_the_chapter(compiled, &options))),
            Err(errors) => errors,
        };
        if errors.is_to_wait() {
            return Err(errors);
        }
        round += 1;
        log::debug!("typesetting again: round {round} had {} errors", errors.0.len());
        if let Some(problem) = without_wrong_file(&errors, &written, &mut options) {
            file_problems.push(problem);
            continue;
        }
        if round < ROUNDS && set_aside_unplaced(engine, document, files, &written, before, &errors, &mut options) {
            continue;
        }
        if without_notations(&errors, &mut options) {
            notations_problem = errors.0.first().map(|error| error.message.clone());
            continue;
        }
        let known = options.failed.len() + options.refused.len();
        set_aside(&errors, document, &written, &mut options);
        let stuck = options.failed.len() + options.refused.len() == known || round >= ROUNDS;
        if stuck && parted {
            // It may be that only a part of the document is wrong without the rest.
            way.whole = true;
            continue;
        }
        if stuck && has_no_page_for_it(&mut options) {
            continue;
        }
        // Nothing more to set aside: the errors are the answer.
        if stuck {
            return Err(errors);
        }
    }
}

/// Sets aside the blocks whose mistake Typst gives no place for: a damaged picture (`damaged.rs`), or
/// what a package refuses (`blame.rs`). Gives whether there was one.
fn set_aside_unplaced(
    engine: &Engine,
    document: &Document,
    files: &Files,
    written: &Written,
    before: Option<&Typeset>,
    errors: &CompileError,
    options: &mut Options,
) -> bool {
    if crate::damaged::set_aside(engine, files, errors, pictures(document, written), &mut options.failed) {
        return true;
    }
    let is_typst = |id| document.block(id).is_some_and(|block| matches!(block.kind, decker_doc::BlockKind::Raw(_)));
    let suspects =
        crate::blame::suspects(written.blocks.iter().cloned(), before.map(|before| &before.failed), is_typst);
    let mut failed = std::mem::take(&mut options.failed);
    let compile = |failed: &BTreeMap<BlockId, String>| {
        let options = Options { failed: failed.clone(), ..options.clone() };
        let source = write(document, &options).source;
        let from = before.map(|before| &before.compiled);
        engine.compile_after(&source, files, &crate::write::modules(&options), from).err()
    };
    let found = crate::blame::set_aside(errors, &suspects, &mut failed, compile);
    options.failed = failed;
    found
}

/// The pages of a chapter alone from where it starts: what the document's own template prints before is
/// of the whole.
fn from_the_chapter(mut compiled: Compiled, options: &Options) -> Compiled {
    if options.alone.is_some() && options.template.is_some() {
        compiled.drop_pages_before(crate::write::STARTS_HERE);
    }
    compiled
}

/// Leaves out the document's own template from a chapter alone that could not be typeset: one that puts
/// the text in a box has no page for it to start on. Says whether there was one.
fn has_no_page_for_it(options: &mut Options) -> bool {
    options.alone.is_some() && options.template.take().is_some()
}

/// The source of a document, and whether it is to be typeset by parts. By parts, it is Typst that
/// counts, and numbers that wait are those of the parts left alone; otherwise `held` is written.
fn source_of(document: &Document, options: &mut Options, held: Option<&Held>, way: &Way) -> (Written, bool) {
    options.held = None;
    let written = write(document, options);
    if !way.whole && by_parts(document, options, held.is_some(), &written, way.from) {
        return (written, true);
    }
    if held.is_none() {
        return (written, false);
    }
    options.held = held.cloned();
    (write(document, options), false)
}

/// After a mistake in the definitions or the template, takes the file out of the options: the
/// document is typeset without it, once. Gives what is wrong with it.
fn without_wrong_file(errors: &CompileError, written: &Written, options: &mut Options) -> Option<FileProblem> {
    let template = options.template.as_ref().map(|template| template.file.as_str());
    let named = [options.definitions.as_ref().map(|_| DEFINITIONS_FILE), template];
    let problem = own_file_problem(errors, &named, |at| block_at(written, at).is_some())?;
    if problem.file == DEFINITIONS_FILE {
        options.definitions = None;
    } else {
        options.template = None;
    }
    Some(problem)
}

/// How a document is typeset, by parts or as one source, from one round to the next.
struct Way<'a> {
    /// As one source only: once refused by parts, until the document is opened again.
    whole: bool,
    /// Whether each chapter starts on a page on the right.
    odd: bool,
    /// Whose numbers start again in each chapter.
    apart: Apart,
    /// The pages of a moment ago.
    from: Option<&'a Compiled>,
}

/// How a source is typeset by parts.
struct Parted<'a> {
    /// The least length of a part, in bytes.
    shortest: usize,
    /// Whether the numbers wait to be updated.
    hold: bool,
    /// What is given the pages early.
    early: Option<Early<'a>>,
}

impl<'a> Way<'a> {
    /// The way of a document, from that of its pages of a moment ago.
    fn new(document: &Document, before: Option<&'a Typeset>) -> Self {
        let from = before.map(|before| &before.compiled);
        let whole = from.is_some_and(|from| matches!(from.origin, Origin::Whole { only: true, .. }));
        Self { whole, odd: chapters_on_the_right(document), apart: Apart::of(document), from }
    }

    /// Typesets the source, by parts when `parted` says how and when that can be done, else as one.
    /// Also says whether it was by parts.
    fn compile(
        &mut self,
        engine: &Engine,
        written: &Written,
        files: &Files,
        modules: &[(&str, &str)],
        parted: Option<Parted<'_>>,
    ) -> (Result<Compiled, CompileError>, bool) {
        if let Some(Parted { shortest, hold, early }) = parted {
            let cutting = Cutting { odd: self.odd, shortest, hold, apart: self.apart };
            if let Some(done) = engine.compile_by_parts(written, files, modules, cutting, self.from, early) {
                return (done, true);
            }
            self.whole = true;
        }
        let mut compiled = engine.compile_after(&written.source, files, modules, self.from);
        if let Ok(Compiled { origin: Origin::Whole { only, .. }, .. }) = &mut compiled {
            *only = self.whole;
        }
        (compiled, false)
    }
}

/// The length of the source from which a document is typeset by parts, in bytes: that of some 20
/// pages. A shorter one gains nothing that can be felt (`docs/dev/speed.md` has the times).
const LONG: usize = 50_000;

/// How many parts a very long document has, at most: each has a table of its own to make at every
/// key, and takes memory.
const PARTS: usize = 12;

/// The least length of the source of a part, in bytes: that of some 6 pages. Longer parts make a
/// letter slower to settle.
const PART: usize = 15_000;

/// Whether to typeset a document by parts. `from` is what it was a moment ago: a document that
/// grows or shrinks about the limit does not change ways at every key. When its numbers wait
/// (`held`), it is by parts whatever its length: it is how the other chapters keep theirs.
fn by_parts(document: &Document, options: &Options, held: bool, written: &Written, from: Option<&Compiled>) -> bool {
    let long = || {
        let already = from.is_some_and(Compiled::is_by_parts);
        written.source.len() > if already { LONG / 4 * 3 } else { LONG }
    };
    let wanted = match options.by_parts {
        ByParts::Never => false,
        ByParts::WhenLong => held || long(),
        ByParts::Always => true,
    };
    wanted && options.alone.is_none() && !written.chapters.is_empty() && can_be_cut(document, options)
}

/// The least length of a part of a source. For the tests, and in a document that is by parts
/// though it is short, each chapter is a part.
fn shortest(options: &Options, written: &Written) -> usize {
    if options.by_parts == ByParts::Always || written.source.len() < LONG / 4 * 3 {
        0
    } else {
        PART.max(written.source.len() / PARTS)
    }
}

/// Whether the chapters of a document start on a page on the right.
fn chapters_on_the_right(document: &Document) -> bool {
    let layout = decker_layout::resolve(&document.layout, &document.meta.language);
    layout.headings.chapters && layout.page.two_sided
}

/// The pictures the figures of the document show, each with its block.
fn pictures<'a>(document: &'a Document, written: &'a Written) -> impl Iterator<Item = (BlockId, &'a str)> {
    let figures = written.blocks.iter().filter_map(|(_, id)| match &document.block(*id)?.kind {
        decker_doc::BlockKind::Figure(figure) => Some((*id, figure)),
        _ => None,
    });
    // `flat_map` runs over the pictures of every figure as one list.
    figures.flat_map(|(id, figure)| figure.pictures.iter().map(move |one| (id, one.source.as_str())))
}

/// Notes in the options what Typst refused, each at its place: a formula alone, else the
/// block around it.
pub(crate) fn set_aside(errors: &CompileError, document: &Document, written: &Written, options: &mut Options) {
    // A block that refers to a block Typst refused fails too, only because the
    // label is not on the page: it is set aside only when nothing else is wrong.
    // Once the refused block is set aside, its references are written as missing.
    let located = |error: &&crate::engine::Diagnostic| {
        error.source.as_ref().and_then(|range| block_at(written, range.start)).is_some()
    };
    let causes = errors.0.iter().filter(|error| !is_missing_label(&error.message)).filter(located).count();
    for error in errors.0.iter().filter(|error| causes == 0 || !is_missing_label(&error.message)) {
        let Some(at) = error.source.as_ref().map(|range| range.start) else { continue };
        if let Some(formula) = formula_at(&written.source, &written.placed, at) {
            let values =
                block_at(written, at).map_or(Cow::Borrowed(&*options.values), |block| options.values_in(block));
            let message =
                missing_value(error, &formula, &values).unwrap_or_else(|| said_in(error, &written.source, &formula));
            options.refused.entry(formula).or_insert(message);
        } else if let Some(block) = block_at(written, at) {
            // `entry(…).or_insert_with(…)` keeps the first thing said of a block.
            let typed = typed_in(document, block);
            let message = missing_value(error, typed, &options.values_in(block));
            let said = || message.unwrap_or_else(|| said_in(error, &written.source, typed));
            options.failed.entry(block).or_insert_with(said);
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

/// The source of the formula, inside a text, that holds a place of the Typst source: a
/// formula being typed is set aside alone, and the paragraph around it stays readable.
pub(crate) fn formula_at(source: &str, placed: &[Placed], at: usize) -> Option<String> {
    let holding = placed.iter().filter(|one| one.atom && one.source.contains(&at));
    // The innermost: a formula of a note is inside the atom of the note.
    let atom = holding.min_by_key(|one| one.source.len())?;
    let formula = source.get(atom.source.clone())?.strip_prefix('$')?.strip_suffix('$')?;
    Some(crate::write::formula_as_typed(formula.trim()))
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

    /// A PNG of one pixel, whose data is cut short: its size can be read, not its colors.
    const CUT_SHORT: &[u8] =
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\x0dIDATx";

    #[test]
    fn a_damaged_picture_is_set_aside_alone() {
        let damaged: [(&str, &[u8]); 7] = [
            ("junk.png", b"no picture at all"),
            ("cut.png", CUT_SHORT),
            ("empty.png", b""),
            ("junk.svg", b"<svg"),
            ("junk.pdf", b"%PDF-1.7 and nothing"),
            ("cut.jpg", b"\xff\xd8\xff\xe0\0\x10JFIF"),
            ("notes.txt", b"words"),
        ];
        let noted = Options { notations: Some("#let c = $c$".to_string()), ..Options::default() };
        for (name, content) in damaged {
            let mut document = Document::new();
            document.push(paragraph("Before."));
            let figure =
                Figure { pictures: vec![Picture { source: name.into(), ..Picture::default() }], ..Figure::default() };
            let id = document.push(BlockKind::Figure(figure));
            document.push(paragraph("After."));
            let files = Files::none().with(name, content.to_vec());
            let done = typeset(&Engine::new(), &document, &files, &noted);
            let done = done.unwrap_or_else(|error| panic!("{name}: {error}"));
            let said = done.failed.get(&id).unwrap_or_else(|| panic!("{name} is taken for sound"));
            assert!(said.contains(name), "{said}");
            // Neither the notations nor another file is blamed for it.
            assert_eq!((done.notations_problem, done.file_problems.len()), (None, 0), "{name}");
        }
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
        let raw = document.push(BlockKind::Raw(Raw { typst: "#no-such-function()".into(), ..Raw::default() }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [no_file, raw]);
        assert!(typeset.failed[&no_file].contains("file not found"), "{}", typeset.failed[&no_file]);
        assert!(typeset.written.source.contains("decker.broken-block(\"Unknown variable: no-such-function.\")"));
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
        let reference = decker_text::Reference::to("fig:a", decker_text::ReferenceForm::Auto);
        let text = Text::from_inlines(vec![Inline::new(decker_text::InlineKind::Reference(reference))]);
        document.push(BlockKind::Paragraph(Paragraph { text }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [no_file]);
    }

    #[test]
    fn a_year_cut_short_beside_a_word_with_an_apostrophe_is_no_quotation_on_the_pages() {
        // Typst itself guesses from the character before a mark only: what it is given has the apostrophes already.
        for (language, typed, written) in [
            ("it", "Gli anni '90 e l'arte, \"oggi\"", "Gli anni ’90 e l’arte, \"oggi\""),
            ("en", "The '90s and it's \"new\"", "The ’90s and it’s \"new\""),
        ] {
            let mut document = Document::new();
            document.meta.language = language.to_string();
            document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(typed) }));
            let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
            let source = typeset.written.source.replace('\\', "");
            assert!(source.contains(written), "{source}");
        }
    }

    #[test]
    fn a_box_names_the_value_that_is_missing() {
        let mut document = Document::new();
        let equation = decker_doc::Equation { source: "P = val.P".into(), ..decker_doc::Equation::default() };
        document.push(BlockKind::Equation(equation));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        let source = &typeset.written.source;
        assert!(source.contains("decker.broken-block(\"No value is named P.\")"), "{source}");
    }

    #[test]
    fn an_unfinished_formula_leaves_the_words_around_it() {
        let mut document = Document::new();
        let text = Text::from_inlines(vec![
            Inline::run("The period ", decker_text::CharStyle::default()),
            Inline::math("per"),
            Inline::run(" is long, and ", decker_text::CharStyle::default()),
            Inline::math("sqrt("),
            Inline::run(" too.", decker_text::CharStyle::default()),
        ]);
        document.push(BlockKind::Paragraph(Paragraph { text }));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert!(typeset.failed.is_empty());
        assert!(typeset.written.source.contains("The period "));
        let wrong: Vec<_> = typeset.written.texts.iter().flat_map(|text| &text.wrong).collect();
        assert_eq!(wrong[0].sentence(), "Could not typeset the formula “per”: unknown variable: per.");
        assert_eq!(wrong[1].source, "sqrt(");
    }

    #[test]
    fn a_block_inside_another_is_set_aside_alone() {
        let mut document = Document::new();
        let theorem = document.push(BlockKind::Theorem(Theorem { text: Text::plain("Stated."), ..Theorem::default() }));
        let attrs = decker_doc::BlockAttrs { continues: true, ..decker_doc::BlockAttrs::default() };
        let raw = Raw { typst: "#speed".into(), ..Raw::default() };
        let inside = document.insert(usize::MAX, attrs, BlockKind::Raw(raw));
        let typeset = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).unwrap();
        assert_eq!(typeset.failed.keys().copied().collect::<Vec<_>>(), [inside]);
        assert!(!typeset.failed.contains_key(&theorem));
    }

    #[test]
    fn what_is_wrong_outside_the_blocks_is_an_error() {
        let mut document = Document::new();
        document.push(paragraph("Sound."));
        // Raw markup that leaves a bracket open breaks what follows it, not itself.
        document.push(BlockKind::Raw(Raw { typst: "#[".into(), ..Raw::default() }));
        let result = typeset(&Engine::new(), &document, &Files::none(), &Options::default());
        // Either it is set aside or it is an error; it must not panic or loop.
        if let Ok(typeset) = result {
            assert_eq!(typeset.failed.len(), 1);
        }
    }
}
