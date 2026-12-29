//! Where a new element goes when nobody chose a place: where nothing else is.
//!
//! An element that fills a slide (a picture, a table, a formula, a plot) takes the empty text place
//! the layout keeps for the content, which goes. Any other goes as near as it can to where
//! its kind suits, over nothing; smaller if there is no room for it; and, on a full slide,
//! a little aside of what it would hide, so that both can be seen and grabbed.

use crate::element::{ElementId, ElementKind};
use crate::geometry::{Rect, Size};
use crate::presentation::{Container, Presentation};

/// How finely places are tried: this many across and down the slide.
const STEPS: u32 = 40;
/// The room kept between a new element and the others, in points.
const APART: f64 = 6.0;
/// How far aside an element is put when there is no room, in points.
const ASIDE: f64 = 24.0;
/// The sizes tried, as parts of the one that suits.
const SIZES: [f64; 3] = [1.0, 0.75, 0.5];

/// Where a new element goes on a container of a presentation, and the empty text place it
/// takes, if it takes one. `suited` is where its kind goes on an empty slide.
pub(super) fn room(
    presentation: &Presentation,
    container: &Container,
    kind: &ElementKind,
    suited: Rect,
) -> (Rect, Option<ElementId>) {
    if let Some((id, place)) = empty_placeholder(presentation, container).filter(|_| fills(kind)) {
        return (within(kind, suited, place), Some(id));
    }
    let slide = presentation.settings.size;
    let elements = presentation.elements(container).unwrap_or_default();
    let taken: Vec<Rect> = elements
        .iter()
        .map(|element| element.attrs.rect)
        // A picture behind the whole slide is its background, not something hidden.
        .filter(|rect| rect.width * rect.height < 0.8 * slide.width * slide.height)
        .collect();
    let smaller = SIZES.iter().map(|part| {
        let (width, height) = (suited.width * part, suited.height * part);
        Rect::new(suited.x + (suited.width - width) / 2.0, suited.y + (suited.height - height) / 2.0, width, height)
    });
    let free = smaller.into_iter().find_map(|wanted| nearest_free(wanted, &taken, slide));
    (free.unwrap_or_else(|| aside(suited, &taken, slide)), None)
}

/// Whether an element is the content of its slide, and so takes the place kept for it.
fn fills(kind: &ElementKind) -> bool {
    use ElementKind::{Credits, Formula, Outline, Picture, References, Symbols, Table, Typst, Video};
    matches!(
        kind,
        Picture(_) | Video(_) | Table(_) | Formula(_) | Typst(_) | Outline(_) | References(_) | Credits(_) | Symbols(_)
    )
}

/// The first text placeholder of the layout, other than a title, that is still empty.
fn empty_placeholder(presentation: &Presentation, container: &Container) -> Option<(ElementId, Rect)> {
    presentation.elements(container)?.iter().find_map(|element| {
        let ElementKind::Text(text_box) = &element.kind else { return None };
        let of_body = text_box.placeholder.as_deref().is_some_and(|name| name.starts_with("body"));
        let empty = text_box.body.paragraphs.iter().all(|paragraph| paragraph.text.is_empty());
        (of_body && empty).then_some((element.id, element.attrs.rect))
    })
}

/// The rectangle of an element in a text place. A picture and a video keep their
/// proportions, in the middle; a table its height, from the top, and a formula its own, half way down; the
/// others take it all.
fn within(kind: &ElementKind, own: Rect, place: Rect) -> Rect {
    match kind {
        ElementKind::Picture(_) | ElementKind::Video(_) => {
            let scale = (place.width / own.width).min(place.height / own.height);
            let (width, height) = (own.width * scale, own.height * scale);
            let (left, top) = ((place.width - width) / 2.0, (place.height - height) / 2.0);
            Rect::new(place.x + left, place.y + top, width, height)
        }
        ElementKind::Formula(_) => {
            let height = own.height.min(place.height);
            Rect { y: place.y + (place.height - height) / 2.0, height, ..place }
        }
        ElementKind::Table(_) => Rect { height: own.height.min(place.height), ..place },
        _ => place,
    }
}

/// The place nearest to a rectangle where it covers nothing; `None` when there is none.
fn nearest_free(wanted: Rect, taken: &[Rect], slide: Size) -> Option<Rect> {
    if free(wanted, taken) {
        return Some(wanted);
    }
    let (across, down) = (slide.width - wanted.width, slide.height - wanted.height);
    let places = (0..=STEPS).flat_map(|row| {
        let y = down * f64::from(row) / f64::from(STEPS);
        (0..=STEPS).map(move |column| Rect { x: across * f64::from(column) / f64::from(STEPS), y, ..wanted })
    });
    let far = |place: &Rect| (place.x - wanted.x).powi(2) + (place.y - wanted.y).powi(2);
    places.filter(|place| free(*place, taken)).min_by(|one, other| far(one).total_cmp(&far(other)))
}

/// Whether a rectangle covers none of the others, a little room around it.
fn free(place: Rect, taken: &[Rect]) -> bool {
    !taken.iter().any(|other| {
        place.x < other.right() + APART
            && other.x < place.right() + APART
            && place.y < other.bottom() + APART
            && other.y < place.bottom() + APART
    })
}

/// A rectangle moved down and right until it starts where no other does.
fn aside(wanted: Rect, taken: &[Rect], slide: Size) -> Rect {
    let mut place = wanted;
    let same = |place: &Rect| {
        taken.iter().any(|other| (other.x - place.x).abs() < ASIDE / 2.0 && (other.y - place.y).abs() < ASIDE / 2.0)
    };
    while same(&place) && place.x + ASIDE < slide.width && place.y + ASIDE < slide.height {
        place = Rect { x: place.x + ASIDE, y: place.y + ASIDE, ..place };
    }
    place
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLIDE: Size = Size { width: 960.0, height: 540.0 };

    #[test]
    fn an_element_goes_beside_the_one_in_its_place() {
        let wanted = Rect::new(336.0, 189.0, 288.0, 162.0);
        assert_eq!(nearest_free(wanted, &[], SLIDE), Some(wanted));
        let beside = nearest_free(wanted, &[wanted], SLIDE).expect("room");
        assert!(free(beside, &[wanted]), "{beside:?}");
        assert!(beside.x >= 0.0 && beside.right() <= SLIDE.width && beside.y >= 0.0 && beside.bottom() <= SLIDE.height);
    }

    #[test]
    fn on_a_full_slide_it_goes_a_little_aside() {
        let full: Vec<Rect> = (0..4).map(|at| Rect::new(240.0 * f64::from(at), 0.0, 240.0, 540.0)).collect();
        let wanted = Rect::new(240.0, 0.0, 200.0, 100.0);
        assert_eq!(nearest_free(wanted, &full, SLIDE), None);
        assert_eq!(aside(wanted, &full, SLIDE), Rect::new(264.0, 24.0, 200.0, 100.0));
    }
}
