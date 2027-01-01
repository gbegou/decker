//! Slides made for a purpose: an outline of the sections, the start of a section, the list
//! of references. Each is an ordinary slide of a layout, its title filled in and its body
//! replaced by the element of its purpose, so that it is edited like any other slide.

use decker_science::words::{credits_word, outline_word, references_word};
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{add_slide, EditError};
use crate::element::{ElementAttrs, ElementKind};
use crate::geometry::Rect;
use crate::kinds::{Credits, Outline, References, SymbolList, TextBox};
use crate::operation::{Operation, Transaction};
use crate::presentation::Presentation;
use crate::slide::{Slide, SlideId};
use crate::text::{Paragraph, TextBody};

/// What a slide made for a purpose holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum NewSlide {
    /// An outline of the sections, the slide's own section stressed: put one before each
    /// section and it follows the talk.
    Outline,
    /// The first slide of a section of this name: the slide starts the section, and its
    /// title says it. Without a name it is "New section" in the language of the presentation.
    Section(String),
    /// The list of the entries the presentation cites, titled "References" in the language of the presentation.
    References,
    /// The list of the credits of the pictures, titled "Picture credits" in that language.
    Credits,
    /// The list of the notations the slides use, titled "Symbols" in that language.
    Symbols,
}

/// The rectangle of a kind of placeholder (`title`, `body`) on a slide: its layout's,
/// else its theme's, else a place that suits a slide of its size.
fn placeholder_rect(presentation: &Presentation, slide: &Slide, kind: &str) -> Rect {
    let layout = presentation.layout_of(slide);
    let own = layout.as_ref().and_then(|layout| layout.placeholders.iter().find(|one| one.kind() == kind));
    let theme = layout.as_ref().and_then(|layout| presentation.theme(layout.theme.as_deref()?));
    let rect = own.and_then(|one| one.rect).or_else(|| theme?.placeholder_for(kind)?.rect);
    let size = presentation.settings.size;
    let [x, y, width, height] = if kind == "title" { [0.06, 0.05, 0.88, 0.14] } else { [0.08, 0.22, 0.84, 0.68] };
    rect.unwrap_or_else(|| Rect::new(x * size.width, y * size.height, width * size.width, height * size.height))
}

/// The kind of the placeholder a text box fills (`title`, `body`), if any: its name
/// without the number at its end.
fn placeholder_kind(kind: &ElementKind) -> Option<String> {
    let ElementKind::Text(text_box) = kind else { return None };
    let name = text_box.placeholder.as_deref()?;
    Some(name.trim_end_matches(|c: char| c.is_ascii_digit()).to_string())
}

/// What a slide made for a purpose is titled, in the language of the presentation, and the element of its purpose.
fn purpose(slide: &mut Slide, what: &NewSlide, language: &str) -> (String, Option<ElementKind>) {
    match what {
        NewSlide::Outline => (outline_word(language).to_string(), Some(ElementKind::Outline(Outline::default()))),
        NewSlide::Section(name) => {
            let name = if name.is_empty() { &decker_layout::words(language).new_section } else { name };
            slide.attrs.section = Some(name.clone());
            (name.clone(), None)
        }
        NewSlide::References => {
            (references_word(language).to_string(), Some(ElementKind::References(References::default())))
        }
        NewSlide::Credits => (credits_word(language).to_string(), Some(ElementKind::Credits(Credits::default()))),
        NewSlide::Symbols => {
            (decker_layout::words(language).symbols.clone(), Some(ElementKind::Symbols(SymbolList::default())))
        }
    }
}

/// Fills a new slide for its purpose: its title box says it (one is made where the
/// layout or theme puts a title when the layout gave none), and the first body becomes
/// the outline or the references.
fn fill(presentation: &mut Presentation, slide: &mut Slide, what: &NewSlide) {
    let (title, content) = purpose(slide, what, &presentation.meta.language);
    let titled = vec![Paragraph { text: Text::plain(&title), ..Paragraph::default() }];
    let kinds: Vec<Option<String>> = slide.elements.iter().map(|element| placeholder_kind(&element.kind)).collect();
    let mut body = None;
    let mut has_title = false;
    for (element, kind) in slide.elements.iter_mut().zip(&kinds) {
        match (kind.as_deref(), &mut element.kind) {
            (Some("title"), ElementKind::Text(text_box)) => {
                text_box.body.paragraphs.clone_from(&titled);
                has_title = true;
            }
            (Some("body"), _) if body.is_none() => body = Some((element.id, element.attrs.rect)),
            _ => {}
        }
    }
    if !has_title {
        let rect = placeholder_rect(presentation, slide, "title");
        let text_box = TextBox {
            placeholder: Some("title".to_string()),
            body: TextBody { paragraphs: titled, ..TextBody::default() },
            ..TextBox::default()
        };
        let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        slide.elements.insert(0, presentation.new_element(attrs, ElementKind::Text(text_box)));
    }
    let Some(content) = content else { return };
    let rect = body.map_or_else(|| placeholder_rect(presentation, slide, "body"), |(_, rect)| rect);
    slide.elements.retain(|element| Some(element.id) != body.map(|(id, _)| id));
    let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
    slide.elements.push(presentation.new_element(attrs, content));
}

/// A new slide for a purpose at a rank, using a layout (or a theme). Gives the
/// transaction and the id of the slide.
///
/// # Errors
///
/// [`EditError::NoLayout`] when no layout nor theme has the name.
pub fn add_preset_slide(
    presentation: &mut Presentation,
    index: usize,
    layout: Option<&str>,
    what: &NewSlide,
) -> Result<(Transaction, SlideId), EditError> {
    let (mut adding, id) = add_slide(presentation, index, layout)?;
    for operation in &mut adding.operations {
        if let Operation::InsertSlide { slide, .. } = operation {
            fill(presentation, slide, what);
        }
    }
    adding.name = match what {
        NewSlide::Outline => "New outline slide",
        NewSlide::Section(_) => "New section",
        NewSlide::References => "New bibliography slide",
        NewSlide::Credits => "New credits slide",
        NewSlide::Symbols => "New symbols slide",
    }
    .to_string();
    Ok((adding, id))
}
