//! Builds: how an element changes as the presenter clicks through a slide.
//!
//! A slide is first shown as it is (click 0). Each click reaches the next build step;
//! an element's [`Step`]s say what it looks like from a click on: where it is, how
//! visible, rotated how far. Playing a step goes smoothly from the appearance before to the new
//! one. Making an element appear at click 2 is a step at 0 that hides it and a step at 2
//! that shows it ([`Step::appear`]).

use decker_layout::unread::Unread;
use decker_text::Paint;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::geometry::Rect;

/// How a step goes from the old look to the new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Easing {
    /// Slow at the start and at the end.
    #[default]
    EaseInOut,
    /// At the same speed throughout.
    Linear,
    /// Slow at the start.
    EaseIn,
    /// Slow at the end.
    EaseOut,
}

/// When a step starts among the steps of its click (PowerPoint's "with previous" and
/// "after previous"; the first of a click starts on the click).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Trigger {
    /// Together with the step before it.
    #[default]
    With,
    /// When the step before it has ended.
    After,
}

/// What a step changes. What is left `None` keeps the appearance it had.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Changes {
    /// Where the element is and how big, in the units of its rectangle.
    pub rect: Option<Rect>,
    /// How far it is rotated clockwise about its center, in degrees.
    pub rotation: Option<f64>,
    /// How visible it is: 0 is not at all, 1 fully.
    pub opacity: Option<f64>,
    /// The color inside it (a shape, a text box).
    pub fill: Option<Paint>,
    /// The color of all its text (PowerPoint's "font color" emphasis).
    pub color: Option<Paint>,
}

/// A change of an element at a click.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Step {
    /// The click it happens at: 0 is the slide as first shown.
    pub at: u32,
    /// What it changes.
    pub changes: Changes,
    /// How long it takes, in seconds.
    pub duration: f64,
    /// How long it waits before starting, in seconds.
    pub delay: f64,
    /// How it goes from the old look to the new.
    pub easing: Easing,
    /// When it starts among the steps of its click.
    pub trigger: Trigger,
    /// Its rank among the steps of its click, from all the elements of the slide; steps
    /// of the same rank go in the order of their elements.
    pub order: u32,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

impl Step {
    /// A fade-in at a click.
    pub fn appear(at: u32) -> Step {
        let changes = Changes { opacity: Some(1.0), ..Changes::default() };
        Step { at, changes, duration: 0.3, ..Step::default() }
    }

    /// A fade-out at a click.
    pub fn disappear(at: u32) -> Step {
        let changes = Changes { opacity: Some(0.0), ..Changes::default() };
        Step { at, changes, duration: 0.3, ..Step::default() }
    }
}

/// How an element looks at a click, once the steps up to it have played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Appearance {
    /// Where it is and how big.
    pub rect: Rect,
    /// How far it is rotated, in degrees.
    pub rotation: f64,
    /// How visible it is, from 0 to 1.
    pub opacity: f64,
    /// The color inside it, when a step set one.
    pub fill: Option<Paint>,
    /// The color of its text, when a step set one.
    pub color: Option<Paint>,
}

impl Appearance {
    /// The appearance of an element at click `at`: its own rectangle and rotation, with the
    /// changes of every step up to that click made in the order of their clicks (and in
    /// their own order within a click).
    pub fn at(rect: Rect, rotation: f64, steps: &[Step], at: u32) -> Appearance {
        let mut appearance = Appearance { rect, rotation, opacity: 1.0, fill: None, color: None };
        let mut reached: Vec<&Step> = steps.iter().filter(|step| step.at <= at).collect();
        // A stable sort: steps of the same click keep their order.
        reached.sort_by_key(|step| step.at);
        for step in reached {
            appearance.change(&step.changes);
        }
        appearance
    }

    /// Makes the changes of a step.
    fn change(&mut self, changes: &Changes) {
        // `if let Some(x) = …` runs its block only when the value is there, with `x` the
        // value inside.
        if let Some(rect) = changes.rect {
            self.rect = rect;
        }
        if let Some(rotation) = changes.rotation {
            self.rotation = rotation;
        }
        if let Some(opacity) = changes.opacity {
            self.opacity = opacity;
        }
        if changes.fill.is_some() {
            self.fill = changes.fill;
        }
        if changes.color.is_some() {
            self.color = changes.color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_appearance_takes_the_changes_of_the_steps_reached_only() {
        let hidden = Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() };
        let moved = Rect::new(10.0, 0.0, 5.0, 5.0);
        let moving = Step { at: 2, changes: Changes { rect: Some(moved), ..Changes::default() }, ..Step::default() };
        let steps = [hidden, Step::appear(1), moving];
        let start = Rect::new(0.0, 0.0, 5.0, 5.0);
        assert_eq!(Appearance::at(start, 0.0, &steps, 0).opacity, 0.0);
        let first = Appearance::at(start, 0.0, &steps, 1);
        assert_eq!((first.opacity, first.rect), (1.0, start));
        assert_eq!(Appearance::at(start, 0.0, &steps, 2).rect, moved);
    }
}
