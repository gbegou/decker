//! PowerPoint's animations as builds, and transitions.
//!
//! A slide's animations are a timing tree (`p:timing`, see [`crate::pptx`]'s `builds.rs`):
//! the main sequence (`mainSeq`) is a list of clicks, each a list of groups, each a list
//! of effects (`p:par` whose `p:cTn` has a `presetClass`), each acting on one shape
//! (`p:spTgt spid`). Each effect becomes a step of its shape's element at that click:
//!
//! | PowerPoint's effect | the step changes |
//! |---|---|
//! | an entrance (`entr`), whatever it looks like | the opacity to 1, the element hidden before |
//! | an exit (`exit`) | the opacity to 0 |
//! | transparency (`style.opacity` set) | the opacity |
//! | a motion path (`animMotion`), a scale (`animScale`) | the rectangle |
//! | a spin (`animRot`) | the rotation |
//! | a color of fill or of text (`animClr`) | the fill, the color of the text |
//!
//! Entrances of the paragraphs of a text, one a click in their order, are the text
//! revealed paragraph by paragraph; in any other order, the text comes whole at the first.
//!
//! An effect's length, wait and easing are the step's; "with previous" and "after
//! previous" its trigger. Effects that start together on one shape with the same length
//! and wait are one step, as decker's export writes a step that changes several things.
//! Animations that play when the slide is shown are made at once (click 0); those
//! triggered by a click on a shape, and effects decker cannot play (a pulse, a teeter),
//! are reported.

use std::collections::{BTreeMap, HashMap};

use decker_slides::{
    Changes, Easing, Effect, ElementKind, Rect, Reveal, RevealBy, Shape, Size, Step, TextBox, Transition, Trigger,
};
use decker_text::Paint;
use roxmltree::Node;

use super::shapes::Read;
use super::xml::{child, children, descendant, number, on_grid, Scheme, P};
use super::{Reader, Sheet};

/// The namespace of PowerPoint 2010's extensions (`p14:`), where the length of a
/// transition is.
const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";

/// What an effect changes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    /// The opacity, to this value.
    Opacity(f64),
    /// The center, by these shares of the slide across and down.
    Move(f64, f64),
    /// The size, by these factors across and down.
    Scale(f64, f64),
    /// The rotation, by this many degrees.
    Rotate(f64),
    /// The fill, to this color.
    Fill(Paint),
    /// The color of the text, to this color.
    Color(Paint),
}

/// An effect read from the timing tree.
#[derive(Debug, Clone)]
struct Played {
    /// The shape it acts on.
    target: u32,
    /// The paragraph of the shape it acts on, when not the whole shape.
    paragraph: Option<usize>,
    /// When it starts among the effects of its click.
    trigger: Trigger,
    /// It starts on the click (the first of its click).
    on_click: bool,
    /// Its wait, in seconds.
    delay: f64,
    /// Its length, in seconds.
    duration: f64,
    /// How it goes.
    easing: Easing,
    /// What it changes.
    changes: Vec<Change>,
}

/// Where an element is in its builds while they are read: its appearance before the step
/// being read, and what that step does to its rectangle so far.
#[derive(Debug, Clone, Copy)]
struct Track {
    /// The rectangle before the step.
    rect: Rect,
    /// The rotation before the step.
    rotation: f64,
    /// The move of the step's center, in shares of the slide, and its scale.
    motion: (f64, f64, f64, f64),
}

impl Reader<'_> {
    /// The builds of a slide, given to the steps of the elements read from its shapes.
    pub(super) fn timing(&mut self, sheet: &Sheet, root: Node<'_, '_>, reads: &mut [Read]) {
        let Some(timing) = child(root, P, "timing") else { return };
        if timing.descendants().any(|node| node.attribute("nodeType") == Some("interactiveSeq")) {
            self.warn(&sheet.place, "pptx.trigger", "Animations started by a click on a shape were left out.");
        }
        let main = timing.descendants().find(|node| node.attribute("nodeType") == Some("mainSeq"));
        let Some(clicks) = main.and_then(|main| child(main, P, "childTnLst")) else { return };
        let mut click = 0;
        // The paragraphs that come one by one: the click of each, for each shape.
        let mut paragraphs: BTreeMap<u32, Vec<(usize, u32)>> = BTreeMap::new();
        for par in children(clicks, P, "par") {
            let Some(node) = child(par, P, "cTn") else { continue };
            let at_start = node.descendants().any(|cond| cond.attribute("evt") == Some("onBegin"));
            if !at_start {
                click += 1;
            }
            let mut played = self.click_effects(sheet, node);
            played.retain(|effect| match (effect.paragraph, effect.changes.first()) {
                (Some(paragraph), Some(Change::Opacity(opacity))) if *opacity >= 1.0 => {
                    paragraphs.entry(effect.target).or_default().push((paragraph, if at_start { 0 } else { click }));
                    false
                }
                _ => true,
            });
            self.steps_of(sheet, reads, if at_start { 0 } else { click }, &played);
        }
        for (target, clicks) in paragraphs {
            self.reveal(sheet, reads, target, &clicks);
        }
    }

    /// Makes a text whose paragraphs come at clicks of their own come part by part.
    fn reveal(&mut self, sheet: &Sheet, reads: &mut [Read], target: u32, clicks: &[(usize, u32)]) {
        let Some(read) = reads.iter_mut().find(|read| read.id == target) else { return };
        let Some(from) = clicks.iter().map(|(_, click)| *click).min() else { return };
        let of = |rank: usize| clicks.iter().filter(|(paragraph, _)| *paragraph == rank).map(|(_, click)| *click).min();
        let mut kind = read.kind.clone();
        let (ElementKind::Text(TextBox { body, .. }) | ElementKind::Shape(Shape { body, .. })) = &mut kind else {
            return;
        };
        // A paragraph that nothing brings is there from the start; an empty one is not seen, and says nothing.
        let mut before = None;
        let mut in_order = true;
        for (rank, paragraph) in body.paragraphs.iter_mut().enumerate() {
            let empty = paragraph.text.is_empty();
            let Some(at) = of(rank).or(before.filter(|_| empty)).or((!empty).then_some(0)) else {
                (paragraph.click, before) = (Some(0), Some(0));
                continue;
            };
            in_order &= before.is_none_or(|before| before <= at);
            let usual = before.map_or(from, |before: u32| before + 1);
            paragraph.click = (at != usual).then_some(at);
            before = Some(at);
        }
        if in_order {
            read.kind = kind;
            read.attrs.reveal = Some(Reveal { by: RevealBy::Paragraphs, from });
            return;
        }
        let message = "The paragraphs of a text come in another order than they are written: decker shows them \
                       together, at the first of their clicks.";
        self.warn(&sheet.place, "pptx.paragraphs", message);
        if from > 0 {
            read.attrs.steps.insert(0, Step { changes: hidden(), ..Step::default() });
            read.attrs.steps.insert(1, Step::appear(from));
        }
    }

    /// The effects of one click, in the order they play.
    fn click_effects(&mut self, sheet: &Sheet, click: Node<'_, '_>) -> Vec<Played> {
        let mut out = Vec::new();
        let groups = child(click, P, "childTnLst").into_iter().flat_map(|list| children(list, P, "par"));
        for group in groups {
            let effects = child(group, P, "cTn").and_then(|node| child(node, P, "childTnLst"));
            for effect in effects.into_iter().flat_map(|list| children(list, P, "par")) {
                if let Some(played) = self.effect(sheet, effect, out.is_empty()) {
                    out.push(played);
                }
            }
        }
        out
    }

    /// One effect; `None`, reported, when decker cannot play it.
    fn effect(&mut self, sheet: &Sheet, par: Node<'_, '_>, first: bool) -> Option<Played> {
        let node = child(par, P, "cTn")?;
        let target = descendant(node, P, "spTgt").and_then(|target| target.attribute("spid"))?.parse().ok()?;
        let class = node.attribute("presetClass").unwrap_or_default();
        let behaviours = child(node, P, "childTnLst")?;
        let changes = match class {
            "entr" => vec![Change::Opacity(1.0)],
            "exit" => vec![Change::Opacity(0.0)],
            _ => behaviours
                .children()
                .filter(Node::is_element)
                .filter_map(|behaviour| change(behaviour, &sheet.scheme))
                .collect(),
        };
        if changes.is_empty() {
            self.warn(&sheet.place, "pptx.animation", "An unsupported animation was left out.");
            return None;
        }
        if matches!(class, "entr" | "exit") && node.attribute("presetID") != Some("10") {
            let message = "Entrance and exit animations were converted to fades.";
            self.once(&sheet.place, "pptx.animation-kind", message);
        }
        let delay = child(node, P, "stCondLst")
            .and_then(|conditions| child(conditions, P, "cond"))
            .and_then(|condition| number(condition, "delay"))
            .unwrap_or(0.0);
        let easing = match (number(node, "accel").unwrap_or(0.0) > 0.0, number(node, "decel").unwrap_or(0.0) > 0.0) {
            (true, true) => Easing::EaseInOut,
            (true, false) => Easing::EaseIn,
            (false, true) => Easing::EaseOut,
            (false, false) => Easing::Linear,
        };
        let trigger = if node.attribute("nodeType") == Some("afterEffect") { Trigger::After } else { Trigger::With };
        let on_click = first || node.attribute("nodeType") == Some("clickEffect");
        let duration = length(behaviours, matches!(class, "entr" | "exit"));
        let paragraph = descendant(node, P, "pRg").and_then(|range| range.attribute("st")?.parse().ok());
        Some(Played { target, paragraph, trigger, on_click, delay: delay.max(0.0) / 1000.0, duration, easing, changes })
    }

    /// Gives the effects of one click to the elements, as steps.
    fn steps_of(&mut self, sheet: &Sheet, reads: &mut [Read], at: u32, played: &[Played]) {
        let size = self.presentation.settings.size;
        let mut tracks: HashMap<usize, Track> = HashMap::new();
        // The step each effect may join, its element and its timing.
        let mut last: Option<(usize, f64, f64, Easing)> = None;
        let (mut order, mut last_rank) = (0, None);
        for effect in played {
            let Some(rank) = reads.iter().position(|read| read.id == effect.target) else {
                let message = "An animation inside a group was left out: decker builds the whole group.";
                self.warn(&sheet.place, "pptx.build", message);
                continue;
            };
            let read = &mut reads[rank];
            let joins = !effect.on_click
                && effect.trigger == Trigger::With
                && last == Some((rank, effect.delay, effect.duration, effect.easing));
            if !joins {
                if last_rank.is_some_and(|previous| rank <= previous) {
                    order += 1;
                }
                last_rank = Some(rank);
                let appearance =
                    decker_slides::Appearance::at(read.attrs.rect, read.attrs.rotation, &read.attrs.steps, at);
                tracks.insert(
                    rank,
                    Track { rect: appearance.rect, rotation: appearance.rotation, motion: (0.0, 0.0, 1.0, 1.0) },
                );
                let entrance = effect.changes.first() == Some(&Change::Opacity(1.0));
                if entrance && at == 0 {
                    // Shown as the slide is: nothing changes.
                    continue;
                }
                if entrance && read.attrs.steps.is_empty() {
                    read.attrs.steps.push(Step { changes: hidden(), ..Step::default() });
                }
                let trigger = if effect.on_click { Trigger::With } else { effect.trigger };
                let step = Step {
                    at,
                    changes: Changes::default(),
                    duration: effect.duration,
                    delay: effect.delay,
                    easing: effect.easing,
                    trigger,
                    order,
                    ..Step::default()
                };
                read.attrs.steps.push(step);
            }
            last = Some((rank, effect.delay, effect.duration, effect.easing));
            let (Some(track), Some(step)) = (tracks.get_mut(&rank), read.attrs.steps.last_mut()) else { continue };
            for change in &effect.changes {
                apply(*change, track, &mut step.changes, size);
            }
        }
    }

    /// The transition of a slide: its effect and its length.
    pub(super) fn transition(&mut self, sheet: &Sheet, root: Node<'_, '_>) -> Transition {
        let found = super::xml::elements(root).into_iter().find(|node| super::xml::is(*node, P, "transition"));
        let Some(node) = found else { return Transition::default() };
        let milliseconds =
            node.attribute((P14, "dur")).or_else(|| node.attribute("dur")).and_then(|value| value.parse::<f64>().ok());
        let duration = milliseconds.map_or_else(
            || match node.attribute("spd") {
                Some("slow") => 1.0,
                Some("med") => 0.75,
                _ => 0.5,
            },
            |milliseconds| milliseconds / 1000.0,
        );
        let effect = node.children().find(|candidate| candidate.is_element()).map(|effect| effect.tag_name().name());
        let effect = match effect {
            None | Some("cut") => return Transition::default(),
            Some("fade") => Effect::Fade,
            Some("push") => Effect::Push,
            Some(other) => {
                self.warn(
                    &sheet.place,
                    "pptx.transition",
                    &format!(
                        "The transition “{other}” was converted to a \
                 fade."
                    ),
                );
                Effect::Fade
            }
        };
        Transition { effect, duration }
    }
}

/// The changes that hide an element.
fn hidden() -> Changes {
    Changes { opacity: Some(0.0), ..Changes::default() }
}

/// What one behavior of an emphasis or a motion changes; `None` for what decker cannot
/// play.
fn change(behaviour: Node<'_, '_>, scheme: &Scheme) -> Option<Change> {
    let attribute = descendant(behaviour, P, "attrName").and_then(|name| name.text()).unwrap_or_default();
    match behaviour.tag_name().name() {
        "set" if attribute == "style.opacity" => {
            let value = descendant(behaviour, P, "strVal").or_else(|| descendant(behaviour, P, "fltVal"))?;
            Some(Change::Opacity(value.attribute("val")?.parse().ok()?))
        }
        "animRot" => Some(Change::Rotate(number(behaviour, "by")? / 60_000.0)),
        "animScale" => {
            let by = child(behaviour, P, "by")?;
            Some(Change::Scale(number(by, "x")? / 100_000.0, number(by, "y")? / 100_000.0))
        }
        "animMotion" => {
            // The end of the path, its last two numbers before `E`.
            let path = behaviour.attribute("path")?;
            let numbers: Vec<f64> = path.split_whitespace().filter_map(|word| word.parse().ok()).collect();
            let [.., across, down] = numbers.as_slice() else { return None };
            Some(Change::Move(*across, *down))
        }
        "animClr" => {
            let color = scheme.paint_in(child(behaviour, P, "to")?)?;
            match attribute {
                "fillcolor" | "fill.color" => Some(Change::Fill(color)),
                "style.color" => Some(Change::Color(color)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The length of an effect in seconds: its longest behavior, the settings that only
/// show or hide of an entrance or an exit left out. A length of one millisecond (an
/// "appear") is none.
fn length(behaviours: Node<'_, '_>, fades: bool) -> f64 {
    let longest = behaviours
        .children()
        .filter(Node::is_element)
        .filter(|behaviour| !(fades && behaviour.tag_name().name() == "set"))
        .filter_map(|behaviour| descendant(behaviour, P, "cTn").and_then(|node| number(node, "dur")))
        .fold(0.0, f64::max);
    if longest <= 1.0 {
        0.0
    } else {
        longest / 1000.0
    }
}

/// Makes one change in a step, the rectangle worked out from the appearance before the step.
fn apply(change: Change, track: &mut Track, changes: &mut Changes, slide: Size) {
    match change {
        Change::Opacity(value) => changes.opacity = Some(value),
        Change::Rotate(by) => changes.rotation = Some(track.rotation + by),
        Change::Fill(color) => changes.fill = Some(color),
        Change::Color(color) => changes.color = Some(color),
        Change::Move(across, down) => {
            track.motion.0 += across;
            track.motion.1 += down;
            changes.rect = Some(moved(track, slide));
        }
        Change::Scale(across, down) => {
            track.motion.2 *= across;
            track.motion.3 *= down;
            changes.rect = Some(moved(track, slide));
        }
    }
}

/// The rectangle a step gives: the one before, its center moved and its size scaled.
fn moved(track: &Track, slide: Size) -> Rect {
    let before = track.rect;
    let (across, down, wide, high) = track.motion;
    let width = before.width * wide;
    let height = before.height * high;
    let centre_x = before.x + before.width / 2.0 + across * slide.width;
    let centre_y = before.y + before.height / 2.0 + down * slide.height;
    Rect::new(on_grid(centre_x - width / 2.0), on_grid(centre_y - height / 2.0), on_grid(width), on_grid(height))
}
