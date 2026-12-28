//! The numbers a person can write in the file and decker cannot use: slides 0 points wide, letters of
//! size 0, a rectangle of a negative width, a build at the four billionth click.
//!
//! They are put right in the records, before anything is made of them, and each is said: the person
//! sees it in Problems, and fields given one by one (`fields.rs`) are refused with the same words. What
//! is wide of the slide or very small is left alone: things wait outside a slide to come in.

use super::records::{
    ElementRecord, LevelRecord, NodeRecord, PlaceholderRecord, RevealByRecord, RevealRecord, StepRecord, StyleRecord,
};
use crate::drawing::DRAWING_MIN_SIDE;

/// What a side of the slides may be, in points: from the least side of a drawing, which is a slide
/// too, to the largest page a PDF may have.
pub(crate) const SIDE: (f64, f64) = (DRAWING_MIN_SIDE, 14_400.0);
/// The size of letters, in points.
const LETTERS: (f64, f64) = (0.1, 4_000.0);
/// How far a thing may be from the corner of the slide, and how big: in points, or in fractions of
/// a group, which are large in a very flat one.
const FAR: f64 = 1e6;
/// The width of a line, in points.
const LINE: (f64, f64) = (0.0, 1_000.0);
/// The space above or under a paragraph, in points.
const SPACE: (f64, f64) = (0.0, 1_000.0);
/// How far lines are from one another, 1 for the usual distance.
const LINES: (f64, f64) = (0.1, 10.0);
/// A time, in seconds.
const TIME: (f64, f64) = (0.0, 3_600.0);
/// The last click a slide may have: each is a page of the talk.
const LAST_CLICK: u32 = 1_000;

/// A number that could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Refused {
    /// What is wrong, as a sentence.
    pub fault: String,
    /// What is used instead, as a sentence.
    pub used: String,
}

/// Checks the numbers of the records, puts right those that cannot be used, and keeps what it said.
#[derive(Debug, Default)]
pub(super) struct Limits {
    /// What was said since it was last asked.
    pub refused: Vec<Refused>,
}

/// What is wrong with a number that is not between two others.
fn fault(what: &str, number: f64, least: f64, most: f64) -> String {
    let why = match number {
        _ if !number.is_finite() => "it must be a number".to_string(),
        // Limits this far say nothing: the number is no size at all.
        _ if most >= FAR && (number > most || least <= -FAR) => "it is too large".into(),
        _ if most >= FAR => format!("it must be at least {}", short(least)),
        _ => format!("it must be from {} to {}", short(least), short(most)),
    };
    format!("The {what} is {}: {why}.", short(number))
}

/// A number short enough for a sentence.
fn short(number: f64) -> String {
    if number.abs() < 1e6 {
        format!("{}", (number * 100.0).round() / 100.0)
    } else {
        format!("{number:e}")
    }
}

impl Limits {
    /// Says that something cannot be used.
    fn say(&mut self, fault: String, used: String) {
        self.refused.push(Refused { fault, used });
    }

    /// Puts `usual` in place of a number that is not between two others; one that is not a number is
    /// between none.
    fn number(&mut self, value: &mut f64, (least, most): (f64, f64), usual: f64, what: &str) {
        if !(least..=most).contains(value) {
            self.say(fault(what, *value, least, most), format!("{} is used.", short(usual)));
            *value = usual;
        }
    }

    /// Takes out a number that is not between two others: what is left out is as usual.
    fn optional(&mut self, value: &mut Option<f64>, (least, most): (f64, f64), what: &str) {
        if let Some(number) = value.filter(|number| !(least..=most).contains(number)) {
            self.say(fault(what, number, least, most), "The usual one is used.".into());
            *value = None;
        }
    }

    /// A side of the slides: `usual` when the file does not say it.
    pub(super) fn side(&mut self, value: Option<f64>, usual: f64, what: &str) -> f64 {
        let mut side = value.unwrap_or(usual);
        self.number(&mut side, SIDE, usual, what);
        side
    }

    /// A rectangle. One of a negative width goes to the left of its corner, and one of a negative
    /// height up; one that has something else than numbers is taken out.
    fn rect(&mut self, rect: &mut Option<[f64; 4]>, what: &str) {
        let Some([x, y, width, height]) = *rect else { return };
        if [x, y, width, height].iter().any(|side| !(-FAR..=FAR).contains(side)) {
            let [x, y, width, height] = [x, y, width, height].map(short);
            let fault =
                format!("The {what} is [{x}, {y}, {width}, {height}]: its numbers are far too large for a slide.");
            self.say(fault, "It is left out.".into());
            *rect = None;
        } else if width < 0.0 || height < 0.0 {
            let fault = format!("The {what} has the size {} × {}: it cannot be negative.", short(width), short(height));
            self.say(fault, "It is measured from the opposite side.".into());
            *rect = Some([x + width.min(0.0), y + height.min(0.0), width.abs(), height.abs()]);
        }
    }

    /// A click.
    fn click(&mut self, at: &mut u32, what: &str) {
        if *at > LAST_CLICK {
            self.say(format!("The {what} is {at}: it must be at most {LAST_CLICK}."), format!("{LAST_CLICK} is used."));
            *at = LAST_CLICK;
        }
    }

    /// The fonts and colors of a theme or a layout.
    pub(super) fn style(&mut self, style: &mut StyleRecord) {
        self.optional(&mut style.size, LETTERS, "text size");
    }

    /// A placeholder.
    pub(super) fn placeholder(&mut self, record: &mut PlaceholderRecord) {
        self.rect(&mut record.rect, "rectangle of a placeholder");
        self.optional(&mut record.size, LETTERS, "text size of a placeholder");
        self.optional(&mut record.space_before, SPACE, "space before the paragraphs of a placeholder");
        self.optional(&mut record.space_after, SPACE, "space after the paragraphs of a placeholder");
        self.optional(&mut record.line_spacing, LINES, "line spacing of a placeholder");
        for LevelRecord { size, .. } in &mut record.levels {
            self.optional(size, LETTERS, "text size of a list level");
        }
    }

    /// How long a transition takes.
    pub(super) fn transition(&mut self, duration: &mut f64) {
        self.number(duration, TIME, 0.0, "transition duration");
    }

    /// A build step.
    fn step(&mut self, step: &mut StepRecord) {
        self.click(&mut step.at, "click of a build");
        self.rect(&mut step.rect, "rectangle of a build");
        self.optional(&mut step.rotation, (-FAR, FAR), "rotation of a build");
        self.optional(&mut step.opacity, (0.0, 1.0), "opacity of a build");
        self.number(&mut step.duration, TIME, 0.0, "duration of a build");
        self.number(&mut step.delay, TIME, 0.0, "delay of a build");
    }

    /// What comes part by part.
    fn reveal(&mut self, reveal: &mut RevealRecord) {
        self.click(&mut reveal.from, "first click of a reveal");
        if reveal.by == RevealByRecord::Steps {
            self.click(&mut reveal.steps, "number of steps");
        }
    }

    /// The nodes of a path. A place that is no number is the corner of the shape.
    fn path(&mut self, nodes: &mut [NodeRecord]) {
        let mut wrong = false;
        for node in nodes {
            let handles = node.before.iter_mut().chain(node.after.iter_mut());
            for place in handles.chain([&mut node.point]).flatten() {
                if !(-FAR..=FAR).contains(place) {
                    *place = 0.0;
                    wrong = true;
                }
            }
        }
        if wrong {
            self.say("A point of the path is not a place.".into(), "The corner of the shape is used.".into());
        }
    }

    /// An element, without those inside it: each is checked in its turn.
    pub(super) fn element(&mut self, record: &mut ElementRecord) {
        self.rect(&mut record.rect, "rectangle");
        self.number(&mut record.rotation, (-FAR, FAR), 0.0, "rotation");
        self.optional(&mut record.size, LETTERS, "text size");
        if let Some(stroke) = &mut record.stroke {
            self.number(&mut stroke.width, LINE, 1.0, "line width");
        }
        self.rect(&mut record.area, "text area");
        self.number(&mut record.radius, (0.0, FAR), 0.0, "corner radius");
        self.optional(&mut record.opacity, (0.0, 1.0), "opacity");
        self.optional(&mut record.duration, (0.0, f64::MAX), "duration");
        if record.crop.is_some_and(|crop| crop.iter().any(|side| !(-FAR..=FAR).contains(side))) {
            self.say("The crop is not made of numbers.".into(), "It is left out.".into());
            record.crop = None;
        }
        for column in &mut record.columns {
            self.optional(&mut column.width, (1e-6, FAR), "column width");
        }
        for paragraph in &mut record.paragraphs {
            self.optional(&mut paragraph.size, LETTERS, "text size of a paragraph");
            self.optional(&mut paragraph.space_before, SPACE, "space before a paragraph");
            self.optional(&mut paragraph.space_after, SPACE, "space after a paragraph");
            self.optional(&mut paragraph.line_spacing, LINES, "line spacing of a paragraph");
            if let Some(click) = &mut paragraph.click {
                self.click(click, "click of a paragraph");
            }
        }
        self.path(&mut record.path);
        record.steps.iter_mut().for_each(|step| self.step(step));
        if let Some(reveal) = &mut record.reveal {
            self.reveal(reveal);
        }
    }
}
