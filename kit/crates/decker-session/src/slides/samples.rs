//! The pictures of the layouts and the themes of a presentation, to choose one by what it looks
//! like: each the page of a sample slide that uses it ([`decker_slides::sample_slides`]).
//!
//! What they need is copied on the presentation's thread ([`OpenPresentation::layout_samples`]),
//! and typeset away from it: a design with large pictures does not keep the keys waiting.

use decker_slides::{sample_slides, Presentation, SampleWords};
use decker_typeset::slides::{typeset, Options, Pages};
use decker_typeset::{Engine, Files};
use serde::Serialize;
use ts_rs::TS;

use super::OpenPresentation;
use crate::view::{page, PageView};

/// The picture of a layout, or of a theme used as one.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct LayoutPicture {
    /// Its name: a layout and a theme never have the same.
    pub name: String,
    /// The page; `None` when it could not be typeset.
    pub page: Option<PageView>,
}

/// The sample slides of a presentation, with all that is needed to typeset them.
#[derive(Debug)]
pub struct LayoutSamples {
    /// One slide a layout.
    presentation: Presentation,
    /// The files Typst may read.
    files: Files,
    /// What the typesetter is told.
    options: Options,
}

impl OpenPresentation {
    /// A sample slide for each layout and theme, to typeset on any thread.
    pub fn layout_samples(&self, words: &SampleWords) -> LayoutSamples {
        let (files, options) = self.typesetting();
        let options = Options { pages: Pages::Slides, ..options };
        LayoutSamples { presentation: sample_slides(&self.presentation, words), files, options }
    }
}

impl LayoutSamples {
    /// Typesets the slides: a picture for each layout and theme, in their order.
    pub fn pictures(&self, engine: &Engine) -> Vec<LayoutPicture> {
        let done = typeset(engine, &self.presentation, &self.files, &self.options).ok();
        let picture = |(rank, name): (usize, String)| LayoutPicture {
            name,
            page: done.as_ref().and_then(|done| page(&done.compiled, rank)),
        };
        let names = self.presentation.slides().iter().map(|slide| slide.attrs.layout.clone().unwrap_or_default());
        names.enumerate().map(picture).collect()
    }
}
