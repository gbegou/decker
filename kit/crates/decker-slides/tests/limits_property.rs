//! Presentations with numbers nobody should write in `presentation.toml`: 0, negative, enormous, not a
//! number. Whatever is written, the file is read or refused with a sentence, never with a panic; what is
//! read can be drawn, says what was put right, and written again needs nothing more.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

mod common;

use std::collections::BTreeSet;

use decker_slides::format::{read, write};
use decker_slides::{Element, ElementKind, Presentation, Rect};
use proptest::prelude::*;
use toml::Value;

/// Numbers that are wrong nearly anywhere.
const WRONG: [f64; 9] = [0.0, -1.0, -1e9, 1e9, 1e300, f64::MAX, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// Every number written in a value, to be changed.
fn numbers<'a>(value: &'a mut Value, found: &mut Vec<&'a mut Value>) {
    match value {
        Value::Integer(_) | Value::Float(_) => found.push(value),
        Value::Array(list) => list.iter_mut().for_each(|one| numbers(one, found)),
        Value::Table(table) => {
            // Another number of the format is another fault, with its own words.
            let named = table.iter_mut().filter(|(name, _)| *name != "format");
            named.for_each(|(_, one)| numbers(one, found));
        }
        _ => {}
    }
}

/// Whether a rectangle can be drawn.
fn is_sound(rect: &Rect) -> bool {
    [rect.x, rect.y, rect.width, rect.height].iter().all(|one| one.is_finite())
        && rect.width >= 0.0
        && rect.height >= 0.0
}

/// Checks an element and those inside it.
fn check(element: &Element) {
    let attrs = &element.attrs;
    assert!(is_sound(&attrs.rect) && attrs.rotation.is_finite(), "{attrs:?}");
    for step in &attrs.steps {
        assert!(step.at <= 1000 && step.duration.is_finite() && step.duration >= 0.0, "{step:?}");
        assert!(step.changes.rect.as_ref().is_none_or(is_sound), "{step:?}");
    }
    if let ElementKind::Text(text) = &element.kind {
        assert!(text.body.paragraphs.iter().all(|paragraph| paragraph.click.is_none_or(|click| click <= 1000)));
    }
    element.kind.children().iter().for_each(check);
}

/// Checks a presentation that was read.
fn check_all(read: &Presentation) {
    let size = read.settings.size;
    assert!((24.0..=14_400.0).contains(&size.width) && (24.0..=14_400.0).contains(&size.height), "{size:?}");
    for slide in read.slides() {
        assert!(slide.last_step() <= 2100, "{} clicks", slide.last_step());
        slide.elements.iter().for_each(check);
    }
    read.layouts().iter().flat_map(|layout| &layout.elements).for_each(check);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn a_number_that_cannot_be_used_is_put_right_or_refused(
        presentation in common::presentation(),
        picks in proptest::collection::vec((any::<usize>(), 0..WRONG.len(), any::<bool>()), 1..5),
    ) {
        let mut file: Value = write(&presentation).unwrap().parse::<toml::Table>().unwrap().into();
        for (which, wrong, whole) in picks {
            let mut found = Vec::new();
            numbers(&mut file, &mut found);
            let at = which % found.len();
            // Whole numbers go where only those are read.
            *found[at] = match (&*found[at], whole) {
                (Value::Integer(_), true) => Value::Integer(4_000_000_000),
                (Value::Integer(_), false) => Value::Integer(0),
                _ => Value::Float(WRONG[wrong]),
            };
        }
        let text = toml::to_string(&file).unwrap();
        let Ok(once) = read(&text, &BTreeSet::new()) else { return Ok(()) };
        check_all(&once);
        // What was put right is written: read again, there is nothing more to say.
        let again = read(&write(&once).unwrap(), &BTreeSet::new()).unwrap();
        prop_assert_eq!(&again.put_right, &Vec::new(), "from:\n{}", text);
        prop_assert_eq!(again, once);
    }
}

#[test]
fn a_file_that_says_no_sizes_has_the_usual_ones() {
    let text = "[[layouts]]\nname = \"A\"\n[[layouts.placeholders]]\nname = \"title\"\nrect = [10, 20, 300, 40]\n\
                [[slides]]\nlayout = \"A\"\n[[slides.elements]]\ntype = \"text\"\nplaceholder = \"title\"\n\
                [[slides.elements]]\ntype = \"shape\"\n[[slides.elements]]\ntype = \"group\"\n\
                [[slides.elements.elements]]\ntype = \"shape\"\n";
    let presentation = read(text, &BTreeSet::new()).unwrap();
    assert_eq!(presentation.put_right, []);
    let size = presentation.settings.size;
    assert_eq!((size.width, size.height), (960.0, 540.0));
    let elements = &presentation.slides()[0].elements;
    assert_eq!(elements[0].attrs.rect, Rect::new(10.0, 20.0, 300.0, 40.0));
    assert_eq!(elements[1].attrs.rect, Rect::new(336.0, 189.0, 288.0, 162.0));
    assert_eq!(elements[2].kind.children()[0].attrs.rect, Rect::UNIT);
}

#[test]
fn what_is_put_right_is_said_where_it_is() {
    let text = "width = 3\nheight = nan\n[[themes]]\nname = \"Sea\"\nstyle = { size = 0 }\n\
                [[slides]]\n[[slides.elements]]\ntype = \"shape\"\nrect = [100, 50, -40, 20]\nopacity = 35.0\n";
    let presentation = read(text, &BTreeSet::new()).unwrap();
    let said: Vec<&str> = presentation.put_right.iter().map(|one| one.message.as_str()).collect();
    assert_eq!(
        said,
        [
            "The slide width is 3: it must be from 24 to 14400.",
            "The slide height is NaN: it must be a number.",
            "The text size is 0: it must be from 0.1 to 4000. It is in the theme “Sea”.",
            "The rectangle has the size -40 × 20: it cannot be negative.",
            "The opacity is 35: it must be from 0 to 1.",
        ]
    );
    let slide = &presentation.slides()[0];
    assert_eq!(slide.elements[0].attrs.rect, Rect::new(60.0, 50.0, 40.0, 20.0));
    let place = decker_doc::Place::Slide { slide: slide.id.0, element: Some(slide.elements[0].id.0) };
    assert_eq!(presentation.put_right[3].place, place);
}
