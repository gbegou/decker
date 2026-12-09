//! Variables in the texts of themes and layouts: `{{slide}} / {{slides}}` in a footer,
//! `{{section}}` before a title.
//!
//! An element of a theme or a layout is drawn on many slides; what it says can depend on
//! the slide. Its texts (and the prefix of a placeholder) are written with these names
//! between double braces, filled in for each slide as it is typeset:
//!
//! | Name | Is |
//! |---|---|
//! | `slide` | the number of the slide, from 1, among the slides of the output; empty on a draft |
//! | `slides` | how many slides the output has |
//! | `section`, `subsection` | the section and the subsection the slide is in |
//! | `title` | the title of the slide ([`decker_slides::Slide::title`]) |
//! | `presentation` | the title of the presentation |
//! | `date` | the date of the presentation's title block |
//!
//! A name decker does not know is left as it is written, braces included, so that a
//! mistake shows on the slide. The date is the one the presentation gives, never the
//! day it is typeset on: a PDF made twice is the same.
//!
//! The numbers count the slides of the output being made ([`Options::output`]): talk
//! numbers in the talk, handout numbers in the handout, so a slide may have two. The
//! editor's pages (no output) show a slide's talk number when it is in the talk, else
//! its handout number, with the count of that output; a draft has no number, and the
//! count of the talk.
//!
//! [`Options::output`]: super::Options::output

use decker_slides::{editor_output, slide_count, slide_number, Output, Presentation};
use decker_text::{Inline, InlineKind, Text};

/// The values of the variables for one slide.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Variables {
    /// The number of the slide, from 1, in its output; 0 for none (a draft).
    pub slide: usize,
    /// How many slides the output has.
    pub slides: usize,
    /// The section the slide is in; empty for none.
    pub section: String,
    /// The subsection the slide is in; empty for none.
    pub subsection: String,
    /// The title of the slide.
    pub title: String,
    /// The title of the presentation, without its styles.
    pub presentation: String,
    /// The date of the presentation.
    pub date: String,
}

impl Variables {
    /// The values for the slide of a rank (from 0) of a presentation, in an output; with
    /// `None`, as the editor shows it (see the top of this module).
    pub fn of(presentation: &Presentation, index: usize, output: Option<Output>) -> Variables {
        let (section, subsection) = presentation.section_of(index);
        let slides = presentation.slides();
        let visibility = slides.get(index).map(|slide| slide.attrs.visibility).unwrap_or_default();
        let numbered = output.or_else(|| editor_output(visibility));
        Variables {
            slide: numbered.and_then(|output| slide_number(slides, index, output)).unwrap_or(0),
            slides: slide_count(slides, numbered.unwrap_or(Output::Talk)),
            section: section.unwrap_or_default().to_string(),
            subsection: subsection.unwrap_or_default().to_string(),
            title: presentation.slides().get(index).map(decker_slides::Slide::title).unwrap_or_default(),
            presentation: presentation.meta.title.to_plain(),
            date: presentation.meta.date.clone(),
        }
    }

    /// The value of a variable; `None` for a name decker does not know.
    fn value(&self, name: &str) -> Option<String> {
        match name.trim() {
            // 0 is no number: the slide is a draft, or not in the output.
            "slide" if self.slide == 0 => Some(String::new()),
            "slide" => Some(self.slide.to_string()),
            "slides" => Some(self.slides.to_string()),
            "section" => Some(self.section.clone()),
            "subsection" => Some(self.subsection.clone()),
            "title" => Some(self.title.clone()),
            "presentation" => Some(self.presentation.clone()),
            "date" => Some(self.date.clone()),
            _ => None,
        }
    }

    /// A string with each `{{name}}` it holds replaced by its value.
    ///
    /// ```
    /// use decker_typeset::slides::Variables;
    ///
    /// let variables = Variables { slide: 3, slides: 12, ..Variables::default() };
    /// assert_eq!(variables.fill("{{slide}} / {{slides}}"), "3 / 12");
    /// assert_eq!(variables.fill("{{nothing}} {{slide"), "{{nothing}} {{slide");
    /// ```
    pub fn fill(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        // Each turn copies what comes before the next `{{`, then the value of what is
        // between the braces (or the braces themselves, for a name not known).
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find("}}") else {
                // An opening without its end: the rest is copied as it is.
                out.push_str(&rest[start..]);
                return out;
            };
            match self.value(&after[..end]) {
                Some(value) => out.push_str(&value),
                None => out.push_str(&rest[start..start + 2 + end + 2]),
            }
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        out
    }

    /// A text with the variables of its characters filled in. Only characters of one
    /// style can hold a variable: `{{sl*ide*}}` is not one.
    pub fn text(&self, text: &Text) -> Text {
        let inlines = text.inlines().iter().map(|inline| match &inline.kind {
            InlineKind::Run(run) if run.text.contains("{{") => {
                let mut filled = run.clone();
                filled.text = self.fill(&run.text);
                Inline { kind: InlineKind::Run(filled), ..inline.clone() }
            }
            _ => inline.clone(),
        });
        Text::from_inlines(inlines.collect())
    }
}
