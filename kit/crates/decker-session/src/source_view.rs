//! The source of what is open, as the Source panel shows it: a text, and where each thing of the
//! pages is in it, so that the panel follows the cursor and a click in it moves the page.

use std::collections::BTreeSet;
use std::ops::Range;

use decker_doc::{Audience, BlockId, EVERYTHING};
use decker_slides::{ElementId, SlideId, SlidesPages};
use decker_typeset::Engine;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CopyOf, OpenDocument, OpenPresentation};

/// Which source of a document or a presentation is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum SourceForm {
    /// The text of its file: Markdown for a document, TOML for a presentation.
    #[default]
    Decker,
    /// What the Typst export writes in `main.typ`.
    Typst,
    /// What the LaTeX export of a document writes in `main.tex`, and in the files of its chapters.
    Latex,
}

/// A source, and where everything is in it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct SourceView {
    /// The text.
    pub text: String,
    /// Where each block, slide and element is, in the order of the text.
    pub places: Vec<SourcePlace>,
    /// The files the text is kept in: that of the document first, which has all that is in no
    /// other, then one for each chapter that has its own. Empty when there is one file.
    pub files: Vec<SourceFile>,
}

/// The stretch of a source that is kept in one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct SourceFile {
    /// The name of the file, from the folder of the document.
    pub file: String,
    /// Where the stretch starts, counted as [`SourcePlace::start`].
    pub start: usize,
    /// Where it ends, counted the same.
    pub end: usize,
}

/// The place of a block of a document, of a slide, or of an element of a slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct SourcePlace {
    /// The block; `None` in a presentation.
    pub block: Option<BlockId>,
    /// The slide; `None` in a document.
    pub slide: Option<SlideId>,
    /// The element of the slide; `None` for the slide itself.
    pub element: Option<ElementId>,
    /// Where it starts, counted as a window counts the letters of a text (in UTF-16 units).
    pub start: usize,
    /// Where it ends, counted the same.
    pub end: usize,
}

impl SourceView {
    /// A text with the places of blocks, in bytes.
    fn of_blocks(text: String, places: Vec<(BlockId, Range<usize>)>) -> SourceView {
        let place = |(block, range)| (Some(block), None, None, range);
        SourceView::new(text, places.into_iter().map(place))
    }

    /// A text with the places of slides and elements, in bytes.
    fn of_slides(text: String, places: Vec<(SlideId, Option<ElementId>, Range<usize>)>) -> SourceView {
        let place = |(slide, element, range)| (None, Some(slide), element, range);
        SourceView::new(text, places.into_iter().map(place))
    }

    /// A text with places in bytes, counted again as a window does.
    fn new(text: String, places: impl Iterator<Item = InBytes>) -> SourceView {
        // The places are nearly in order: each is counted from the one before.
        let (mut last, mut units) = (0, 0);
        let mut counted = |at: usize| {
            if at < last {
                (last, units) = (0, 0);
            }
            units += text[last..at].chars().map(char::len_utf16).sum::<usize>();
            last = at;
            units
        };
        let places = places
            .map(|(block, slide, element, range)| {
                let start = counted(range.start);
                SourcePlace { block, slide, element, start, end: counted(range.end) }
            })
            .collect();
        SourceView { text, places, files: Vec::new() }
    }
}

/// What is at a place, and the place in bytes.
type InBytes = (Option<BlockId>, Option<SlideId>, Option<ElementId>, Range<usize>);

/// A text, and the place of each block in it in bytes.
type Placed = (String, Vec<(BlockId, Range<usize>)>);

/// Said when the LaTeX of what has none is asked for. No window offers it.
const NO_LATEX: &str = "There is no LaTeX source for this.";

/// Said while there is nothing yet to take the fonts and the refused blocks from.
const NO_PAGES: &str = "The pages are not ready yet.";

impl OpenDocument {
    /// The source of the document in the form asked, with the place of each block. The Typst source has only what the
    /// edition `viewed` shows, and everything without one; that of decker is the file, with everything.
    ///
    /// # Errors
    ///
    /// A sentence for the person: the document cannot be written, or has no pages yet. The LaTeX is refused:
    /// what writes it is not known here, and gives it to [`OpenDocument::view_of`].
    pub fn source_view(&self, engine: &Engine, form: SourceForm, viewed: Option<&str>) -> Result<SourceView, String> {
        let (text, places) = self.source_placed(engine, form, viewed)?;
        Ok(self.view_of(text, places))
    }

    /// A source of the document written elsewhere, with the place of each block in bytes, as the panel takes
    /// it.
    pub fn view_of(&self, text: String, places: Vec<(BlockId, Range<usize>)>) -> SourceView {
        let mut view = SourceView::of_blocks(text, places);
        view.files = self.files_of(&view);
        view
    }

    /// The files a source of the document is kept in: see [`SourceView::files`].
    fn files_of(&self, view: &SourceView) -> Vec<SourceFile> {
        let chapters = self.document().chapter_files();
        if let Some(file) = self.chapter_alone() {
            let end = view.text.encode_utf16().count();
            return vec![SourceFile { file: file.to_string(), start: 0, end }];
        }
        if chapters.is_empty() {
            return Vec::new();
        }
        let main = self.folder().file().file_name().map(|name| name.to_string_lossy().into_owned());
        let whole = view.text.encode_utf16().count();
        let mut files = vec![SourceFile { file: main.unwrap_or_default(), start: 0, end: whole }];
        for chapter in chapters {
            let blocks: BTreeSet<BlockId> =
                self.document().blocks()[chapter.blocks].iter().map(|block| block.id).collect();
            // A block that Typst refused is not in its source, nor one that LaTeX has nothing for.
            let of_it = || view.places.iter().filter(|place| place.block.is_some_and(|block| blocks.contains(&block)));
            let ends = (of_it().map(|place| place.start).min(), of_it().map(|place| place.end).max());
            if let (Some(start), Some(end)) = ends {
                files.push(SourceFile { file: chapter.file.to_string(), start, end });
            }
        }
        files
    }

    /// The text of [`OpenDocument::source_view`], and the place of each block in bytes.
    fn source_placed(&self, engine: &Engine, form: SourceForm, viewed: Option<&str>) -> Result<Placed, String> {
        match form {
            SourceForm::Decker => match self.names_of_files() {
                Some((file, main)) => decker_doc::format::write_chapter_alone_placed(self.document(), file, &main),
                None => decker_doc::format::write_placed(self.document()),
            }
            .map_err(|error| error.to_string()),
            SourceForm::Typst => {
                let typeset = self.view().typeset().ok_or(NO_PAGES)?;
                if viewed.is_none_or(|edition| edition == EVERYTHING) {
                    let options = self.options_on_pages(self.document());
                    return Ok(decker_typeset::source_to_show(engine, typeset, self.document(), &options));
                }
                let printed = self.for_file(CopyOf { edition: viewed, values: None }, None)?;
                let options = self.export_options(&printed);
                Ok(decker_typeset::source_to_show(engine, typeset, printed.with_names(), &options))
            }
            SourceForm::Latex => Err(NO_LATEX.to_string()),
        }
    }
}

impl OpenPresentation {
    /// The source of the presentation in the form asked, with the place of each slide and
    /// element. The Typst source has the slides of the edition `viewed`, one page each, and every slide without one.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::source_view`].
    pub fn source_view(&self, engine: &Engine, form: SourceForm, viewed: Option<&str>) -> Result<SourceView, String> {
        match form {
            SourceForm::Decker => decker_slides::format::write_placed(self.presentation())
                .map(|(text, places)| SourceView::of_slides(text, places))
                .map_err(|error| error.to_string()),
            SourceForm::Typst => {
                let typeset = self.last_typeset().ok_or(NO_PAGES)?;
                let printed =
                    self.for_file(Audience::Reads, CopyOf { edition: viewed.or(Some(EVERYTHING)), values: None })?;
                let options = self.export_options(&printed, SlidesPages::Slides).1;
                let shown = decker_typeset::slides_source_to_show(engine, typeset, printed.with_names(), &options);
                // What a layout puts on a slide is not on that slide to select: it is of the slide.
                let presentation = self.presentation();
                let own = |place: &Option<ElementId>| place.is_none_or(|id| presentation.is_on_a_slide(id));
                let places = shown.1.into_iter().filter(|(_, element, _)| own(element)).collect();
                Ok(SourceView::of_slides(shown.0, places))
            }
            SourceForm::Latex => Err(NO_LATEX.to_string()),
        }
    }
}
