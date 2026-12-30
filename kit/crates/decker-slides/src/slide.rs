//! Slides: their elements, their speaker notes, and what each slide may have.

use decker_layout::unread::Unread;
use decker_text::{Paint, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementKind, Part};

/// The identity of a slide while the presentation is open; not saved, like
/// [`crate::ElementId`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
pub struct SlideId(pub u64);

/// How a slide comes in after the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Effect {
    /// At once.
    #[default]
    Cut,
    /// The old slide fades into the new.
    Fade,
    /// The new slide pushes the old one out.
    Push,
}

/// How a slide comes in.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Transition {
    /// The effect.
    pub effect: Effect,
    /// How long it takes, in seconds.
    pub duration: f64,
}

/// What any slide may have, apart from its elements and notes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SlideAttrs {
    /// A name of the person's choosing; empty for none. It is the slide's title in lists
    /// when given (see [`Slide::title`]).
    pub name: String,
    /// The layout it uses (or a theme, used as a layout), by name; `None` for none.
    pub layout: Option<String>,
    /// The slide starts a section of this name: PDF bookmarks, PowerPoint's sections, the
    /// outline, the presenter's view.
    pub section: Option<String>,
    /// The slide starts a subsection of this name.
    pub subsection: Option<String>,
    /// Its background color; `None` for its layout's.
    pub background: Option<Paint>,
    /// How it comes in.
    pub transition: Transition,
    /// The tags of the editions it is in, as for a block of a document; none for all of them. The talk shows `talk`,
    /// the handout `handout`, and no edition `draft` (see [`crate::Output`]).
    #[serde(default)]
    pub only: Vec<String>,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// A slide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Slide {
    /// Its identity.
    pub id: SlideId,
    /// What any slide may have.
    pub attrs: SlideAttrs,
    /// Its elements, the first at the back.
    pub elements: Vec<Element>,
    /// What the speaker means to say, shown in the presenter's view. Its paragraphs are
    /// separated by line breaks.
    pub notes: Text,
}

impl Slide {
    /// How many clicks the slide takes before the next one comes.
    pub fn last_step(&self) -> u32 {
        self.elements.iter().map(Element::last_step).max().unwrap_or(0)
    }

    /// The slide's title, for a list of slides: its name, else the first line of text of
    /// its title placeholder, else of its first text box.
    pub fn title(&self) -> String {
        if !self.attrs.name.is_empty() {
            return self.attrs.name.clone();
        }
        let is_title = |element: &&Element| match &element.kind {
            ElementKind::Text(text_box) => text_box.placeholder.as_deref() == Some("title"),
            _ => false,
        };
        let title = self.elements.iter().find(is_title);
        let texts = title.into_iter().chain(&self.elements);
        // The first paragraph that has something in it, of the title first.
        for element in texts {
            let mut at = 0;
            while let Some(text) = element.kind.text(&Part::Paragraph(at)) {
                let line = text.to_words();
                if !line.trim().is_empty() {
                    return line.trim().to_string();
                }
                at += 1;
            }
        }
        String::new()
    }
}
