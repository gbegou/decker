//! An open document as a PDF: the file that is exported, and what can be asked of it before.

use std::borrow::Cow;
use std::sync::Arc;

use decker_doc::Document;
use decker_typeset::{Compiled, Engine, Geometry, Moment, PdfError, PdfRequest, SymbolLinks};

use super::{ForFile, OpenDocument};
use crate::companions::read_template;
use crate::pdf_choices::PdfChoices;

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
        Some(self.pdf_and_pages(engine, choices)?.map(|(pdf, _)| pdf))
    }

    /// [`OpenDocument::pdf`], and how many pages it has.
    pub fn pdf_and_pages(&self, engine: &Engine, choices: &PdfChoices) -> Option<Result<(Vec<u8>, usize), String>> {
        let (compiled, shown) = (self.view.compiled()?, self.view.document()?);
        let changed = choices.applied_to(&self.document.meta);
        let meta = changed.as_ref().unwrap_or(&self.document.meta);
        let file = match self.for_file(choices.edition.as_deref(), choices.values.as_deref()) {
            Ok(file) => file,
            Err(why) => return Some(Err(why)),
        };
        let same_pages = self.is_as_shown(&file) && meta.hide_authors == self.document.meta.hide_authors;
        let values = file.values;
        let mut named = meta.clone();
        named.put_values(&values);
        let metadata = named.written();
        let standard = choices.standard.clone().unwrap_or_else(|| self.document.layout.output.pdf_standard.clone());
        let symbols = SymbolLinks::of(shown, &self.companions.options_for(&self.document));
        let write = |compiled: &Compiled, geometry: Option<&Geometry>, symbols: Option<&SymbolLinks>| {
            let pages = match (&choices.chapter, geometry) {
                (Some(file), Some(geometry)) => Some(pages_of_chapter(&self.document, geometry, file)?),
                _ => choices.ranks(compiled.page_count())?,
            };
            let count = pages.as_ref().map_or(compiled.page_count(), Vec::len);
            let (pages, metadata, now) = (pages.as_deref(), Some(&metadata), Moment::now());
            let asked = PdfRequest { standard: &standard, tagged: choices.tagged, pages, metadata, now, symbols };
            Ok(compiled.pdf_as(&asked).map(|pdf| (pdf, count)))
        };
        // Numbers that wait are not exported.
        if same_pages && !self.view.has_waiting_numbers() {
            match write(compiled, self.view.geometry(), symbols.as_ref()) {
                Ok(Err(PdfError::Unlinked)) => {}
                done => return Some(done.and_then(|pdf| pdf.map_err(|error| error.to_string()))),
            }
        }
        let edition = shown.in_edition(choices.edition.as_deref(), self.others().with(shown));
        let mut document = edition.unwrap_or(Cow::Borrowed(shown)).into_owned();
        let files = self.files();
        document.meta = choices.applied_to(&document.meta).unwrap_or(document.meta);
        let mut options = self.companions.options_in_file(&self.whole_in_file(&document));
        options.template = read_template(&self.folder, &self.document.layout.output.typst_template);
        options.alone = self.alone_in_file(&document);
        options.values = values;
        let document = document.as_printed();
        let symbols = SymbolLinks::of(&document, &options);
        let whole = decker_typeset::typeset(engine, &document, &files, &options).ok()?;
        let geometry = Geometry::read(&whole.compiled, &whole.written);
        Some(
            write(&whole.compiled, Some(&geometry), symbols.as_ref())
                .and_then(|pdf| pdf.map_err(|error| error.to_string())),
        )
    }

    /// Whether the pages of a file are those of the window, which shows all. They are others when the edition leaves
    /// something out, when the numbers of a block have the letter of another of its tags, and with other values.
    pub(super) fn is_as_shown(&self, file: &ForFile<'_>) -> bool {
        let has_choice =
            self.document.blocks().iter().any(|block| block.readers().conditions().any(|any| any.len() > 1));
        !has_choice && !file.document.hides_any() && *file.values == *self.options_on_pages(&self.document).values
    }

    /// What a Typst project of the document is written with. A chapter that is open alone keeps the numbers it has in
    /// the whole, and says those of the others.
    pub fn export_options(&self, file: &ForFile<'_>) -> decker_typeset::Options {
        let mut options = self.companions.options_in_file(&self.whole_in_file(&file.document));
        options.values = Arc::clone(&file.values);
        options.alone = self.alone_in_file(&file.document);
        options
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
