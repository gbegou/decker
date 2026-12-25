//! The source of what is open, as the Source panel shows it: a text, and where each thing of the
//! pages is in it, so that the panel follows the cursor and a click in it moves the page.

use std::collections::BTreeSet;
use std::ops::Range;

use decker_doc::BlockId;
use decker_slides::{ElementId, SlideId, SlidesPdf};
use decker_typeset::Engine;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{OpenDocument, OpenPresentation};

/// Which source of a document or a presentation is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum SourceForm {
    /// The text of its file: Markdown for a document, TOML for a presentation.
    #[default]
    Decker,
    /// What the Typst export writes in `main.typ`.
    Typst,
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

/// Said while there is nothing yet to take the fonts and the refused blocks from.
const NO_PAGES: &str = "The pages are not ready yet.";

impl OpenDocument {
    /// The source of the document in the form asked, with the place of each block.
    ///
    /// # Errors
    ///
    /// A sentence for the person: the document cannot be written, or has no pages yet.
    pub fn source_view(&self, engine: &Engine, form: SourceForm) -> Result<SourceView, String> {
        let mut view = self.view_without_files(engine, form)?;
        view.files = self.files_of(&view);
        Ok(view)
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
            // A block that Typst refused is not in its source.
            let of_it = || view.places.iter().filter(|place| place.block.is_some_and(|block| blocks.contains(&block)));
            let ends = (of_it().map(|place| place.start).min(), of_it().map(|place| place.end).max());
            if let (Some(start), Some(end)) = ends {
                files.push(SourceFile { file: chapter.file.to_string(), start, end });
            }
        }
        files
    }

    /// As [`OpenDocument::source_view`], without its files.
    fn view_without_files(&self, engine: &Engine, form: SourceForm) -> Result<SourceView, String> {
        match form {
            SourceForm::Decker => match self.names_of_files() {
                Some((file, main)) => decker_doc::format::write_chapter_alone_placed(self.document(), file, &main),
                None => decker_doc::format::write_placed(self.document()),
            }
            .map(|(text, places)| SourceView::of_blocks(text, places))
            .map_err(|error| error.to_string()),
            SourceForm::Typst => {
                let typeset = self.view().typeset().ok_or(NO_PAGES)?;
                let options = self.companions().options(&self.document().meta.language);
                let (text, places) = decker_typeset::source_to_show(engine, typeset, self.document(), &options);
                Ok(SourceView::of_blocks(text, places))
            }
        }
    }
}

impl OpenPresentation {
    /// The source of the presentation in the form asked, with the place of each slide and
    /// element. The Typst source is that of the handout, as in the export.
    ///
    /// # Errors
    ///
    /// As [`OpenDocument::source_view`].
    pub fn source_view(&self, engine: &Engine, form: SourceForm) -> Result<SourceView, String> {
        match form {
            SourceForm::Decker => decker_slides::format::write_placed(self.presentation())
                .map(|(text, places)| SourceView::of_slides(text, places))
                .map_err(|error| error.to_string()),
            SourceForm::Typst => {
                let typeset = self.last_typeset().ok_or(NO_PAGES)?;
                let (_, options) = self.typesetting_of(SlidesPdf::Handout);
                let shown = decker_typeset::slides_source_to_show(engine, typeset, self.presentation(), &options);
                // What a layout puts on a slide is not on that slide to select: it is of the slide.
                let presentation = self.presentation();
                let own = |place: &Option<ElementId>| place.is_none_or(|id| presentation.is_on_a_slide(id));
                let places = shown.1.into_iter().filter(|(_, element, _)| own(element)).collect();
                Ok(SourceView::of_slides(shown.0, places))
            }
        }
    }
}
