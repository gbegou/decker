//! The credits of the pictures of a presentation, for the slide that lists them.

use decker_doc::{CreditList, Credited};
use decker_science::words::slide_word;

use crate::element::{Element, ElementKind};
use crate::presentation::Presentation;
use crate::visibility::{editor_number, slide_number, Output};

/// The credits of the pictures of the slides an output has, with the numbers of the slides there; for the
/// editor (`None`), those of all the slides but the drafts, with the numbers it shows. A credit is there once.
/// Those of the pictures of the layouts (a logo) come last, without a slide.
///
/// ```
/// use decker_doc::{Credit, Picture, PictureInfo};
/// use decker_slides::{picture_credits, Container, ElementAttrs, ElementKind, PictureBox, Presentation, SlideAttrs};
///
/// let mut presentation = Presentation::new();
/// let credit = Credit { author: "Ana".into(), ..Credit::default() };
/// presentation.meta.set_picture(PictureInfo { file: "tank.png".into(), credit, ..PictureInfo::default() });
/// let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
/// let picture = Picture { source: "tank.png".into(), ..Picture::default() };
/// let picture = ElementKind::Picture(PictureBox { picture, ..PictureBox::default() });
/// presentation.push_element(&slide, ElementAttrs::default(), picture);
/// assert_eq!(picture_credits(&presentation, None)[0].text().to_plain(), "Slide 1. Ana");
/// ```
pub fn picture_credits(presentation: &Presentation, output: Option<Output>) -> Vec<Credited> {
    let word = slide_word(&presentation.meta.language);
    let (mut list, mut everywhere) = (CreditList::default(), CreditList::default());
    let slides = presentation.slides();
    for (rank, slide) in slides.iter().enumerate() {
        let number = match output {
            Some(output) => slide_number(slides, rank, output),
            None => editor_number(slides, rank),
        };
        let Some(number) = number else { continue };
        gather(presentation, &slide.elements, word, &number.to_string(), &mut list);
        gather(presentation, &presentation.look_of(slide).layout.elements, word, "", &mut everywhere);
    }
    let mut entries = list.entries();
    let known = |credited: &Credited| entries.iter().any(|entry| entry.credit == credited.credit);
    let more: Vec<Credited> = everywhere.entries().into_iter().filter(|credited| !known(credited)).collect();
    entries.extend(more);
    entries
}

/// Adds the credits of the pictures among some elements, those inside groups included.
fn gather(presentation: &Presentation, elements: &[Element], word: &str, number: &str, list: &mut CreditList) {
    for element in elements.iter().filter(|element| !element.attrs.hidden) {
        if let ElementKind::Picture(picture) = &element.kind {
            if let Some(credit) = presentation.meta.credit(&picture.picture.source) {
                list.add(credit, word, number);
            }
        }
        gather(presentation, element.kind.children(), word, number, list);
    }
}
