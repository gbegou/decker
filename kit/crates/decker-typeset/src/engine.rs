//! The engine: Typst with its fonts, compiling source to pages.
//!
//! Typst asks a **world** for everything it needs: the source to compile, the files that
//! source reads, the fonts. decker's world is closed: it serves the source it is given,
//! the template decker comes with, the files of the document's folder ([`Files`]) and
//! the fonts loaded at the start. Nothing is fetched from the network, so a document
//! typesets the same everywhere.
//!
//! *Written for Typst 0.14. What to check at an upgrade: the [`World`] trait, the result
//! of `compile.rs`, `Font::iter`.*

use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

use crate::compile;
use crate::drawing::{Kept, KeptDrawings};
use crate::files::Files;
use crate::geometry::{span_starts, Starts};
use crate::parts::{self, Cutting, Parts};
use crate::timing;
use crate::write::Written;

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
    book: LazyHash<FontBook>,
    /// The fonts themselves, in the order of the list.
    fonts: Vec<Font>,
    /// decker's template: the Typst functions the source of a document calls.
    template: Source,
    /// decker's template for presentations.
    slides_template: Source,
    /// The drawings of documents already typeset, kept so that a drawing that did not
    /// change is not typeset again at every keystroke (see `drawing.rs`).
    drawings: Mutex<KeptDrawings>,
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
        /// The source.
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
    pub fn with_fonts(more: Vec<Vec<u8>>) -> Engine {
        let mut book = FontBook::new();
        let mut fonts = Vec::new();
        let bundled = crate::bundled::fonts().map(Bytes::new);
        for data in bundled.chain(more.into_iter().map(Bytes::new)) {
            // A file can hold several fonts (a collection).
            for font in Font::iter(data) {
                book.push(font.info().clone());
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

    /// The list of the fonts of the engine with others added after them.
    fn book_with(&self, extra: &[Font]) -> FontBook {
        let mut book = (*self.book).clone();
        for font in extra {
            book.push(font.info().clone());
        }
        book
    }

    /// Whether a font family can be used when typesetting with these files: it is one of
    /// the engine's or one of the `fonts/` folder of the document. Case does not count.
    pub fn has_family(&self, family: &str, files: &Files) -> bool {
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
        let compiled = self.compile_aside(source, files, modules, before);
        // Typst remembers what it worked out, which is why the run after a keystroke is
        // much quicker than the first. Without this line it would remember for ever:
        // what has not served for this many runs is forgotten.
        comemo::evict(RUNS_REMEMBERED);
        compiled
    }

    /// Compiles as [`Engine::compile_after`] does, a source that is not a document: a run that
    /// does not count when Typst's memory is cleared of what did not serve lately.
    pub(crate) fn compile_aside(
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
            None => Source::new(FileId::new(None, VirtualPath::new(MAIN)), source.to_string()),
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
        let before = before.and_then(|before| match &before.origin {
            Origin::Whole { .. } => None,
            Origin::Parts(parts) => Some(parts.as_ref()),
        });
        let started = Instant::now();
        let compiled = parts::compile(&self.desk(files, modules), written, cutting, before, early);
        let (took, failed) = (started.elapsed(), !matches!(compiled, Some(Ok(_))));
        timing::note(took, failed);
        log::debug!("typst: by parts in {:.1} ms{}", took.as_secs_f64() * 1e3, if failed { ", refused" } else { "" });
        comemo::evict(RUNS_REMEMBERED);
        compiled
    }

    /// What Typst reads while it compiles sources of one document.
    fn desk<'a>(&'a self, files: &'a Files, modules: &'a [(&'a str, &'a str)]) -> Desk<'a> {
        let extra = files.fonts();
        let book = (!extra.is_empty()).then(|| LazyHash::new(self.book_with(&extra)));
        Desk { engine: self, files, modules, extra, book }
    }
}

/// How many runs Typst keeps a result it has not used again. Several documents open at
/// once share the memory, and each of their runs counts: the number leaves room for a
/// few of them. Four would halve the memory of a thesis, but six runs in another window would
/// then make its next letter cost as much as opening it (measured:
/// `docs/dev/audits/2026-12-long-documents.md`).
const RUNS_REMEMBERED: usize = 10;

/// A diagnostic of Typst as decker gives it.
fn diagnostic(found: &SourceDiagnostic, main: &Source, world: &DeckerWorld) -> Diagnostic {
    // A span is Typst's name for a place in a source; only those of the main source can
    // be turned into a range of it. When the mistake is found elsewhere (in a function
    // of the template), the trace says which calls led there: the place given is that
    // of the first call made from the main source.
    let in_main = |span: typst::syntax::Span| if span.id() == Some(main.id()) { main.range(span) } else { None };
    let source = in_main(found.span).or_else(|| found.trace.iter().find_map(|point| in_main(point.span)));
    // The file of the mistake itself, when it is not the main source.
    let elsewhere = found.span.id().filter(|id| *id != main.id());
    let file = elsewhere.map(describe);
    let line = elsewhere.and_then(|id| {
        let source = world.source(id).ok()?;
        source.range(found.span).and_then(|range| source.lines().byte_to_line(range.start)).map(|line| line + 1)
    });
    Diagnostic {
        message: found.message.to_string(),
        hints: found.hints.iter().map(ToString::to_string).collect(),
        source,
        file,
        line,
        warning: found.severity == Severity::Warning,
    }
}

/// How a file is named to a person: its path in the folder, or in its package.
fn describe(id: FileId) -> String {
    let path = id.vpath().as_rootless_path().to_string_lossy().into_owned();
    match id.package() {
        Some(package) => format!("{package}/{path}"),
        None => path,
    }
}

/// What Typst reads while it compiles the sources of a document, whichever it is.
pub(crate) struct Desk<'a> {
    /// The fonts, the library and the template.
    engine: &'a Engine,
    /// The files the source may read.
    files: &'a Files,
    /// The modules given with the source: paths and texts.
    modules: &'a [(&'a str, &'a str)],
    /// The fonts of the document's `fonts/` folder, which come after the engine's.
    extra: Vec<Font>,
    /// The list of all the fonts, when there are fonts of the document.
    book: Option<LazyHash<FontBook>>,
}

impl Desk<'_> {
    /// What Typst sees while it compiles one of the sources.
    pub(crate) fn world(&self, main: Source) -> DeckerWorld<'_> {
        DeckerWorld { desk: self, main }
    }
}

/// What Typst sees while it compiles one source.
pub(crate) struct DeckerWorld<'a> {
    /// What is there for all the sources.
    desk: &'a Desk<'a>,
    /// The source being compiled.
    main: Source,
}

impl DeckerWorld<'_> {
    /// A diagnostic of Typst about the source, as decker gives it.
    pub(crate) fn told(&self, found: &SourceDiagnostic) -> Diagnostic {
        diagnostic(found, &self.main, self)
    }
}

/// The [`World`] trait is how Typst asks for what it needs.
impl World for DeckerWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.desk.engine.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.desk.book.as_ref().unwrap_or(&self.desk.engine.book)
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    /// A source file: the one being compiled, one of the templates, or a `.typ` file of
    /// the document's folder.
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            return Ok(self.main.clone());
        }
        if id == self.desk.engine.template.id() {
            return Ok(self.desk.engine.template.clone());
        }
        if id == self.desk.engine.slides_template.id() {
            return Ok(self.desk.engine.slides_template.clone());
        }
        let path = id.vpath().as_rootless_path();
        let module = self.desk.modules.iter().find(|(module, _)| std::path::Path::new(module) == path);
        if let (Some((_, text)), None) = (module, id.package()) {
            return Ok(Source::new(id, (*text).to_string()));
        }
        let bytes = self.file(id)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.to_string()))
    }

    /// Any other file: a picture, a bibliography, data.
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let path = id.vpath().as_rootless_path();
        // Packages (`@preview/…`) are those decker comes with, and never fetched.
        if let Some(package) = id.package() {
            return crate::packages::read(package, &package_path(id.vpath())).map(Bytes::new);
        }
        self.desk.files.read(path).ok_or_else(|| FileError::NotFound(path.into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        match index.checked_sub(self.desk.engine.fonts.len()) {
            None => self.desk.engine.fonts.get(index).cloned(),
            Some(rank) => self.desk.extra.get(rank).cloned(),
        }
    }

    /// The date for `datetime.today()`. There is none: a document that prints today's
    /// date would change by itself from one day to the next.
    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        None
    }
}

/// The path of a file inside a package as the table of bundled packages writes it: rooted,
/// with `/` between the names on every system. (`as_rooted_path` gives `\typst.toml` on
/// Windows, which no package file is named: every `@preview` import failed there.)
fn package_path(path: &VirtualPath) -> String {
    let names = path.as_rootless_path().components().map(|name| name.as_os_str().to_string_lossy().into_owned());
    names.fold(String::new(), |whole, name| whole + "/" + &name)
}

impl Compiled {
    /// How many pages there are.
    pub fn page_count(&self) -> usize {
        self.document.pages.len()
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
    fn a_package_file_is_named_with_slashes() {
        assert_eq!(package_path(&VirtualPath::new("src/draw.typ")), "/src/draw.typ");
        assert_eq!(package_path(&VirtualPath::new("/typst.toml")), "/typst.toml");
    }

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
