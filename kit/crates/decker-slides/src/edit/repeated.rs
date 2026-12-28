//! What is typed on every slide, made one box of the layout: the numbers of the slides and the words of a footer.
//!
//! Presentations of other programs often have the number of each slide typed on it. Such a number stays as it is when
//! slides are moved, and a new slide has none. [`Editor::share_repeated`] puts the slide's own number in the layout
//! (`{{slide}}`), at the same place and with the same looks, and removes the typed ones; words that are the same on
//! every slide of a layout go there too.

use std::collections::BTreeMap;

use decker_text::{InlineKind, Text};

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{Element, ElementAttrs, ElementId, ElementKind};
use crate::geometry::Rect;
use crate::kinds::TextBox;
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};
use crate::theme::PlaceholderStyle;

/// On how many slides at least something is to be repeated.
const FEWEST: usize = 3;
/// On which part of the slides of a layout it is to be: slides made in a hurry lack theirs.
const PART: f64 = 0.8;
/// How high the top and the bottom of a slide are, where numbers and footers stand, in shares of its height.
const EDGE: f64 = 0.15;

/// A box typed on the slides of a layout.
struct Repeated {
    /// The layout, or the theme used as one.
    container: Container,
    /// Whether it holds the number of the slide.
    number: bool,
    /// The boxes, one a slide.
    boxes: Vec<ElementId>,
    /// The one box to put in the layout.
    shared: (ElementAttrs, TextBox),
}

/// A box as it is typed on a slide, with the rank of the slide among those of its layout.
type Typed<'a> = (usize, &'a Element, &'a TextBox);

/// What is typed on the slides that a layout could hold: on how many slides there is a number, and other words.
pub fn repeated_boxes(presentation: &Presentation) -> (usize, usize) {
    let found = repeated(presentation);
    let count = |number: bool| found.iter().filter(move |one| one.number == number).map(|one| one.boxes.len());
    (count(true).sum(), count(false).max().unwrap_or(0))
}

/// The boxes typed on the slides of each layout, numbers and words.
fn repeated(presentation: &Presentation) -> Vec<Repeated> {
    let mut slides: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    for slide in presentation.slides() {
        if let Some(layout) = &slide.attrs.layout {
            slides.entry(layout).or_default().push(slide);
        }
    }
    let height = presentation.settings.size.height;
    let mut found = Vec::new();
    for (name, slides) in slides {
        // Boxes that look the same at a glance: their place, to the point, and their words, but for a number.
        let mut alike: BTreeMap<([i64; 4], String), Vec<Typed<'_>>> = BTreeMap::new();
        for (rank, slide) in slides.iter().enumerate() {
            for (element, text_box) in slide.elements.iter().filter_map(plain_box) {
                let rect = element.attrs.rect;
                if rect.y + rect.height / 2.0 > EDGE * height && rect.y + rect.height / 2.0 < (1.0 - EDGE) * height {
                    continue;
                }
                let words = text_box.body.to_plain().trim().to_string();
                let words = if is_number(&words) { String::new() } else { words };
                let boxes = alike.entry((whole(rect), words)).or_default();
                // One of each a slide: the last, which is over the others.
                boxes.retain(|(other, ..)| *other != rank);
                boxes.push((rank, element, text_box));
            }
        }
        let container = if presentation.layout(name).is_some() {
            Container::Layout(name.to_string())
        } else {
            Container::Theme(name.to_string())
        };
        for ((_, words), boxes) in alike {
            #[allow(clippy::cast_precision_loss)] // A presentation has not that many slides.
            let enough = boxes.len() >= FEWEST && boxes.len() as f64 >= PART * slides.len() as f64;
            let Some((rank, element, text_box)) = boxes.first().filter(|_| enough) else { continue };
            let layout = presentation.layout_of(slides[*rank]);
            let style =
                text_box.placeholder.as_deref().and_then(|name| Some(&layout.as_ref()?.placeholder(name)?.style));
            let shared = in_its_own_looks(text_box, style, words.is_empty());
            found.push(Repeated {
                container: container.clone(),
                number: words.is_empty(),
                boxes: boxes.iter().map(|(_, element, _)| element.id).collect(),
                shared: (element.attrs.clone(), shared),
            });
        }
    }
    found
}

/// A text box with words of its own that no build moves, `None` for any other element.
fn plain_box(element: &Element) -> Option<(&Element, &TextBox)> {
    let ElementKind::Text(text_box) = &element.kind else { return None };
    let attrs = &element.attrs;
    let still = attrs.steps.is_empty() && attrs.reveal.is_none() && !attrs.hidden && attrs.rotation == 0.0;
    let is_title = text_box.placeholder.as_deref().is_some_and(|name| name.starts_with("title"));
    let plain = text_box.body.paragraphs.iter().flat_map(|one| one.text.inlines());
    let plain = plain.into_iter().all(|inline| matches!(inline.kind, InlineKind::Run(_) | InlineKind::LineBreak));
    (still && plain && !is_title && !text_box.body.to_plain().trim().is_empty()).then_some((element, text_box))
}

/// Whether words are a number typed by hand.
fn is_number(words: &str) -> bool {
    words.len() <= 4 && words.chars().all(|character| character.is_ascii_digit())
}

/// A rectangle in whole points, to compare.
fn whole(rect: Rect) -> [i64; 4] {
    #[allow(clippy::cast_possible_truncation)] // A place on a slide is a small number.
    [rect.x, rect.y, rect.width, rect.height].map(|value| value.round() as i64)
}

/// A box as it looks on its slide, without its placeholder, with the slide's own number for a number typed.
fn in_its_own_looks(text_box: &TextBox, style: Option<&PlaceholderStyle>, number: bool) -> TextBox {
    let mut own = TextBox { placeholder: None, ..text_box.clone() };
    let nothing = PlaceholderStyle::default();
    let style = style.unwrap_or(&nothing);
    own.body.align = own.body.align.or(style.vertical);
    for paragraph in &mut own.body.paragraphs {
        paragraph.size = paragraph.size.or(style.size);
        paragraph.font = paragraph.font.take().or_else(|| style.font.clone());
        paragraph.align = paragraph.align.or(style.align);
        let mut inlines = paragraph.text.inlines().to_vec();
        for inline in &mut inlines {
            if let InlineKind::Run(run) = &mut inline.kind {
                run.style.color = run.style.color.or(style.color);
                run.style.bold |= style.bold == Some(true) && !own.body.not_bold;
                if number {
                    run.text = String::from("{{slide}}");
                }
            }
        }
        if number {
            inlines.truncate(1);
        }
        paragraph.text = Text::from_inlines(inlines);
    }
    if number {
        own.body.paragraphs.retain(|paragraph| !paragraph.text.is_empty());
        own.body.paragraphs.truncate(1);
    }
    own
}

impl Editor<'_> {
    /// Puts the numbers and the footers typed on the slides in their layouts, once: see the top of this file.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no box is typed on most slides of a layout.
    pub fn share_repeated(&mut self, selection: &Selection) -> Result<Change, EditError> {
        let found = repeated(self.presentation);
        if found.is_empty() {
            return Err(EditError::Unfit("No number or footer is typed on most slides of a layout."));
        }
        let mut operations = Vec::new();
        let mut added: BTreeMap<String, usize> = BTreeMap::new();
        for one in found {
            operations.extend(one.boxes.into_iter().map(|element| Operation::RemoveElement { element }));
            let count = added.entry(format!("{:?}", one.container)).or_default();
            let index = self.presentation.elements(&one.container).unwrap_or_default().len() + *count;
            *count += 1;
            let element = self.presentation.new_element(one.shared.0, ElementKind::Text(one.shared.1));
            operations.push(Operation::InsertElement { container: one.container, index, element });
        }
        // The boxes selected may be gone.
        let shown = selection.container(self.presentation);
        let selection = match shown {
            Some(Container::Slide(slide)) => Selection::Slides(vec![slide]),
            _ => selection.clone(),
        };
        self.commit(transaction("Automatic numbers and footers", operations), selection)
    }
}
