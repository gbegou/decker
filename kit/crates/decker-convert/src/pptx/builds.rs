//! Builds as PowerPoint's animations, and transitions.
//!
//! PowerPoint keeps a slide's animations in a timing tree (`p:timing`): a main sequence
//! (`mainSeq`) of clicks, each click a list of groups that start one after the other
//! ("after previous"), each group a list of effects that start together ("with
//! previous"). An effect (`p:par` with a `p:cTn` that says its class: `entr`, `exit`,
//! `emph`, `path`) holds behaviors, each on one shape (`p:spTgt spid`):
//!
//! | decker's step changes | PowerPoint's effect |
//! |---|---|
//! | the opacity to 1 | a fade in (`entr`): `style.visibility` set, `animEffect` in |
//! | the opacity to 0 | a fade out (`exit`) |
//! | the opacity to something between | transparency (`emph`, `style.opacity` set) |
//! | the rectangle | a motion path of its center (`path`) and a scale about it (`emph`) |
//! | the rotation | a spin (`emph`, `animRot`) |
//! | the fill, the color of the text | a fill color, a font color (`emph`, `animClr`) |
//!
//! An element hidden at click 0 and never shown is hidden in the file (`hidden="1"`); one
//! hidden at 0 and shown later is hidden by its fade in, as PowerPoint does. Other
//! changes at click 0, and the builds of elements inside groups, have no counterpart:
//! they are reported.
//!
//! The paragraphs of a text that comes part by part are a fade in each, on the paragraph
//! (`p:txEl`, `p:pRg`) rather than the shape. PowerPoint cannot show a table row by row,
//! nor draw a plot step by step: such an element comes whole at the click of its first
//! part, and is reported.
//!
//! A step's length, wait and easing are its effect's `dur`, `delay`, `accel` and `decel`.
//! A step that changes several things is several effects of one click, the first starting
//! as the step does, the others with it. A click where nothing changes is not written.
//!
//! The transition of a slide is `p:transition` (`p:fade`, `p:push`), its length an
//! extension of PowerPoint 2010 (`p14:dur`) offered with `mc:AlternateContent`.

use std::borrow::Cow;

use decker_slides::{Appearance, Easing, Effect, Element, Rect, RevealBy, Size, Slide, Step, Transition, Trigger};
use decker_text::Paint;

use super::films::Film;
use super::markup::{angle, rgb, share};
use super::{Part, Writer};

/// Whether an element is hidden from the start and no build ever shows it.
pub(super) fn hidden(element: &Element) -> bool {
    let steps = &element.attrs.steps;
    let at_start = Appearance::at(element.attrs.rect, element.attrs.rotation, steps, 0);
    at_start.opacity <= 0.0 && !steps.iter().any(|step| step.at > 0 && step.changes.opacity.is_some_and(|o| o > 0.0))
}

/// Gives the ids of the nodes of the timing tree, which PowerPoint wants unique.
struct Clock {
    /// The last id given.
    last: u32,
}

impl Clock {
    /// A new id.
    fn next(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
}

/// One step to play, with what it plays on.
struct Played<'s> {
    /// The step. (`Cow` holds either a lent step of the element, or one made here for a
    /// part that is revealed.)
    step: Cow<'s, Step>,
    /// The element's shape.
    shape: u32,
    /// The paragraph of the shape it plays on; `None` for the whole shape.
    paragraph: Option<u32>,
    /// How the element looks before the step.
    before: Appearance,
}

/// One behavior of an effect: PowerPoint's number for the effect, its class, and its
/// XML.
type Behaviour = (u32, &'static str, String);

impl Writer<'_> {
    /// The timing tree of a slide (empty when nothing changes), `shapes` the ids of the
    /// shapes of its elements.
    pub(super) fn timing(&mut self, part: &Part, slide: &Slide, shapes: &[u32]) -> String {
        let changes_at_start = slide.elements.iter().flat_map(|element| &element.attrs.steps);
        if changes_at_start.filter(|step| step.at == 0).any(|step| !only_hides(step)) {
            let message = "PowerPoint cannot change an element before the first click: the change was left out.";
            self.warn(&part.place, "pptx.build", message);
        }
        if slide.elements.iter().any(|element| whole_reveal(element).is_some()) {
            let message = "PowerPoint cannot reveal a table or a drawing by part: it appears whole.";
            self.warn(&part.place, "pptx.reveal", message);
        }
        let size = self.presentation.settings.size;
        // Ids 1 and 2 are the root of the tree and the main sequence.
        let mut clock = Clock { last: 2 };
        let mut clicks = String::new();
        for click in 0..=slide.last_step() {
            let films: Vec<u32> =
                part.films.iter().filter(|film| film.from == Some(click)).map(|film| film.shape).collect();
            let played = if click == 0 { Vec::new() } else { played(slide, shapes, click) };
            if !played.is_empty() || !films.is_empty() {
                clicks.push_str(&click_node(&mut clock, &played, size, (click, &films)));
            }
        }
        let films = films_nodes(&mut clock, &part.films);
        if clicks.is_empty() && films.is_empty() {
            return String::new();
        }
        format!(
            "<p:timing><p:tnLst><p:par><p:cTn id=\"1\" dur=\"indefinite\" restart=\"never\" nodeType=\"tmRoot\">\
             <p:childTnLst><p:seq concurrent=\"1\" nextAc=\"seek\"><p:cTn id=\"2\" dur=\"indefinite\" \
             nodeType=\"mainSeq\"><p:childTnLst>{clicks}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt=\"onPrev\" \
             delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt=\"onNext\" \
             delay=\"0\"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq>{films}</p:childTnLst></p:cTn>\
             </p:par></p:tnLst>{}</p:timing>",
            paragraph_builds(slide, shapes)
        )
    }

    /// The transition of a slide: nothing for a cut.
    pub(super) fn transition(&mut self, place: &str, transition: Transition) -> String {
        let effect = match transition.effect {
            Effect::Cut => return String::new(),
            Effect::Fade => "<p:fade/>",
            Effect::Push => "<p:push dir=\"l\"/>",
        };
        if transition.duration < 0.0 {
            self.warn(place, "pptx.transition", "A transition with a negative duration was set to 0 s.");
        }
        let milliseconds = milliseconds(transition.duration);
        // Without the extension, PowerPoint knows three speeds only.
        let speed = match milliseconds {
            0..=600 => "fast",
            601..=900 => "med",
            _ => "slow",
        };
        format!(
            "<mc:AlternateContent><mc:Choice Requires=\"p14\"><p:transition spd=\"{speed}\" p14:dur=\"{milliseconds}\">\
             {effect}</p:transition></mc:Choice><mc:Fallback><p:transition spd=\"{speed}\">{effect}</p:transition>\
             </mc:Fallback></mc:AlternateContent>"
        )
    }
}

/// The steps of a click, in the order they play: by their rank, then by their element.
fn played<'s>(slide: &'s Slide, shapes: &[u32], click: u32) -> Vec<Played<'s>> {
    let mut played = Vec::new();
    for (rank, element) in slide.elements.iter().enumerate() {
        for (index, step) in element.attrs.steps.iter().enumerate().filter(|(_, step)| step.at == click) {
            let before = appearance_before(element, index);
            let shape = shapes.get(rank).copied().unwrap_or_default();
            played.push((step.order, rank, Played { step: Cow::Borrowed(step), shape, paragraph: None, before }));
        }
        for (step, paragraph) in revealed_at(element, click) {
            let before = element.appearance_at(click);
            let shape = shapes.get(rank).copied().unwrap_or_default();
            played.push((0, rank, Played { step: Cow::Owned(step), shape, paragraph, before }));
        }
    }
    // `sort_by_key` keeps the order of steps whose keys are equal.
    played.sort_by_key(|(order, rank, _)| (*order, *rank));
    played.into_iter().map(|(_, _, played)| played).collect()
}

/// The click an element revealed by parts PowerPoint does not know comes whole at;
/// `None` for any other element.
fn whole_reveal(element: &Element) -> Option<u32> {
    let reveal = element.attrs.reveal.filter(|_| element.reveal_parts() > 0)?;
    (reveal.by != RevealBy::Paragraphs).then_some(reveal.from)
}

/// The list of the texts built paragraph by paragraph, which PowerPoint keeps beside the
/// timing tree (`p:bldLst`); empty when there is none.
fn paragraph_builds(slide: &Slide, shapes: &[u32]) -> String {
    let mut builds = String::new();
    for (element, shape) in slide.elements.iter().zip(shapes) {
        if element.reveal_parts() > 0 && whole_reveal(element).is_none() {
            builds.push_str(&format!("<p:bldP spid=\"{shape}\" grpId=\"0\" build=\"p\"/>"));
        }
    }
    if builds.is_empty() {
        return builds;
    }
    format!("<p:bldLst>{builds}</p:bldLst>")
}

/// The parts of an element that come at a click, as fades in: each with the paragraph it
/// is, or the whole element when its parts cannot be shown one by one.
fn revealed_at(element: &Element, click: u32) -> Vec<(Step, Option<u32>)> {
    if let Some(from) = whole_reveal(element) {
        return (from == click).then(|| (Step::appear(click), None)).into_iter().collect();
    }
    let clicks = (0..).zip(element.reveal_clicks());
    clicks.filter(|(_, at)| *at == click).map(|(paragraph, _)| (Step::appear(click), Some(paragraph))).collect()
}

/// Whether a step only hides its element (opacity 0), which a step at click 0 may do.
fn only_hides(step: &Step) -> bool {
    let changes = &step.changes;
    changes.opacity == Some(0.0)
        && changes.rect.is_none()
        && changes.rotation.is_none()
        && changes.fill.is_none()
        && changes.color.is_none()
}

/// How an element looks before its step of rank `index`: its own appearance with the changes
/// of the steps that come before it, at earlier clicks or earlier in its list.
fn appearance_before(element: &Element, index: usize) -> Appearance {
    let at = element.attrs.steps.get(index).map_or(0, |step| step.at);
    let earlier: Vec<Step> = element
        .attrs
        .steps
        .iter()
        .enumerate()
        .filter(|(rank, step)| step.at < at || (step.at == at && *rank < index))
        .map(|(_, step)| Step { at: 0, ..step.clone() })
        .collect();
    Appearance::at(element.attrs.rect, element.attrs.rotation, &earlier, 0)
}

/// The node of one click: its groups one after the other, each starting when the one
/// before has ended. `films` are the shapes of the films that start at it; click 0 is the opening of the
/// slide.
fn click_node(clock: &mut Clock, played: &[Played<'_>], slide: Size, (at, films): (u32, &[u32])) -> String {
    let click = clock.next();
    let mut groups = String::new();
    let mut effects = String::new();
    // When the group being written starts, and when the effects so far end, in
    // milliseconds from the click.
    let (mut start, mut end) = (0_i64, 0_i64);
    for (rank, one) in played.iter().enumerate() {
        let after = rank > 0 && one.step.trigger == Trigger::After;
        if after {
            groups.push_str(&group_node(clock, start, &effects));
            effects.clear();
            start = end;
        }
        let node = if rank == 0 {
            "clickEffect"
        } else if after {
            "afterEffect"
        } else {
            "withEffect"
        };
        effects.push_str(&step_effects(clock, one, node, slide));
        end = end.max(start + milliseconds(one.step.delay) + milliseconds(one.step.duration));
    }
    for (rank, shape) in films.iter().enumerate() {
        let node = if rank > 0 || !played.is_empty() { "withEffect" } else { "afterEffect" };
        effects.push_str(&play(clock, *shape, node));
    }
    groups.push_str(&group_node(clock, start, &effects));
    // What comes with the slide starts when the main sequence (node 2) does.
    let opening = if at == 0 { "<p:cond evt=\"onBegin\" delay=\"0\"><p:tn val=\"2\"/></p:cond>" } else { "" };
    format!(
        "<p:par><p:cTn id=\"{click}\" fill=\"hold\"><p:stCondLst><p:cond delay=\"indefinite\"/>{opening}</p:stCondLst>\
         <p:childTnLst>{groups}</p:childTnLst></p:cTn></p:par>"
    )
}

/// The effect that starts a film.
fn play(clock: &mut Clock, shape: u32, node: &str) -> String {
    format!(
        "<p:par><p:cTn id=\"{}\" presetID=\"1\" presetClass=\"mediacall\" presetSubtype=\"0\" fill=\"hold\" \
         nodeType=\"{node}\"><p:stCondLst><p:cond delay=\"0\"/></p:stCondLst><p:childTnLst><p:cmd type=\"call\" \
         cmd=\"playFrom(0.0)\"><p:cBhvr><p:cTn id=\"{}\" dur=\"1\" fill=\"hold\"/><p:tgtEl><p:spTgt spid=\"{shape}\"/>\
         </p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par>",
        clock.next(),
        clock.next()
    )
}

/// The films of a slide in its timing tree: whether each starts again at its end, and is heard.
fn films_nodes(clock: &mut Clock, films: &[Film]) -> String {
    let node = |film: &Film| {
        let again = if film.looping { " repeatCount=\"indefinite\"" } else { "" };
        let mute = if film.sound { "" } else { " mute=\"1\"" };
        format!(
            "<p:video><p:cMediaNode vol=\"80000\"{mute}><p:cTn id=\"{}\"{again} fill=\"hold\" display=\"0\"><p:stCondLst>\
             <p:cond delay=\"indefinite\"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid=\"{}\"/></p:tgtEl>\
             </p:cMediaNode></p:video>",
            clock.next(),
            film.shape
        )
    };
    films.iter().map(node).collect()
}

/// A group of effects that start together, `start` milliseconds after the click.
fn group_node(clock: &mut Clock, start: i64, effects: &str) -> String {
    format!(
        "<p:par><p:cTn id=\"{}\" fill=\"hold\"><p:stCondLst><p:cond delay=\"{start}\"/></p:stCondLst>\
         <p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par>",
        clock.next()
    )
}

/// Seconds as milliseconds.
fn milliseconds(seconds: f64) -> i64 {
    (seconds.max(0.0) * 1000.0).round() as i64
}

/// The effects of one step: one for each thing it changes, the first of node type
/// `node`, the others with it. `slide` is the size of the slides, which motion paths are
/// measured in.
///
/// PowerPoint finds an effect by a number and a class (`presetID`, `presetClass`), which are its own: 8 of
/// `emph` is "Spin". They only name the effect in its list; the XML beside them is what plays.
fn step_effects(clock: &mut Clock, played: &Played<'_>, node: &str, slide: Size) -> String {
    let step = &played.step;
    let duration = milliseconds(step.duration).max(1);
    let target = match played.paragraph {
        None => format!("<p:tgtEl><p:spTgt spid=\"{}\"/></p:tgtEl>", played.shape),
        Some(at) => format!(
            "<p:tgtEl><p:spTgt spid=\"{}\"><p:txEl><p:pRg st=\"{at}\" end=\"{at}\"/></p:txEl></p:spTgt></p:tgtEl>",
            played.shape
        ),
    };
    let mut behaviours: Vec<Behaviour> = Vec::new();
    if let Some(opacity) = step.changes.opacity {
        behaviours.push(visibility(clock, opacity, duration, &target));
    }
    if let Some(rect) = step.changes.rect {
        behaviours.extend(motion(clock, played.before.rect, rect, duration, &target, slide));
    }
    if let Some(rotation) = step.changes.rotation {
        let turn = format!(
            "<p:animRot by=\"{}\"><p:cBhvr><p:cTn id=\"{}\" dur=\"{duration}\" fill=\"hold\"/>{target}<p:attrNameLst>\
             <p:attrName>r</p:attrName></p:attrNameLst></p:cBhvr></p:animRot>",
            angle(rotation - played.before.rotation),
            clock.next()
        );
        behaviours.push((8, "emph", turn));
    }
    if let Some(color) = step.changes.fill {
        behaviours.push((1, "emph", color_change(clock, "fillcolor", color, duration, &target)));
    }
    if let Some(color) = step.changes.color {
        behaviours.push((3, "emph", color_change(clock, "style.color", color, duration, &target)));
    }
    let easing = match step.easing {
        Easing::Linear => "",
        Easing::EaseIn => " accel=\"50000\"",
        Easing::EaseOut => " decel=\"50000\"",
        Easing::EaseInOut => " accel=\"50000\" decel=\"50000\"",
    };
    let delay = milliseconds(step.delay);
    let mut out = String::new();
    for (rank, (preset, class, behaviour)) in behaviours.into_iter().enumerate() {
        let node = if rank == 0 { node } else { "withEffect" };
        out.push_str(&format!(
            "<p:par><p:cTn id=\"{}\" presetID=\"{preset}\" presetClass=\"{class}\" presetSubtype=\"0\" fill=\"hold\" \
             grpId=\"0\" nodeType=\"{node}\"{easing}><p:stCondLst><p:cond delay=\"{delay}\"/></p:stCondLst>\
             <p:childTnLst>{behaviour}</p:childTnLst></p:cTn></p:par>",
            clock.next()
        ));
    }
    out
}

/// A change of opacity: a fade in to 1, a fade out to 0, transparency in between.
fn visibility(clock: &mut Clock, opacity: f64, duration: i64, target: &str) -> Behaviour {
    // A setting that holds from `delay` on, taking `length` milliseconds (1 for at once).
    let set = |clock: &mut Clock, delay: i64, length: i64, attribute: &str, value: &str| {
        format!(
            "<p:set><p:cBhvr><p:cTn id=\"{}\" dur=\"{length}\" fill=\"hold\"><p:stCondLst><p:cond delay=\"{delay}\"/>\
             </p:stCondLst></p:cTn>{target}<p:attrNameLst><p:attrName>{attribute}</p:attrName></p:attrNameLst>\
             </p:cBhvr><p:to><p:strVal val=\"{value}\"/></p:to></p:set>",
            clock.next()
        )
    };
    let fade = |clock: &mut Clock, way: &str| {
        format!(
            "<p:animEffect transition=\"{way}\" filter=\"fade\"><p:cBhvr><p:cTn id=\"{}\" dur=\"{duration}\"/>\
             {target}</p:cBhvr></p:animEffect>",
            clock.next()
        )
    };
    if opacity >= 1.0 {
        let shown = set(clock, 0, 1, "style.visibility", "visible");
        (10, "entr", format!("{shown}{}", fade(clock, "in")))
    } else if opacity <= 0.0 {
        let faded = fade(clock, "out");
        (10, "exit", format!("{faded}{}", set(clock, duration - 1, 1, "style.visibility", "hidden")))
    } else {
        // PowerPoint's transparency holds the value for the length of the effect.
        (9, "emph", set(clock, 0, duration, "style.opacity", &opacity.to_string()))
    }
}

/// A change of rectangle: its center moved along a path, measured in shares of the
/// slide, and its size scaled about its center.
fn motion(clock: &mut Clock, before: Rect, after: Rect, duration: i64, target: &str, slide: Size) -> Vec<Behaviour> {
    let centre = |rect: Rect| (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let ((from_x, from_y), (to_x, to_y)) = (centre(before), centre(after));
    // `{}` writes the shortest form of a number that reads back the same.
    let path = format!("M 0 0 L {} {} E", (to_x - from_x) / slide.width, (to_y - from_y) / slide.height);
    let moved = format!(
        "<p:animMotion origin=\"layout\" path=\"{path}\" pathEditMode=\"relative\" ptsTypes=\"\"><p:cBhvr>\
         <p:cTn id=\"{}\" dur=\"{duration}\" fill=\"hold\"/>{target}<p:attrNameLst><p:attrName>ppt_x</p:attrName>\
         <p:attrName>ppt_y</p:attrName></p:attrNameLst></p:cBhvr></p:animMotion>",
        clock.next()
    );
    let mut behaviours = vec![(0, "path", moved)];
    let resized = after.width != before.width || after.height != before.height;
    if before.width > 0.0 && before.height > 0.0 && resized {
        let scale = format!(
            "<p:animScale><p:cBhvr><p:cTn id=\"{}\" dur=\"{duration}\" fill=\"hold\"/>{target}</p:cBhvr>\
             <p:by x=\"{}\" y=\"{}\"/></p:animScale>",
            clock.next(),
            share(after.width / before.width),
            share(after.height / before.height)
        );
        behaviours.push((6, "emph", scale));
    }
    behaviours
}

/// A change of color: of the fill (`fillcolor`) or of the text (`style.color`).
fn color_change(clock: &mut Clock, attribute: &str, color: Paint, duration: i64, target: &str) -> String {
    // The color of text is that of the runs inside the shape.
    let children = if attribute == "style.color" { " override=\"childStyle\"" } else { "" };
    format!(
        "<p:animClr clrSpc=\"rgb\" dir=\"cw\"><p:cBhvr{children}><p:cTn id=\"{}\" dur=\"{duration}\" fill=\"hold\"/>\
         {target}<p:attrNameLst><p:attrName>{attribute}</p:attrName></p:attrNameLst></p:cBhvr><p:to>{}</p:to>\
         </p:animClr>",
        clock.next(),
        rgb(color)
    )
}
