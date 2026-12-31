//! An open document as a PDF: the file that is exported, and what can be asked of it before.

use std::borrow::Cow;

use decker_doc::{Document, Letters, Printed, WrittenMetadata};
use decker_typeset::{Compiled, Engine, Geometry, Moment, PdfError, PdfRequest, SymbolLinks};

use super::OpenDocument;
use crate::companions::read_template;
use crate::pdf_choices::PdfChoices;
use crate::places::Places;

/// The pages a chapter kept in a file is on, counted from 0. `name` is one a person gives it, as
/// [`Document::chapter_file_named`] takes them.
fn pages_of_chapter(document: &Document, geometry: &Geometry, name: &str) -> Result<Vec<usize>, String> {
    let file = document.chapter_file_named(name);
    let found = document.chapter_files().into_iter().find(|one| !one.unread && Some(one.file) == file);
    let found = found.ok_or_else(|| format!("{name} is not a chapter of this document."))?;
    let spots = document.blocks()[found.blocks].iter().filter_map(|block| geometry.block(block.id));
    let pages: Vec<usize> = spots.flat_map(|spot| spot.boxes.iter().map(|spot| spot.page)).collect();
    match (pages.iter().min(), pages.iter().max()) {
        (Some(first), Some(last)) => Ok((*first..=*last).collect()),
        _ => Err(format!("The chapter in {name} is on no page.")),
    }
}

/// A PDF of a document, made.
#[derive(Debug, Clone)]
pub struct BuiltPdf {
    /// The file.
    pub pdf: Vec<u8>,
    /// How many pages it has.
    pub pages: usize,
    /// On which pages the chapters of its edition are: see [`OpenDocument::keep_build`].
    pub(super) places: Option<Places>,
}

/// What a PDF is written with, whichever pages it is made from.
struct Writing<'a> {
    /// The document, as its edition has it.
    document: &'a Document,
    /// What was chosen for the file.
    choices: &'a PdfChoices,
    /// What the file says of itself.
    metadata: WrittenMetadata,
    /// The standard it meets.
    standard: &'a str,
}

impl Writing<'_> {
    /// Writes these pages. What the inner answer says may be put right by other pages.
    fn written(
        &self,
        compiled: &Compiled,
        geometry: &Geometry,
        symbols: Option<&SymbolLinks>,
    ) -> Result<Result<BuiltPdf, PdfError>, String> {
        let ranks = match &self.choices.chapter {
            Some(file) => Some(pages_of_chapter(self.document, geometry, file)?),
            None => self.choices.ranks(compiled.page_count())?,
        };
        let pages = ranks.as_ref().map_or(compiled.page_count(), Vec::len);
        let asked = PdfRequest {
            standard: self.standard,
            tagged: self.choices.tagged,
            pages: ranks.as_deref(),
            metadata: Some(&self.metadata),
            now: Moment::now(),
            symbols,
        };
        let places = || Places::of(self.document, compiled, geometry);
        Ok(compiled.pdf_as(&asked).map(|pdf| BuiltPdf { pdf, pages, places: places() }))
    }
}

impl OpenDocument {
    /// The document as PDF, from the pages as last typeset (so call
    /// [`OpenDocument::refresh`] first), as the document says and `choices` changes.
    /// `None` when there are no pages: nothing was typeset yet, or Typst refused the
    /// document.
    ///
    /// Pages typeset a chapter at a time give the same file. Only when a link in them leads
    /// nowhere is the document typeset again as one, which takes some seconds when it is long.
    ///
    /// Nor are the pages those shown when the authors are hidden for this file only, when the edition leaves
    /// something out, or when the values are those of another file.
    pub fn pdf(&self, engine: &Engine, choices: &PdfChoices) -> Option<Result<Vec<u8>, String>> {
        Some(self.pdf_and_pages(engine, choices)?.map(|built| built.pdf))
    }

    /// [`OpenDocument::pdf`], with what the command line needs to know of its pages.
    pub fn pdf_and_pages(&self, engine: &Engine, choices: &PdfChoices) -> Option<Result<BuiltPdf, String>> {
        let (compiled, shown) = (self.view.compiled()?, self.view.document()?);
        let meta = choices.applied_to(&shown.meta);
        // A copy, only when something is chosen for this file alone.
        let shown = meta.map_or(Cow::Borrowed(shown), |meta| {
            let mut shown = shown.clone();
            shown.meta = meta;
            Cow::Owned(shown)
        });
        let printed = match self.printed(&shown, choices.copied(), None) {
            Ok(printed) => printed,
            Err(why) => return Some(Err(why)),
        };
        let mut named = choices.applied_to(&self.document.meta).unwrap_or_else(|| self.document.meta.clone());
        named.put_values(printed.values());
        let writing = Writing {
            document: printed.with_names(),
            choices,
            metadata: named.written(),
            standard: choices.standard.as_deref().unwrap_or(&self.document.layout.output.pdf_standard),
        };
        let same_pages = shown.meta.hide_authors == self.document.meta.hide_authors && self.is_as_shown(&printed);
        // Numbers that wait are not exported.
        if let Some(geometry) = self.view.geometry().filter(|_| same_pages && !self.view.has_waiting_numbers()) {
            let symbols = SymbolLinks::of(&shown, &self.companions.options_for(&self.document));
            match writing.written(compiled, geometry, symbols.as_ref()) {
                Ok(Err(PdfError::Unlinked)) => {}
                done => return Some(done.and_then(|pdf| pdf.map_err(|error| error.to_string()))),
            }
        }
        let mut options = self.export_options(&printed);
        options.template = read_template(&self.folder, &self.document.layout.output.typst_template);
        let document = printed.with_names();
        let symbols = SymbolLinks::of(document, &options);
        let whole = decker_typeset::typeset(engine, document, &self.files(), &options).ok()?;
        let geometry = Geometry::read(&whole.compiled, &whole.written);
        let done = writing.written(&whole.compiled, &geometry, symbols.as_ref());
        Some(done.and_then(|pdf| pdf.map_err(|error| error.to_string())))
    }

    /// Whether the pages of a file are those of the window, which shows all. They are others when the edition leaves
    /// something out, when the numbers of a block have the letter of another of its tags, and with other values.
    fn is_as_shown(&self, printed: &Printed<'_, Document>) -> bool {
        let letters = || {
            let (before, after) = printed.around();
            let document = printed.with_names();
            let window = Letters::of(self.others().with(&self.document), &self.document.meta);
            window == Letters::of(before.iter().chain(document.blocks()).chain(after), &document.meta)
        };
        let on_pages = self.options_on_pages(&self.document);
        let has_same_numbers =
            || *printed.values() == on_pages.values && *printed.by_exercise() == on_pages.by_exercise;
        !printed.has_less() && has_same_numbers() && letters()
    }

    /// What a Typst project of a file is written with. A chapter that is open alone keeps the numbers it has in
    /// the whole, and says those of the others.
    pub fn export_options(&self, printed: &Printed<'_, Document>) -> decker_typeset::Options {
        decker_typeset::Options { alone: self.alone_in_file(printed), ..self.companions.options_in_file(printed) }
    }

    /// On how many pages the chapter kept in `file` is, as last typeset.
    ///
    /// # Errors
    ///
    /// A sentence, when it is not a chapter of the document or is on no page.
    pub fn pages_of_chapter(&self, file: &str) -> Result<usize, String> {
        let geometry = self.view.geometry().ok_or("The document has no pages.")?;
        Ok(pages_of_chapter(&self.document, geometry, file)?.len())
    }

    /// The words a PDF would give to a displayed formula of this document; `None` for one that
    /// Typst refuses.
    pub fn say_formula(&self, engine: &Engine, source: &str) -> Option<String> {
        self.companions.say_formula(engine, &self.folder, &self.document.meta.language, source)
    }
}
