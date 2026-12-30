//! Answer spaces, written and read: `::: {.answer lines="6" points="2"}` and its closing line, with nothing between.
//!
//! The attribute says what is drawn and how much of it: `lines="6"`, `height="5cm"` for white paper, `box="5cm"`,
//! `squares="5cm"`, or `space="none"`. With none of them there are six lines.

use decker_text::markdown::Attrs;

use super::blocks::Draft;
use super::containers::fenced;
use super::syntax::{read_common, write_common};
use crate::answers::{AnswerForm, AnswerSpace};
use crate::block::{BlockAttrs, BlockKind};

/// The class of an answer space.
const ANSWER: &str = "answer";
/// The attribute with the points of the question.
const POINTS: &str = "points";
/// The attribute that says there is no space, and its value.
const SPACE: (&str, &str) = ("space", "none");
/// The attribute of each form that has a size.
const FORMS: [(AnswerForm, &str); 4] = [
    (AnswerForm::Lines, "lines"),
    (AnswerForm::Blank, "height"),
    (AnswerForm::Box, "box"),
    (AnswerForm::Squares, "squares"),
];
/// The units a height is read in, in centimeters.
const UNITS: [(&str, f64); 4] = [("cm", 1.0), ("mm", 0.1), ("in", 2.54), ("pt", 2.54 / 72.0)];

/// Writes an answer space.
pub(super) fn write(answer: &AnswerSpace, block: &BlockAttrs) -> Vec<String> {
    let mut attrs = Attrs::default();
    attrs.class(ANSWER);
    write_common(block, &mut attrs);
    // To a hundredth, without zeros at the end.
    let size = (answer.size * 100.0).round() / 100.0;
    match FORMS.iter().find(|(form, _)| *form == answer.form) {
        Some((AnswerForm::Lines, name)) => attrs.pair(name, &size.to_string()),
        Some((_, name)) => attrs.pair(name, &format!("{size}cm")),
        None => attrs.pair(SPACE.0, SPACE.1),
    }
    if let Some(points) = answer.points {
        attrs.pair(POINTS, &points.to_string());
    }
    fenced(&attrs, Vec::new())
}

/// Reads the answer space that a `:::` block with these attributes is, `kind` being its first class. One with words in
/// it is not one: they would be lost. A value that says nothing is kept as an attribute decker does not know.
pub(super) fn read(attrs: &Attrs, kind: Option<&String>, inside: &[&str]) -> Option<Draft> {
    if kind.is_none_or(|class| class != ANSWER) || inside.iter().any(|line| !line.trim().is_empty()) {
        return None;
    }
    let mut own = vec![ANSWER];
    let mut answer = AnswerSpace::default();
    let sized = FORMS.iter().find_map(|(form, name)| Some((*form, *name, size(*form, attrs.get(name)?)?)));
    if let Some((form, name, size)) = sized {
        (answer.form, answer.size) = (form, size);
        own.push(name);
    } else if attrs.get(SPACE.0) == Some(SPACE.1) {
        (answer.form, answer.size) = (AnswerForm::None, 0.0);
        own.push(SPACE.0);
    }
    answer.points = attrs.get(POINTS).and_then(number);
    if answer.points.is_some() {
        own.push(POINTS);
    }
    let mut block = BlockAttrs::default();
    read_common(attrs, &own, &mut block);
    Some((block, BlockKind::Answer(answer)))
}

/// A number that is not below 0, with a point or a comma.
fn number(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

/// A number of lines, or a height in centimeters: `5cm`, `50 mm`, `5`.
fn size(form: AnswerForm, text: &str) -> Option<f64> {
    let text = text.trim();
    let found = if form == AnswerForm::Lines {
        number(text)?.round()
    } else {
        let unit = UNITS.iter().find_map(|(unit, long)| Some((text.strip_suffix(unit)?, *long)));
        let (digits, long) = unit.unwrap_or((text, 1.0));
        number(digits)? * long
    };
    (found > 0.0 && found <= AnswerSpace::LONGEST).then_some(found)
}
