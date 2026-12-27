//! The layers of a slide with builds: what a window needs to play its clicks.
//!
//! A window that presents a slide moves, rotates and fades its elements, which a picture of
//! the whole slide does not allow. So the slide is typeset in pieces, laid one over the
//! other by the window in the order of [`LayerOf::rank`]:
//!
//! - the elements that never change, together: what is behind the first element that
//!   changes (with the background and the layout) is one picture, what is between two such
//!   elements is another;
//! - each element that changes, alone, unrotated, on a page of its own size with
//!   [`LAYER_MARGIN`] around it (what an element draws may go beyond its frame). It has
//!   one picture for each of its *states*: what it draws besides where it is (its size,
//!   its colors, the parts that have come);
//! - the credits printed at the edge of the slide, with the elements that do not change in front of
//!   the others;
//! - the notes at the foot of the slide, last, when it has any: one picture for each
//!   click that shows others. The elements only mark them.
//!
//! The place, the rotation and the opacity of an element are not drawn: the window gives them
//! (`appearanceAt` and `frameAt` in `timeline.ts` of the front end), from the same steps as
//! [`decker_slides::Appearance::at`].
//!
//! Before its layers, the slide is written whole, on a page that is not shown: the entries
//! cited are numbered in the order of the text, and that page keeps the order of the
//! editor's pages whatever the order of the layers.

use decker_slides::{Appearance, Element, ElementId, ElementKind, Part, Rect, Size, Slide};

use super::elements::Shown;
use super::page::{background, has_notes, notes_in, Scene};
use super::variables::Variables;
use super::{PageOf, Writer};
use crate::source::{Call, Content, Value};

/// The room left around the picture of an element on each side, in points: a text too
/// long for its box, a thick outline or an arrow head go beyond the frame.
pub const LAYER_MARGIN: f64 = 120.0;

/// Which picture of a slide's layers a page is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerOf {
    /// Which layer of the slide, from the back.
    pub rank: usize,
    /// The element it shows; `None` for what does not change, and for the notes.
    pub element: Option<ElementId>,
    /// The click its state starts at: it is shown until the next picture of the layer.
    pub from: u32,
    /// The size of the element's box in that state, without the margin around it; the
    /// size of the slide for a layer of no element.
    pub size: Size,
}

/// What an element draws at a click besides where it is: two clicks with the same state
/// share a picture.
#[derive(Debug, Clone, PartialEq)]
struct State {
    /// How it is shown, moved to the origin, unrotated, fully seen.
    shown: Shown,
    /// The click, when the elements inside it (a group) have builds of their own.
    inside: Option<u32>,
}

/// The state of an element at a click.
fn state(element: &Element, click: u32) -> State {
    let mut shown = Shown::of(element, Some(click));
    let Rect { width, height, .. } = shown.appearance.rect;
    let rect = Rect::new(LAYER_MARGIN, LAYER_MARGIN, width.max(0.0), height.max(0.0));
    shown.appearance = Appearance { rect, rotation: 0.0, opacity: 1.0, ..shown.appearance };
    let moving = element.kind.children().iter().any(|child| child.last_step() > 0);
    State { shown, inside: moving.then_some(click) }
}

/// The states of an element click by click, up to the last of the slide: each with the
/// click it starts at. Clicks where it is not seen need no picture (but it has at least
/// one, for a window that asks what an element never seen looks like).
fn states(element: &Element, last: u32) -> Vec<(u32, State)> {
    let mut found: Vec<(u32, State)> = Vec::new();
    for click in 0..=last {
        if element.appearance_at(click).opacity <= 0.0 {
            continue;
        }
        let now = state(element, click);
        if found.last().is_none_or(|(_, before)| *before != now) {
            found.push((click, now));
        }
    }
    if found.is_empty() {
        found.push((0, state(element, 0)));
    }
    found
}

/// The texts with a note that are shown at a click, in an element and those inside it:
/// two clicks that show the same share a picture of the notes.
fn notes_shown(element: &Element, click: u32) -> Vec<(ElementId, Part)> {
    if element.attrs.hidden || element.appearance_at(click).opacity <= 0.0 {
        return Vec::new();
    }
    let shown = Shown::of(element, Some(click));
    let mut found = Vec::new();
    for part in element.kind.parts() {
        let there = match (&part, &element.kind) {
            (Part::Paragraph(at), _) => shown.has(*at),
            (Part::Cell { row, column }, ElementKind::Table(table)) => shown.has_cell(&table.table, *row, *column),
            _ => true,
        };
        if there && element.kind.text(&part).is_some_and(|text| notes_in(text) > 0) {
            found.push((element.id, part));
        }
    }
    found.extend(element.kind.children().iter().flat_map(|child| notes_shown(child, click)));
    found
}

/// Whether an element is not on the pages at all.
fn left_out(element: &Element) -> bool {
    // What never changes and is hidden from the start is never seen.
    element.attrs.hidden || (element.last_step() == 0 && element.appearance_at(0).opacity <= 0.0)
}

impl Writer<'_> {
    /// Writes the layers of a slide, each picture a page.
    pub(super) fn write_layers(&mut self, scene: &Scene, slide: &Slide, variables: &Variables, out: &mut Content) {
        let last = slide.last_step();
        let scene = Scene { click: Some(0), prints_notes: false, ..*scene };
        let of_layout = Scene { variables: Some(variables), ..scene };
        let mut rank = 0;
        // The run of elements that do not change, being gathered: the layout's first.
        let mut still = Content::new();
        for element in &scene.layout.elements {
            self.element(&of_layout, element, None, &mut still);
        }
        let mut waiting = true;
        for element in slide.elements.iter().filter(|element| !left_out(element)) {
            if element.last_step() == 0 {
                self.element(&scene, element, None, &mut still);
                waiting = true;
                continue;
            }
            if waiting {
                self.still_layer(&scene, slide, rank, std::mem::take(&mut still), out);
                rank += 1;
                waiting = false;
            }
            for (from, state) in states(element, last) {
                let Rect { width, height, .. } = state.shown.appearance.rect;
                let mut body = Content::new();
                let scene = Scene { click: Some(state.inside.unwrap_or(0)), ..scene };
                self.placed(&scene, element, &state.shown, &mut body);
                let layer = LayerOf { rank, element: Some(element.id), from, size: Size { width, height } };
                self.layer(&scene, layer, LAYER_MARGIN, body, out);
            }
            rank += 1;
        }
        // In front of everything, where they are read whatever comes.
        waiting |= self.foot_credits(&scene, slide, &mut still);
        if waiting {
            self.still_layer(&scene, slide, rank, still, out);
            rank += 1;
        }
        self.notes_layer(&of_layout, slide, rank, out);
    }

    /// Writes a layer of elements that do not change; the first has the background.
    fn still_layer(&mut self, scene: &Scene, slide: &Slide, rank: usize, body: Content, out: &mut Content) {
        let size = self.presentation.settings.size;
        if rank > 0 {
            self.layer(scene, LayerOf { rank, element: None, from: 0, size }, 0.0, body, out);
            return;
        }
        let call = self.in_layout_font(Call::new("slides.slide"), scene.layout);
        out.value(call.named("background", background(scene, slide)).arg(body));
        let layer = Some(LayerOf { rank, element: None, from: 0, size });
        self.pages.push(PageOf { slide: scene.slide, click: None, layer });
    }

    /// Writes one picture of a layer, with a margin around its size.
    pub(super) fn layer(&mut self, scene: &Scene, layer: LayerOf, margin: f64, body: Content, out: &mut Content) {
        let call = self
            .in_layout_font(Call::new("slides.layer"), scene.layout)
            .named("width", Value::Pt(layer.size.width + 2.0 * margin))
            .named("height", Value::Pt(layer.size.height + 2.0 * margin));
        out.value(call.arg(body));
        self.pages.push(PageOf { slide: scene.slide, click: None, layer: Some(layer) });
    }

    /// Writes the notes at the foot of the slide, one picture a click that shows others:
    /// the elements that hold notes are written hidden, which prints their notes only.
    fn notes_layer(&mut self, of_layout: &Scene, slide: &Slide, rank: usize, out: &mut Content) {
        let of_layout = Scene { prints_notes: true, ..*of_layout };
        let mut noting: Vec<(Scene, &Element)> =
            of_layout.layout.elements.iter().filter(|one| has_notes(one)).map(|one| (of_layout, one)).collect();
        let of_slide = Scene { variables: None, ..of_layout };
        noting.extend(slide.elements.iter().filter(|one| has_notes(one)).map(|one| (of_slide, one)));
        if noting.is_empty() {
            return;
        }
        let size = self.presentation.settings.size;
        let mut before = None;
        for click in 0..=slide.last_step() {
            let now: Vec<_> = noting.iter().flat_map(|(_, one)| notes_shown(one, click)).collect();
            if before.as_ref() == Some(&now) {
                continue;
            }
            before = Some(now);
            let mut body = Content::new();
            for (scene, element) in &noting {
                self.element(&Scene { click: Some(click), ..*scene }, element, None, &mut body);
            }
            let mut hidden = Content::new();
            hidden.value(Call::new("hide").arg(body));
            let scene = of_slide;
            self.layer(&scene, LayerOf { rank, element: None, from: click, size }, 0.0, hidden, out);
        }
    }
}
