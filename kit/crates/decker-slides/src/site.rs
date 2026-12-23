//! The texts of a presentation, one by one, with a name for each.
//!
//! Spell checking and find and replace go through every text a talk is made of: those of the
//! elements of its slides (paragraphs, cells, captions; groups opened) and the speaker notes.
//! Layouts and themes are left out: they hold the words of a template, not of a talk.

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementId, ElementKind, Part};
use crate::presentation::Presentation;
use crate::slide::SlideId;

/// Which text of a slide: a text of one of its elements, or its speaker notes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum SlideSite {
    /// A paragraph, a cell or a caption of an element.
    Element {
        /// The element.
        element: ElementId,
        /// Which of its texts.
        part: Part,
    },
    /// The speaker notes of a slide.
    Notes {
        /// The slide.
        slide: SlideId,
    },
}

/// One text of a presentation, lent, with where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteText<'a> {
    /// The slide it is on.
    pub slide: SlideId,
    /// Which of its texts.
    pub site: SlideSite,
    /// The text.
    pub text: &'a Text,
    /// The language its element has of its own.
    pub language: Option<&'a str>,
}

impl Presentation {
    /// Every text of the slides in reading order: slide by slide, the elements as they are
    /// listed, each element's texts in order, the notes last.
    pub fn texts(&self) -> Vec<SiteText<'_>> {
        let mut texts = Vec::new();
        for slide in self.slides() {
            collect(slide.id, &slide.elements, &mut texts);
            let site = SlideSite::Notes { slide: slide.id };
            texts.push(SiteText { slide: slide.id, site, text: &slide.notes, language: None });
        }
        texts
    }

    /// The text a site names, with the language its element has of its own.
    pub fn text_at(&self, site: &SlideSite) -> Option<(&Text, Option<&str>)> {
        match site {
            SlideSite::Element { element, part } => {
                let found = self.element(*element)?;
                Some((found.kind.text(part)?, found.attrs.language.as_deref()))
            }
            SlideSite::Notes { slide } => Some((&self.slide(*slide)?.notes, None)),
        }
    }
}

/// Adds the texts of a list of elements of a slide, groups opened.
fn collect<'a>(slide: SlideId, elements: &'a [Element], texts: &mut Vec<SiteText<'a>>) {
    for element in elements {
        for part in element.kind.parts() {
            if let Some(text) = element.kind.text(&part) {
                let site = SlideSite::Element { element: element.id, part };
                texts.push(SiteText { slide, site, text, language: element.attrs.language.as_deref() });
            }
        }
        if let ElementKind::Group(group) = &element.kind {
            collect(slide, &group.elements, texts);
        }
    }
}
