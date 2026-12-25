//! Where each slide and each element is in the text of the file.
//!
//! The text is written by the `toml` crate, which does not say where anything went. Each slide and
//! each element has a line that only starts one of them, and they are in the order of the
//! presentation, so the lines are counted.

use std::ops::Range;

use super::Place;
use crate::element::{Element, ElementId, ElementKind};
use crate::presentation::Presentation;

/// The places of the slides and their elements in the text that `write` made of a presentation; none
/// when the lines do not match (a note that has such a line in it).
pub(super) fn places(presentation: &Presentation, text: &str) -> Vec<Place> {
    let mut wanted = Vec::new();
    for slide in presentation.slides() {
        wanted.push((slide.id, None));
        let mut elements = Vec::new();
        slide.elements.iter().for_each(|element| each(element, &mut elements));
        wanted.extend(elements.into_iter().map(|element| (slide.id, Some(element))));
    }
    // Where each starts, and whether it is a slide; the last is the end of the slides.
    let mut starts = Vec::new();
    let mut end = text.len();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let header = line.trim_end();
        if header == "[[slides]]" {
            starts.push((at, true));
        } else if header.starts_with("[[slides.elements") && header.ends_with("elements]]") {
            starts.push((at, false));
        } else if header.starts_with("[[") && !header.starts_with("[[slides.") && !starts.is_empty() {
            end = end.min(at);
        }
        at += line.len();
    }
    let matches = starts.len() == wanted.len()
        && starts.iter().zip(&wanted).all(|((_, slide), (_, element))| *slide == element.is_none());
    if !matches {
        return Vec::new();
    }
    let place = |rank: usize| -> Range<usize> {
        let (start, slide) = starts[rank];
        let next = starts[rank + 1..].iter().find(|(_, next)| !slide || *next);
        let stop = next.map_or(end, |(at, _)| *at);
        start..start + text[start..stop].trim_end().len()
    };
    wanted.into_iter().enumerate().map(|(rank, (slide, element))| (slide, element, place(rank))).collect()
}

/// Adds an element and those of the group it is, in the order they are written.
fn each(element: &Element, out: &mut Vec<ElementId>) {
    out.push(element.id);
    if let ElementKind::Group(group) = &element.kind {
        group.elements.iter().for_each(|inner| each(inner, out));
    }
}
