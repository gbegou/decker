//! A document as LaTeX: a `main.tex` a journal or a co-author can take.
//!
//! The export writes what the document *is* (sections, formulas, figures, citations),
//! and leaves to LaTeX what LaTeX does itself: numbering, cross-references, the list of
//! entries cited. The result is meant to be read and edited by a person:
//!
//! ```text
//! exported/
//!   main.tex         the document
//!   notations.tex    its notations as commands, when it has some
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//!   README.txt       how to make the PDF, and the same for latexmk (latexmkrc),
//!                    when it takes more than running pdfLaTeX
//! ```
//!
//! The modules are read in this order: `inline` (a text: words, styles, formulas,
//! citations), `blocks` (paragraphs, headings, lists, formulas), `floats` (figures,
//! tables, code), `references` (what they print), `preamble` (the class, the packages), `title` (the title block, as
//! the journal's record says), `styles` (what the layout says of numbers and running heads), and this file, which puts
//! them together. Beside them, `letters`
//! says which characters pdfLaTeX prints, `entries` makes the bibliography ready for BibTeX, and
//! `guide` writes how to make the PDF, and `places` finds where each block is in the source.
//!
//! What LaTeX cannot be told is not dropped silently: each such place is a
//! [`Diagnostic`] in what [`write()`] gives.
//!
//! Tracked changes are written as if they were all accepted, and comments are left out: the source is what a
//! journal or arXiv is sent, and others read it there. A warning says so.

mod blocks;
mod entries;
mod equations;
mod files;
mod floats;
mod formula;
mod guide;
mod inline;
mod languages;
mod letters;
mod places;
mod preamble;
mod references;
mod styles;
mod title;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use decker_doc::{Block, BlockId, BlockKind, Diagnostic, Document, Listing, Place, Theorem};
use decker_layout::{resolve, ResolvedLayout};
use decker_science::notations::{LatexTarget, NotationSet};

use crate::anonymous::Cleaner;
use crate::notation_latex::{spelled, Spelled};
use crate::tikz::Refused;
use crate::ConvertError;
use entries::Beside;
pub use letters::Engine;

/// The folder of a document whose files go beside `main.tex`: a journal's class, its BibTeX
/// style.
pub(crate) const CLASS_FOLDER: &str = "latex";
/// The name of the main file of a document written as LaTeX.
pub const MAIN_FILE: &str = "main.tex";

/// The name of the file of the notations beside it.
pub const NOTATIONS_FILE: &str = "notations.tex";

/// A document written as LaTeX.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The LaTeX source: a whole file, from `\documentclass` to `\end{document}`.
    pub tex: String,
    /// What could not be written as the document has it, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
    /// The `babel` names of the languages the source loads (the document's among them):
    /// the notations may switch between those only.
    pub languages: BTreeSet<&'static str>,
    /// The program the source is written for.
    pub engine: Engine,
    /// The chapters kept in files of their own: the name of each without its ending, and the bytes of
    /// `tex` it is. An export writes them in files (`files.rs`).
    chapters: Vec<(String, Range<usize>)>,
    /// Whether the class has chapters: they are then read with `\include`, which starts a page.
    has_chapters: bool,
}

/// What the functions of this module share while a document is written.
struct Writer<'a> {
    /// The document.
    document: &'a Document,
    /// Its layout, worked out.
    layout: ResolvedLayout,
    /// Its notations, if it has some.
    notations: Option<&'a NotationSet>,
    /// The names of the authors of the entries.
    beside: &'a Beside,
    /// The program the source is written for.
    engine: Engine,
    /// What the cross-references print.
    names: references::Names,
    /// The characters of the listings pdfLaTeX has no font for.
    beyond: BTreeSet<char>,
    /// Whether the body has code, which `listings` prints and numbers.
    listings: bool,
    /// The packages the body turned out to need, besides those always loaded.
    packages: BTreeSet<&'static str>,
    /// The kinds of theorems the body uses: each is declared in the preamble.
    theorems: BTreeSet<String>,
    /// The letters of the blocks counted apart (see `decker_doc::ApartParts`).
    letters: BTreeMap<BlockId, String>,
    /// The letter of the solutions; `None` when they are counted with the rest.
    solution_letter: Option<String>,
    /// The ranks of the equations that share a number with others (see `Document::equation_ranks`).
    ranks: BTreeMap<BlockId, usize>,
    /// Whether the blocks being written are in a part counted apart.
    in_apart: bool,
    /// Whether the environment `apart` is used.
    has_apart: bool,
    /// The forms of the answer spaces written, each a command of the preamble (`crate::answers`).
    answers: BTreeSet<crate::answers::Macro>,
    /// The entries to cite unseen before the first part counted apart that cites (`decker_doc::cited_before_apart`).
    cited_first: Vec<String>,
    /// Whether the blocks being written come before the first numbered section, on pages numbered i, ii, iii.
    front: bool,
    /// Whether an appendix was started: `\appendix` is written once.
    appendix: bool,
    /// What was written before the first heading of the chapter being written that starts a part of the
    /// document: `\appendix`, the change of the numbers of the pages.
    opener: String,
    /// See [`Written::chapters`]; the bytes are those of the body.
    chapters: Vec<(String, Range<usize>)>,
    /// Whether the document has an index: marks in its text, or the list itself.
    indexed: bool,
    /// Whether an entry is cited somewhere.
    cited: bool,
    /// Whether the list of the entries cited is written.
    listed: bool,
    /// The `babel` names of the languages the text uses besides the document's.
    languages: BTreeSet<&'static str>,
    /// The language in force where the writer is: the document's, or that of the block
    /// being written.
    language: String,
    /// The languages already said not to be writable, each is said once.
    unwritten_languages: BTreeSet<String>,
    /// The notes of the title, while it is written; `None` for any other text.
    title_notes: Option<Vec<String>>,
    /// What could not be written as it is.
    diagnostics: Vec<Diagnostic>,
    /// The blocks written so far, in the order of the text, when a mark is put at each end of them; `None`
    /// for the text that is exported (`places.rs`).
    marked: Option<Vec<BlockId>>,
}

impl<'a> Writer<'a> {
    /// A writer at the start of a document.
    fn new(engine: Engine, document: &'a Document, notations: Option<&'a Spelled>, beside: &'a Beside) -> Writer<'a> {
        let layout = resolve(&document.layout, &document.meta.language);
        // The class of a journal numbers the pages its own way.
        let front = layout.latex_class.name.is_empty() && document.main_matter().is_some();
        let names = references::Names::of(document, &layout);
        let mut parts = decker_doc::ApartParts::of(&document.meta);
        let letter = |block: &decker_doc::Block| Some((block.id, parts.next(block)?.to_string()));
        let letters = document.blocks().iter().filter_map(letter).collect();
        Writer {
            document,
            layout,
            notations: notations.map(|notations| &notations.set),
            beside,
            engine,
            names,
            beyond: BTreeSet::new(),
            packages: notations.map(|notations| notations.packages.clone()).unwrap_or_default(),
            listings: false,
            theorems: BTreeSet::new(),
            letters,
            solution_letter: decker_doc::ApartParts::letter_of(&document.meta, Theorem::SOLUTION),
            ranks: document.equation_ranks(),
            in_apart: false,
            has_apart: false,
            answers: BTreeSet::new(),
            cited_first: decker_doc::cited_before_apart(document),
            front,
            appendix: false,
            opener: String::new(),
            chapters: Vec::new(),
            indexed: false,
            cited: false,
            listed: false,
            languages: BTreeSet::new(),
            language: document.meta.language.clone(),
            unwritten_languages: BTreeSet::new(),
            title_notes: None,
            diagnostics: Vec::new(),
            marked: None,
        }
    }
}

/// Writes a document as LaTeX.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Waves\n\nDeep *water*.\n", &BTreeSet::new())?;
/// let written = decker_convert::latex::write(&document, None);
/// assert!(written.tex.contains("\\section{Waves}"));
/// assert!(written.tex.contains("Deep \\emph{water}."));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn write(document: &Document, notations: Option<&NotationSet>) -> Written {
    let in_paper = notations.map(|set| spelled(&document.notations_as_printed(set)));
    write_with(&crate::anonymous::document(document), in_paper.as_ref(), &Beside::default())
}

/// As [`write()`], with what the files beside the document say of its citations. The file is written for
/// pdfLaTeX, and again for LuaLaTeX when it turns out to hold characters pdfLaTeX has no font for.
fn write_with(document: &Document, notations: Option<&Spelled>, beside: &Beside) -> Written {
    let (mut written, mut beyond) = write_for(Engine::Pdf, document, notations, beside);
    beyond.extend(letters::beyond_pdflatex(&written.tex));
    beyond.extend(&beside.beyond);
    if !beyond.is_empty() {
        written = write_for(Engine::Lua, document, notations, beside).0;
        let some: Vec<String> = beyond.iter().take(8).map(char::to_string).collect();
        let more = if beyond.len() > some.len() { "…" } else { "" };
        let message = format!("pdfLaTeX has no font for some characters of the document: {}{more}", some.join(" "));
        let hint = "The files are written for LuaLaTeX: compile them with it. README.txt says how.";
        written.diagnostics.push(Diagnostic::warning("latex.engine", Place::Document, message).with_hint(hint));
    }
    written.diagnostics.extend(notations.into_iter().flat_map(|notations| {
        let said = |why: &String| Diagnostic::warning("latex.notation", Place::Document, why.clone());
        notations.problems.iter().map(said).collect::<Vec<_>>()
    }));
    written.diagnostics.extend(crate::files::review_problem(document, "latex.review"));
    written.diagnostics.extend(beside.diagnostics.iter().cloned());
    written
}

/// The document written for one program, and the characters of its listings pdfLaTeX has no font for.
fn write_for(
    engine: Engine,
    document: &Document,
    notations: Option<&Spelled>,
    beside: &Beside,
) -> (Written, BTreeSet<char>) {
    let mut writer = Writer::new(engine, document, notations, beside);
    let front = writer.front;
    // The body first: it tells which packages and theorems the preamble declares.
    let body = writer.body();
    let numbered = if front { "\\pagenumbering{roman}\n\n" } else { "" };
    let title = format!("{numbered}{}", writer.title());
    let preamble = writer.preamble(&format!("{title}{body}"));
    let before = format!("{preamble}\n\\begin{{document}}\n\n{title}");
    let moved = |(name, text): (String, Range<usize>)| (name, text.start + before.len()..text.end + before.len());
    let chapters = writer.chapters.into_iter().map(moved).collect();
    let tex = format!("{before}{body}\\end{{document}}\n");
    let has_chapters = writer.layout.headings.chapters;
    let mut languages = writer.languages;
    languages.extend(crate::languages::babel_or_english(&document.meta.language));
    (Written { tex, diagnostics: writer.diagnostics, languages, engine, chapters, has_chapters }, writer.beyond)
}

/// Writes `document` as LaTeX in the folder `to`, with its notations, its bibliography
/// and its pictures, which are copied from `from`, the folder of the document. Gives
/// what [`write()`] gives, and the names of the files written, the main one first.
///
/// # Errors
///
/// [`ConvertError::Io`] when a file cannot be written. A picture or a bibliography
/// that is not there is not an error: it is a diagnostic, and the rest is exported.
pub fn export(
    document: &Document,
    notations: Option<&NotationSet>,
    from: &Path,
    to: &Path,
) -> Result<(Written, Vec<String>), ConvertError> {
    export_for(document, notations, from, to, Asked::default())
}

/// What to say of the list of references, which BibTeX prints in a style of its own; nothing without one.
fn looks_of_the_references(document: &Document, tex: &str) -> Option<Diagnostic> {
    let whose = if document.layout.output.latex_class.name.is_empty() { "LaTeX" } else { "the journal's class" };
    let message = format!(
        "The citations and the list of references have the style of {whose}: they may be worded or punctuated a \
         little differently than in the PDF."
    );
    tex.contains("\\bibliography{").then(|| Diagnostic::note("latex.references", Place::Document, message))
}

/// What is asked of an export besides the document.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked<'a> {
    /// The file of the chapter the person writes: all is written, and a line of `main.tex` says to print
    /// this chapter only, with the numbers it has in the whole.
    pub chapter: Option<&'a str>,
    /// Whether the drawings in LaTeX's own words (TikZ) that have no PDF are typeset with the LaTeX of this
    /// computer. They may come from anybody: the person is to agree. The PDFs are put in the document too, whose
    /// pages then show them.
    pub typeset_drawings: bool,
}

/// The drawings in LaTeX's own words an export could typeset: those without a PDF, when this computer has a
/// LaTeX. `from` is the folder of the document.
pub fn drawings_to_typeset(document: &Document, from: &Path) -> Vec<String> {
    let names = crate::files::companions(document);
    let sources: Vec<String> = names.iter().filter_map(|name| crate::tikz::source_of(from, name)).collect();
    if sources.is_empty() || !crate::tikz::has_latex() {
        Vec::new()
    } else {
        sources
    }
}

/// As [`export`], with what else is asked.
///
/// # Errors
///
/// As [`export`].
pub fn export_for(
    document: &Document,
    notations: Option<&NotationSet>,
    from: &Path,
    to: &Path,
    asked: Asked<'_>,
) -> Result<(Written, Vec<String>), ConvertError> {
    let mut cleaner = Cleaner::of(document);
    let notations = notations.map(|set| spelled(&document.notations_as_printed(set)));
    let shown = crate::anonymous::document(document);
    let shown = crate::drawings::by_postscript(shown.as_ref(), from);
    let document = shown.as_ref();
    // LaTeX knows no drawing of decker, nor an SVG: each is written as a PDF beside it.
    let pictured = crate::drawings::as_pictures(document, from, crate::drawings::Kind::Latex, "latex.drawing");
    let document = pictured.document.as_ref();
    let Prepared { mut written, beside, commands } = prepared(document, notations.as_ref(), from, &cleaner);
    written.diagnostics.extend(pictured.diagnostics);
    written.diagnostics.extend(crate::files::definitions_problem(from, "latex.definitions"));
    written.diagnostics.extend(looks_of_the_references(document, &written.tex));
    if asked.chapter.is_some() && !written.has_chapters {
        let message = "The PDF has the whole document: a LaTeX class without chapters can't leave some out.";
        written.diagnostics.push(Diagnostic::note("latex.chapter", Place::Document, message));
    }
    log::info!("writing a LaTeX project in {}", to.display());
    let mut files = Vec::new();
    for (name, text) in written.in_files(asked.chapter.and_then(|file| files::rank_of(document, file))) {
        crate::files::write(to, &name, text.as_bytes())?;
        files.push(name);
    }
    for (name, content) in &pictured.pictures {
        crate::files::write(to, name, content)?;
    }
    match commands {
        Some(Ok(commands)) => {
            crate::files::write(to, NOTATIONS_FILE, commands.as_bytes())?;
            files.push(NOTATIONS_FILE.to_string());
        }
        Some(Err(why)) => written.diagnostics.push(Diagnostic::error("latex.notations", Place::Document, why)),
        None => {}
    }
    let typeset = typeset_drawings(document, (from, to), asked.typeset_drawings, &mut written.diagnostics)?;
    let made = pictured.pictures.iter().map(|(name, _)| name).chain(&typeset.made).map(String::as_str).collect();
    copy_companions(
        document,
        &beside,
        (&made, &typeset.said),
        (from, to),
        &mut files,
        &mut written.diagnostics,
        &mut cleaner,
    )?;
    written.diagnostics.extend(cleaner.finish());
    for (name, content) in guide::files(&written) {
        crate::files::write(to, name, content.as_bytes())?;
        files.push(name.to_string());
    }
    files.extend(class_files(from, to)?);
    Ok((written, files))
}

/// The source of an export, and what goes in the files beside it.
struct Prepared {
    /// The source.
    written: Written,
    /// What the bibliographies say, and what they become.
    beside: Beside,
    /// The notations as commands ([`commands`]), when there are some.
    commands: Option<Result<String, String>>,
}

/// Writes the source of an export and what goes beside it, and no file. `from` is the folder of the
/// document.
fn prepared(document: &Document, notations: Option<&Spelled>, from: &Path, cleaner: &Cleaner) -> Prepared {
    let layout = resolve(&document.layout, &document.meta.language);
    let mut beside = Beside::read(document, from, &layout.words.and, cleaner);
    let mut written = write_with(document, notations, &beside);
    let commands = notations.map(|notations| commands(document, &notations.set, &written.languages));
    if let Some(Ok(commands)) = &commands {
        // A symbol or a description may be what pdfLaTeX has no font for.
        let beyond = letters::beyond_pdflatex(commands);
        if written.engine == Engine::Pdf && !beyond.is_empty() {
            beside.beyond = beyond;
            written = write_with(document, notations, &beside);
        }
    }
    Prepared { written, beside, commands }
}

/// The source [`export`] writes for `document`, as one text, and where each block is in it, in bytes: for a
/// person who reads it. No file is written, nor any picture made; `from` is the folder of the document.
pub fn source_to_show(
    document: &Document,
    notations: Option<&NotationSet>,
    from: &Path,
) -> (String, Vec<(BlockId, Range<usize>)>) {
    let cleaner = Cleaner::of(document);
    let notations = notations.map(|set| spelled(&document.notations_as_printed(set)));
    let shown = crate::anonymous::document(document);
    let shown = crate::drawings::by_postscript(shown.as_ref(), from);
    let document = crate::drawings::named(shown.as_ref(), from, crate::drawings::Kind::Latex);
    let done = prepared(&document, notations.as_ref(), from, &cleaner);
    let mut writer = Writer::new(done.written.engine, &document, notations.as_ref(), &done.beside);
    writer.marked = Some(Vec::new());
    let marked = writer.body();
    let places = places::places(&done.written.tex, &marked, &writer.marked.unwrap_or_default());
    (done.written.tex, places)
}

/// The notations as commands for the languages the source loads, or a sentence saying why not.
fn commands(document: &Document, set: &NotationSet, languages: &BTreeSet<&'static str>) -> Result<String, String> {
    // A symbol that differs per language switches between the languages loaded.
    let loaded =
        |language: &str| crate::languages::babel(language).filter(|name| languages.contains(name)).map(String::from);
    let set = document.in_list_order(set);
    let is_list = |block: &Block| matches!(block.kind, BlockKind::Listing(Listing::Symbols));
    let made = if document.layout.symbols.links && document.blocks().iter().any(is_list) {
        set.to_linked_latex(&document.meta.language, &loaded)
    } else {
        set.to_latex(&document.meta.language, LatexTarget::NomenclAcro, "", &loaded)
    };
    let commands = made.map_err(|error| format!("Could not convert the notations to LaTeX: {error}."))?;
    Ok(letters::known(&commands, |command| command))
}

/// The PDFs of the drawings in LaTeX's own words.
struct Typeset {
    /// Those made.
    made: Vec<String>,
    /// Those that could not be, which is said.
    said: Vec<String>,
}

/// Makes the PDFs that are missing of the drawings kept in LaTeX's own words, if `agreed`, in the folder `to` and in that
/// of the document, `from`: its pages then show them.
fn typeset_drawings(
    document: &Document,
    (from, to): (&Path, &Path),
    agreed: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Typeset, ConvertError> {
    let mut done = Typeset { made: Vec::new(), said: Vec::new() };
    for name in crate::files::companions(document) {
        let Some(source) = crate::tikz::source_of(from, &name) else { continue };
        let tried = if agreed { crate::tikz::typeset(from, &source) } else { Err(Refused::NotAgreed) };
        let why = match tried {
            Ok(pdf) => {
                // A folder that cannot be written keeps nothing from the export.
                if let Err(error) = crate::files::write(from, &name, &pdf) {
                    log::info!("{name} is not kept in the document: {error}");
                }
                crate::files::write(to, &name, &pdf)?;
                done.made.push(name);
                continue;
            }
            Err(Refused::NotAgreed) => String::from("nobody agreed to run LaTeX on this document"),
            Err(Refused::NoLatex) => String::from("no LaTeX was found on this computer"),
            Err(Refused::Stopped(why)) => why,
        };
        let place = Place::File { name: source.clone(), line: None };
        let message = format!("The LaTeX drawing {source} was not typeset: {why}.");
        let hint = format!("Typeset it with LaTeX, and put {name} beside main.tex.");
        diagnostics.push(Diagnostic::warning("latex.drawing-source", place, message).with_hint(&hint));
        done.said.push(name);
    }
    Ok(done)
}

/// Puts the files the document names beside `main.tex`: its bibliographies as `beside` has them, its
/// pictures copied from the folder `folders.0` to `folders.1`, except those in `ready.0`, which are there, and
/// those in `ready.1`, whose lack is said already.
/// Adds their names to `files`.
fn copy_companions(
    document: &Document,
    beside: &Beside,
    ready: (&BTreeSet<&str>, &[String]),
    folders: (&Path, &Path),
    files: &mut Vec<String>,
    diagnostics: &mut Vec<Diagnostic>,
    cleaner: &mut Cleaner,
) -> Result<(), ConvertError> {
    let (from, to) = folders;
    for name in crate::files::companions(document) {
        if ready.0.contains(name.as_str()) {
            files.push(name);
            continue;
        }
        if ready.1.contains(&name) {
            continue;
        }
        let ready = beside.files.iter().find(|(file, _)| *file == name).map(|(_, text)| text.clone().into_bytes());
        match ready.map_or_else(|| crate::files::own(from, &name), Ok) {
            Ok(content) => {
                crate::files::write(to, &name, &cleaner.file(&name, content))?;
                files.push(name);
            }
            Err(_) => diagnostics.push(Diagnostic::warning(
                "latex.missing-file",
                Place::File { name: name.clone(), line: None },
                format!("The file {name} is not in the document folder: it was not copied."),
            )),
        }
    }
    Ok(())
}

/// Copies the files of the folder `latex/` of the document beside `main.tex`: a journal's class
/// and styles that LaTeX does not come with. Gives their names.
fn class_files(from: &Path, to: &Path) -> Result<Vec<String>, ConvertError> {
    // No folder: nothing to copy.
    let Ok(entries) = std::fs::read_dir(from.join(CLASS_FOLDER)) else { return Ok(Vec::new()) };
    let mut copied = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == MAIN_FILE || name.starts_with('.') || !entry.path().is_file() {
            continue;
        }
        if let Ok(content) = crate::files::own(from, &format!("{CLASS_FOLDER}/{name}")) {
            crate::files::write(to, &name, &content)?;
            copied.push(name);
        }
    }
    copied.sort();
    Ok(copied)
}

/// A text with the characters LaTeX reads as commands written so that they print, and the signs it has
/// commands for as those commands ([`letters::known`]).
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str(r"\textbackslash{}"),
            '{' | '}' | '$' | '&' | '#' | '%' | '_' => {
                out.push('\\');
                out.push(character);
            }
            '~' => out.push_str(r"\textasciitilde{}"),
            '^' => out.push_str(r"\textasciicircum{}"),
            // A space that does not break: LaTeX writes it `~`.
            '\u{a0}' => out.push('~'),
            other => out.push(other),
        }
    }
    letters::known(&out, |command| command)
}

#[cfg(test)]
mod journal_tests;
#[cfg(test)]
mod letters_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;
#[cfg(test)]
mod tests_places;
#[cfg(test)]
mod tests_styles;
