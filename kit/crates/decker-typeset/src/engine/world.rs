//! What Typst asks for while it compiles: the source, the files beside it, the fonts.
//!
//! Typst reads nothing by itself: it asks a `World`, and this one answers from what it was given
//! ([`Files`], the fonts of the engine). A document can therefore not read a file outside its folder,
//! nor anything on the network.

use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Coverage, Font, FontBook, FontInfo};
use typst::utils::LazyHash;
use typst::{Library, World};

use super::{Diagnostic, Engine};
use crate::files::Files;

impl Engine {
    /// What Typst reads while it compiles sources of one document.
    pub(super) fn desk<'a>(&'a self, files: &'a Files, modules: &'a [(&'a str, &'a str)]) -> Desk<'a> {
        let mut extra = files.fonts();
        let of_document: Vec<FontInfo> = extra.iter().map(|font| font.info().clone()).collect();
        let mut others = of_document.clone();
        for (font, info) in self.borrowed().fonts() {
            let mut info = info.clone();
            if !of_document.is_empty() {
                // A font of the document comes before one of the computer.
                let has = |letter: &u32| of_document.iter().any(|own| own.coverage.contains(*letter));
                info.coverage = Coverage::from_vec(info.coverage.iter().filter(|letter| !has(letter)).collect());
            }
            extra.push(font.clone());
            others.push(info);
        }
        let book = (!others.is_empty()).then(|| {
            let mut book = (*self.book).clone();
            others.into_iter().for_each(|info| book.push(info));
            LazyHash::new(book)
        });
        Desk { engine: self, files, modules, extra, book }
    }
}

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
    /// The fonts of the document's `fonts/` folder, which come after the engine's, then those
    /// borrowed from the computer.
    extra: Vec<Font>,
    /// The list of all the fonts, when there are others than the engine's.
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
        let found = self.desk.files.read(path).ok_or_else(|| FileError::NotFound(path.into()))?;
        let is_svg = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
        Ok(if is_svg { crate::svg_letters::with_stand_ins(found) } else { found })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_file_is_named_with_slashes() {
        assert_eq!(package_path(&VirtualPath::new("src/draw.typ")), "/src/draw.typ");
        assert_eq!(package_path(&VirtualPath::new("/typst.toml")), "/typst.toml");
    }
}
