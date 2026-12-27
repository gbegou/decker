//! The engine: Typst with its fonts, compiling source to pages.
//!
//! Typst asks a **world** for everything it needs: the source to compile, the files that
//! source reads, the fonts. decker's world is closed: it serves the source it is given,
//! the template decker comes with, the files of the document's folder ([`Files`]) and
//! the fonts loaded at the start. Nothing is fetched from the network, so a document
//! typesets the same everywhere, but for the letters no font of decker's has (`borrowed.rs`).
//!
//! *Written for Typst 0.14. What to check at an upgrade: the `World` trait (`engine/world.rs`), the
//! result of `compile.rs`, `Font::iter`.*

use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use typst::diag::SourceDiagnostic;
use typst::foundations::Bytes;
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt};

use crate::borrowed::{missing_letters, Borrowed};
use crate::compile;
use crate::drawing::{Kept, KeptDrawings};
use crate::files::Files;
use crate::geometry::{span_starts, Starts};
use crate::memory;
use crate::parts::{self, Cutting, Parts};
use crate::rehearsal::{Elsewhere, Purpose, Verdicts};
use crate::timing;
use crate::write::Written;

mod world;

pub(crate) use world::Desk;

/// The path of the source being compiled, in the world.
const MAIN: &str = "/main.typ";

/// The path of decker's template, which the source imports.
pub(crate) const TEMPLATE: &str = "/decker.typ";

/// The path of decker's template for presentations, which the source of a presentation
/// imports beside the other.
pub(crate) const SLIDES_TEMPLATE: &str = "/slides.typ";

/// The name of the main file of a document written as a Typst project.
pub const MAIN_FILE: &str = "main.typ";

/// The name of the file of decker's template beside it.
pub const TEMPLATE_FILE: &str = "decker.typ";

/// decker's template: the Typst functions the source of a document calls. A document
/// exported as a Typst project carries a copy, so that Typst alone can typeset it.
pub fn template() -> &'static str {
    include_str!("../template/decker.typ")
}

/// decker's template for presentations: the Typst functions the source of a presentation
/// calls (`template/slides.typ`), beside those of [`template()`].
pub fn slides_template() -> &'static str {
    include_str!("../template/slides.typ")
}

/// Typst and its fonts, loaded once and used for every compilation.
///
/// Making an engine takes a few milliseconds (the fonts are read); keep one for the life
/// of the program.
pub struct Engine {
    /// Typst's standard library: its functions and values.
    library: LazyHash<Library>,
    /// The list of the fonts, by family and style.
    pub(crate) book: LazyHash<FontBook>,
    /// The fonts themselves, in the order of the list.
    pub(crate) fonts: Vec<Font>,
    /// decker's template: the Typst functions the source of a document calls.
    template: Source,
    /// decker's template for presentations.
    slides_template: Source,
    /// The drawings of documents already typeset, kept so that a drawing that did not
    /// change is not typeset again at every keystroke (see `drawing.rs`).
    drawings: Mutex<KeptDrawings>,
    /// The fonts of the computer used for the letters decker's do not have.
    borrowed: Mutex<Borrowed>,
    /// The process where code that may not end is compiled first (`rehearsal.rs`).
    pub(crate) elsewhere: Option<Box<dyn Elsewhere>>,
    /// What came out there.
    pub(crate) verdicts: Mutex<Verdicts>,
}

/// Something Typst says about the source: an error that stopped it, or a warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// What is wrong, in Typst's words.
    pub message: String,
    /// How it could be put right, when Typst has an idea.
    pub hints: Vec<String>,
    /// Where in the source that was compiled, in bytes: the mistake itself, or the call
    /// that led to it when it is found in the template. `None` when it is elsewhere (in
    /// a file the source reads).
    pub source: Option<Range<usize>>,
    /// The file the mistake itself is in, when it is not the main source: its path in the
    /// document's folder (`definitions.typ`) or in a package (`@preview/cetz:0.5.2/…`).
    pub file: Option<String>,
    /// The line of that file, counted from 1.
    pub line: Option<usize>,
    /// Whether it is only a warning.
    pub warning: bool,
}

/// The pages of a compiled source.
///
/// It holds Typst's own document; the rest of the crate reads pictures, PDF and places
/// from it.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// Typst's document.
    pub(crate) document: PagedDocument,
    /// What it was compiled from, as Typst read it: what leads from a glyph back to a place
    /// in the text.
    pub(crate) origin: Origin,
    /// What Typst warned about.
    pub warnings: Vec<Diagnostic>,
}

/// What pages were compiled from.
#[derive(Debug, Clone)]
pub(crate) enum Origin {
    /// One source.
    Whole {
        /// The text that was compiled, parsed: Typst parses again only what changes in it.
        source: Source,
        /// It was tried by parts, and could not be: it is not tried again at each key.
        only: bool,
    },
    /// A source for each chapter (`parts/`).
    Parts(Arc<Parts>),
}

/// What is wrong in a file of the document that is not its text: its Typst definitions or
/// its template. The document is shown without that file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProblem {
    /// The file, as the folder names it: `definitions.typ`.
    pub file: String,
    /// The line, counted from 1, when Typst says.
    pub line: Option<usize>,
    /// What Typst says.
    pub message: String,
}

/// Why a source did not compile: Typst's errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Typst could not typeset the document: {}", .0.first().map_or("no reason given", |first| first.message.as_str()))]
pub struct CompileError(pub Vec<Diagnostic>);

impl CompileError {
    /// Whether nothing is wrong: the document's own code must be tried elsewhere first, and the files said that
    /// nothing can be waited for ([`Files::in_a_hurry`]).
    pub fn is_to_wait(&self) -> bool {
        self.0.is_empty()
    }
}

impl Default for Engine {
    fn default() -> Engine {
        Engine::new()
    }
}

impl Engine {
    /// An engine with the fonts decker comes with.
    pub fn new() -> Engine {
        Engine::with_fonts(Vec::new())
    }

    /// An engine with the fonts decker comes with and others, given as the content of
    /// their files (TrueType or OpenType).
    fn with_fonts(more: Vec<Vec<u8>>) -> Engine {
        let mut book = FontBook::new();
        let mut fonts = Vec::new();
        let bundled = crate::bundled::fonts().map(Bytes::new);
        for data in bundled.chain(more.into_iter().map(Bytes::new)) {
            // A file can hold several fonts (a collection).
            for font in Font::iter(data) {
                book.push(crate::fonts::told(font.info()));
                fonts.push(font);
            }
        }
        let main_template = FileId::new(None, VirtualPath::new(TEMPLATE));
        let slides = FileId::new(None, VirtualPath::new(SLIDES_TEMPLATE));
        Engine {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            template: Source::new(main_template, template().to_string()),
            slides_template: Source::new(slides, slides_template().to_string()),
            drawings: Mutex::new(KeptDrawings::new()),
            borrowed: Mutex::default(),
            elsewhere: None,
            verdicts: Mutex::default(),
        }
    }

    /// A drawing kept typeset under its fingerprint, if there is one.
    pub(crate) fn kept_drawing(&self, print: u64) -> Option<Kept> {
        let kept = self.drawings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.get(&print).cloned()
    }

    /// Keeps a drawing typeset under its fingerprint. When `most` are kept already,
    /// they are all forgotten first.
    pub(crate) fn keep_drawing(&self, print: u64, drawing: Kept, most: usize) {
        let mut kept = self.drawings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.len() >= most {
            kept.clear();
        }
        kept.insert(print, drawing);
    }

    /// The fonts borrowed from the computer.
    pub(crate) fn borrowed(&self) -> MutexGuard<'_, Borrowed> {
        self.borrowed.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether one of decker's own fonts has a letter.
    pub(crate) fn has_letter(&self, letter: char) -> bool {
        (0..self.fonts.len())
            .filter_map(|index| self.book.info(index))
            .any(|info| info.coverage.contains(letter as u32))
    }

    /// Whether one family of decker's own fonts has a letter.
    pub(crate) fn family_has(&self, family: &str, letter: char) -> bool {
        self.book
            .select_family(&family.to_lowercase())
            .filter_map(|index| self.book.info(index))
            .any(|info| info.coverage.contains(letter as u32))
    }

    /// Whether the pages have empty boxes for letters that a font just found on the computer has:
    /// they are then to be typeset again.
    fn found_letters(&self, compiled: &Result<Compiled, CompileError>) -> bool {
        let Ok(compiled) = compiled else { return false };
        let missing = missing_letters(compiled);
        !missing.is_empty() && self.borrowed().look_for(&missing, &self.fonts, &self.book)
    }

    /// Whether a font family can be used when typesetting with these files: it is one of
    /// the engine's or one of the `fonts/` folder of the document. Case does not count.
    pub(crate) fn has_family(&self, family: &str, files: &Files) -> bool {
        let wanted = family.to_lowercase();
        let others = files.fonts();
        let mut known = self.book.families().map(|(name, _)| name.to_lowercase());
        known.any(|name| name == wanted) || others.iter().any(|font| font.info().family.to_lowercase() == wanted)
    }

    /// The families of the fonts that can be used, in alphabetical order, each once.
    pub fn font_families(&self) -> Vec<String> {
        let mut families: Vec<String> = self.book.families().map(|(family, _)| family.to_string()).collect();
        families.sort();
        families.dedup();
        families
    }

    /// Compiles Typst source to pages.
    ///
    /// # Errors
    ///
    /// [`CompileError`] with what Typst says is wrong and where.
    ///
    /// ```
    /// use decker_typeset::{Engine, Files};
    ///
    /// let engine = Engine::new();
    /// let compiled = engine.compile("Hello, *world*.", &Files::none())?;
    /// assert_eq!(compiled.page_count(), 1);
    ///
    /// let error = engine.compile("#unknown-function()", &Files::none()).expect_err("no such function");
    /// assert_eq!(error.0[0].source, Some(1..17));
    /// # Ok::<(), decker_typeset::CompileError>(())
    /// ```
    pub fn compile(&self, source: &str, files: &Files) -> Result<Compiled, CompileError> {
        self.compile_with(source, files, &[])
    }

    /// Compiles Typst source that may import modules given with it: Typst files made
    /// for this compilation (the notations), each as its path and its text.
    ///
    /// # Errors
    ///
    /// As [`Engine::compile`].
    pub fn compile_with(
        &self,
        source: &str,
        files: &Files,
        modules: &[(&str, &str)],
    ) -> Result<Compiled, CompileError> {
        self.compile_after(source, files, modules, None)
    }

    /// Compiles as [`Engine::compile_with`] does, starting from the pages of the same
    /// document a moment ago: after a small change nearly all the work done then serves
    /// again. The pages do not depend on it, only the time they take.
    ///
    /// Two things are taken from `before`. Its **source** is edited into the new one rather
    /// than read afresh: Typst names each piece of a source by a number, and remembers what
    /// it laid out under these names; read afresh, a source with one more word in the middle
    /// has other numbers everywhere, and nothing is found again. Its **numbers and places**
    /// are where the layout starts from (see `compile.rs`).
    ///
    /// # Errors
    ///
    /// As [`Engine::compile`].
    pub fn compile_after(
        &self,
        source: &str,
        files: &Files,
        modules: &[(&str, &str)],
        before: Option<&Compiled>,
    ) -> Result<Compiled, CompileError> {
        if self.elsewhere.is_some() {
            self.rehearse(&main_source(source), files, modules, Purpose::Whole)?;
        }
        let compiled = self.compile_twice(source, files, modules, before);
        // Typst remembers what it worked out, which is why the run after a keystroke is
        // much quicker than the first.
        memory::after_a_run();
        compiled
    }

    /// Compiles as [`Engine::compile_after`] does, a source that is not a document: a run that
    /// does not count when Typst's memory is cleared of what did not serve lately. It never waits: code
    /// that must be tried elsewhere first is refused.
    pub(crate) fn compile_aside(
        &self,
        source: &str,
        files: &Files,
        modules: &[(&str, &str)],
        before: Option<&Compiled>,
    ) -> Result<Compiled, CompileError> {
        if self.elsewhere.is_some() {
            self.rehearse(&main_source(source), files, modules, Purpose::Echo)?;
        }
        self.compile_twice(source, files, modules, before)
    }

    /// Compiles a source, and once more when it has letters of a font just found.
    fn compile_twice(
        &self,
        source: &str,
        files: &Files,
        modules: &[(&str, &str)],
        before: Option<&Compiled>,
    ) -> Result<Compiled, CompileError> {
        let compiled = self.compile_once(source, files, modules, before);
        if self.found_letters(&compiled) {
            return self.compile_once(source, files, modules, compiled.as_ref().ok());
        }
        compiled
    }

    /// Compiles with the fonts there are.
    fn compile_once(
        &self,
        source: &str,
        files: &Files,
        modules: &[(&str, &str)],
        before: Option<&Compiled>,
    ) -> Result<Compiled, CompileError> {
        // Pages made by parts have no source that can be edited, nor numbers to start from.
        let before = before.and_then(|before| match &before.origin {
            Origin::Whole { source, .. } => Some((source, &before.document.introspector)),
            Origin::Parts(_) => None,
        });
        let main = match before {
            Some((before, _)) => {
                // The copy shares everything with the source before until it is edited.
                let mut main = before.clone();
                main.replace(source);
                main
            }
            None => main_source(source),
        };
        let desk = self.desk(files, modules);
        let world = desk.world(main.clone());
        let started = Instant::now();
        let result = compile::run(&world, &main, before.map(|(_, numbers)| numbers));
        let (took, failed) = (started.elapsed(), result.output.is_err());
        timing::note(took, failed);
        log::debug!(
            "typst: {} in {:.1} ms, laid out {} times, {} bytes of source, {} modules",
            if failed { "errors" } else { "typeset" },
            took.as_secs_f64() * 1e3,
            result.rounds,
            source.len(),
            modules.len()
        );
        let diagnostics = |found: &[SourceDiagnostic]| found.iter().map(|one| world.told(one)).collect();
        match result.output {
            Ok(document) => {
                let origin = Origin::Whole { source: main.clone(), only: false };
                Ok(Compiled { document, origin, warnings: diagnostics(&result.warnings) })
            }
            Err(errors) => Err(CompileError(diagnostics(&errors))),
        }
    }

    /// Compiles a document by parts, a chapter at a time, starting from its pages of a moment ago
    /// (see `parts/mod.rs`). `None` when it must be compiled whole. `early` is given the pages
    /// once the chapters that were edited are laid out, when others remain to be.
    pub(crate) fn compile_by_parts(
        &self,
        written: &Written,
        files: &Files,
        modules: &[(&str, &str)],
        cutting: Cutting,
        before: Option<&Compiled>,
        early: Option<parts::Early<'_>>,
    ) -> Option<Result<Compiled, CompileError>> {
        if self.elsewhere.is_some() {
            match self.rehearse(&main_source(&written.source), files, modules, Purpose::Parts) {
                Ok(true) => {}
                // Its code reads the document: it is typeset as one source.
                Ok(false) => return None,
                Err(refused) => return Some(Err(refused)),
            }
        }
        let before = before.and_then(|before| match &before.origin {
            Origin::Whole { .. } => None,
            Origin::Parts(parts) => Some(parts.as_ref()),
        });
        let started = Instant::now();
        let mut compiled = parts::compile(&self.desk(files, modules), written, cutting, before, early);
        if compiled.as_ref().is_some_and(|compiled| self.found_letters(compiled)) {
            // Nothing is taken from the pages before: they have the boxes.
            compiled = parts::compile(&self.desk(files, modules), written, cutting, None, None);
        }
        let (took, failed) = (started.elapsed(), !matches!(compiled, Some(Ok(_))));
        timing::note(took, failed);
        log::debug!("typst: by parts in {:.1} ms{}", took.as_secs_f64() * 1e3, if failed { ", refused" } else { "" });
        memory::after_a_run();
        compiled
    }
}

/// A source, as the main one of a compilation.
fn main_source(text: &str) -> Source {
    Source::new(FileId::new(None, VirtualPath::new(MAIN)), text.to_string())
}

impl Compiled {
    /// How many pages there are.
    pub fn page_count(&self) -> usize {
        self.document.pages.len()
    }

    /// Leaves out the pages before the one that has a label.
    pub(crate) fn drop_pages_before(&mut self, label: &str) {
        let label = typst::utils::PicoStr::intern(label);
        let Some(label) = typst::foundations::Label::new(label) else { return };
        let table = &self.document.introspector;
        let Ok(marked) = table.query_label(label) else { return };
        let Some(page) = marked.location().map(|place| table.page(place).get()) else { return };
        self.document.pages = self.document.pages.split_off((page - 1).min(self.document.pages.len()));
    }

    /// The source the pages were compiled from.
    pub fn source(&self) -> &str {
        match &self.origin {
            Origin::Whole { source, .. } => source.text(),
            Origin::Parts(parts) => &parts.text,
        }
    }

    /// Whether each chapter was compiled apart (see [`crate::ByParts`]). The pages are the same, and
    /// so is a PDF of them.
    pub fn is_by_parts(&self) -> bool {
        matches!(self.origin, Origin::Parts(_))
    }

    /// Whether some chapters still print numbers of before, which wait to be updated. The numbers
    /// written in the source ([`crate::Held`]) say so themselves.
    pub fn has_old_numbers(&self) -> bool {
        matches!(&self.origin, Origin::Parts(parts) if parts.due)
    }

    /// Where each node of the source starts, by its span.
    pub(crate) fn starts(&self) -> Starts {
        match &self.origin {
            Origin::Whole { source, .. } => Starts::One(span_starts(source)),
            Origin::Parts(parts) => Starts::Parts(Arc::clone(parts)),
        }
    }

    /// A number that changes when what a page shows changes, and (as good as) only
    /// then: comparing it with the one of the run before tells which pages to draw
    /// again. `None` when there is no such page.
    pub fn page_fingerprint(&self, page: usize) -> Option<u128> {
        // A hash is a number worked out from a value, the same for equal values.
        self.document.pages.get(page).map(typst::utils::hash128)
    }

    /// The number printed on a page, as the page shows it ("iv", "12"); `None` when
    /// there is no such page or it has no number. The first page is page 0 here.
    ///
    /// Written for Typst 0.14: a page carries its number and the pattern it is shown
    /// with.
    pub fn page_label(&self, page: usize) -> Option<String> {
        let page = self.document.pages.get(page)?;
        match page.numbering.as_ref()? {
            typst::model::Numbering::Pattern(pattern) => Some(pattern.apply(&[page.number]).to_string()),
            // A numbering that is a function needs the compiler to run: decker writes none.
            typst::model::Numbering::Func(_) => None,
        }
    }

    /// The number of a page in what the document counts, whatever pattern it is shown with: 1 again for
    /// the first page of the main matter. The first page is page 0 here.
    pub fn page_number(&self, page: usize) -> Option<usize> {
        self.document.pages.get(page).and_then(|page| usize::try_from(page.number).ok())
    }

    /// The width and the height of a page, in points; `None` when there is no such page.
    pub fn page_size(&self, page: usize) -> Option<(f64, f64)> {
        let frame = &self.document.pages.get(page)?.frame;
        Some((frame.width().to_pt(), frame.height().to_pt()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_compiles_to_pages_of_the_size_asked() {
        let engine = Engine::new();
        let source = "#set page(width: 200pt, height: 100pt)\nOne\n#pagebreak()\nTwo";
        let compiled = engine.compile(source, &Files::none()).unwrap();
        assert_eq!(compiled.page_count(), 2);
        assert_eq!(compiled.page_size(1), Some((200.0, 100.0)));
        assert_eq!(compiled.page_size(2), None);
    }

    #[test]
    fn an_error_says_what_and_where() {
        let engine = Engine::new();
        let error = engine.compile("Text #let x = ;", &Files::none()).unwrap_err();
        let first = &error.0[0];
        assert!(!first.warning);
        assert!(first.source.is_some(), "{first:?}");
        assert!(error.to_string().starts_with("Typst could not typeset the document: "), "{error}");
    }

    #[test]
    fn files_are_read_from_what_is_given_and_nowhere_else() {
        let engine = Engine::new();
        let files = Files::none().with("data.txt", b"from a file".to_vec());
        assert_eq!(engine.compile("#read(\"data.txt\")", &files).unwrap().page_count(), 1);
        assert!(engine.compile("#read(\"other.txt\")", &files).is_err());
        assert!(engine.compile("#import \"@preview/cetz:0.3.0\"", &files).is_err());
    }

    #[test]
    fn modules_given_with_the_source_can_be_imported() {
        let engine = Engine::new();
        let modules = [("notations.typ", "#let depth = $h$")];
        let source = "#import \"notations.typ\": *\n$depth$";
        assert_eq!(engine.compile_with(source, &Files::none(), &modules).unwrap().page_count(), 1);
        assert!(engine.compile(source, &Files::none()).is_err());
    }

    #[test]
    fn the_template_can_be_imported_and_the_fonts_are_there() {
        let engine = Engine::new();
        engine.compile("#import \"decker.typ\"", &Files::none()).unwrap();
        assert!(engine.font_families().iter().any(|family| family == "Libertinus Serif"));
    }
}
