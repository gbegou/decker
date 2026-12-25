//! Sample slides, one for each layout and theme: what a picture of a layout shows, since an
//! empty slide would not tell "Title only" from "Title and content".

use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::edit::placeholder_box;
use crate::element::ElementKind;
use crate::presentation::{Container, Presentation};
use crate::slide::SlideAttrs;
use crate::text::Paragraph;
use crate::theme::Placeholder;

/// The words put in the places of a sample slide, in the language of the window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SampleWords {
    /// In a title.
    pub title: String,
    /// In a subtitle.
    pub subtitle: String,
    /// In the heading over one of two texts.
    pub heading: String,
    /// In any other place: one paragraph each.
    pub points: Vec<String>,
}

impl SampleWords {
    /// The paragraphs for a placeholder.
    fn of(&self, placeholder: &Placeholder) -> &[String] {
        match placeholder.kind() {
            "title" => std::slice::from_ref(&self.title),
            "subtitle" => std::slice::from_ref(&self.subtitle),
            "heading" => std::slice::from_ref(&self.heading),
            _ => &self.points,
        }
    }
}

/// A presentation with the settings, the themes and the layouts of another, and one slide for
/// each layout, then for each theme, with sample words in its places. The slides are named after
/// their layouts.
#[must_use]
pub fn sample_slides(of: &Presentation, words: &SampleWords) -> Presentation {
    let mut sample = Presentation::new();
    sample.meta = of.meta.clone();
    sample.settings = of.settings.clone();
    for theme in of.themes() {
        sample.push_theme(theme.clone());
    }
    for layout in of.layouts() {
        sample.push_layout(layout.clone());
    }
    let layouts = of.layouts().iter().map(|layout| &layout.name);
    for name in layouts.chain(of.themes().iter().map(|theme| &theme.name)) {
        let id = sample.push_slide(SlideAttrs { layout: Some(name.clone()), ..SlideAttrs::default() });
        let used = sample.slide(id).and_then(|slide| sample.layout_of(slide)).unwrap_or_default();
        for placeholder in used.placeholders.iter().filter(|placeholder| placeholder.rect.is_some()) {
            let (attrs, mut kind) = placeholder_box(placeholder);
            if let ElementKind::Text(text_box) = &mut kind {
                let empty = text_box.body.paragraphs.first().cloned().unwrap_or_default();
                let filled = |text: &String| Paragraph { text: Text::plain(text), ..empty.clone() };
                text_box.body.paragraphs = words.of(placeholder).iter().map(filled).collect();
            }
            sample.push_element(&Container::Slide(id), attrs, kind);
        }
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, Preset, Size, Theme};

    #[test]
    fn each_layout_and_theme_has_a_slide_with_words_in_its_places() {
        let mut presentation = Presentation::new();
        presentation.push_theme(Theme::standard("Ocean", Size::default()));
        presentation.push_layout(Layout::preset("Pair", Preset::Comparison, Size::default()));
        presentation.push_layout(Layout::preset("Blank", Preset::Blank, Size::default()));
        let word = String::from;
        let words = SampleWords {
            title: word("T"),
            subtitle: word("S"),
            heading: word("H"),
            points: vec![word("one"), word("two")],
        };
        let sample = sample_slides(&presentation, &words);
        let said = |rank: usize| -> Vec<String> {
            let texts = sample.slides()[rank].elements.iter().filter_map(|element| match &element.kind {
                ElementKind::Text(text_box) => Some(&text_box.body.paragraphs),
                _ => None,
            });
            texts.map(|all| all.iter().map(|one| one.text.to_plain()).collect::<Vec<_>>().join("/")).collect()
        };
        assert_eq!(said(0), ["T", "H", "one/two", "H", "one/two"]);
        assert!(said(1).is_empty());
        assert_eq!(said(2), ["T", "one/two"]);
        let names: Vec<_> = sample.slides().iter().map(|slide| slide.attrs.layout.as_deref()).collect();
        assert_eq!(names, [Some("Pair"), Some("Blank"), Some("Ocean")]);
    }
}
