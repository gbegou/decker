//! One page: a slide, or a slide at one click.
//!
//! A page is the slide's background, then the elements of its layout (those of the
//! theme first, unless the layout hides them: see [`decker_slides::Layout::resolved`]),
//! with their variables filled in, then the slide's own elements, the first at the back.

use decker_slides::{Element, Layout, Slide, SlideId, Theme};
use decker_text::{Color, Inline, InlineKind, Text};

use super::variables::Variables;
use super::{color, PageOf, Pages, Writer};
use crate::source::{Call, Content, Value};
use crate::write::NumberedNotes;

/// What an element is drawn in: which slide, at which click, with which layout.
///
/// `#[derive(Clone, Copy)]` lets a scene be copied freely: it only holds references and
/// numbers.
#[derive(Clone, Copy)]
pub(super) struct Scene<'s> {
    /// The slide.
    pub(super) slide: SlideId,
    /// The rank of the slide, from 0: where an outline is.
    pub(super) index: usize,
    /// The click the page shows; `None` for the slide with no build played.
    pub(super) click: Option<u32>,
    /// The slide's layout, put together with its theme; an empty one for a slide that
    /// names none.
    pub(super) layout: &'s Layout,
    /// The layout's theme, when it has one: the style of a placeholder the layout does
    /// not have.
    pub(super) theme: Option<&'s Theme>,
    /// The values of `{{slide}}`, `{{section}}`… while the elements of the layout are
    /// written; `None` for the slide's own elements, whose texts are written as they are.
    pub(super) variables: Option<&'s Variables>,
    /// Whether the notes of the texts are printed at the foot of the page; a layer only
    /// marks them, and a layer of its own prints them.
    pub(super) prints_notes: bool,
    /// Whether the page is only typeset for the order of what it cites, never shown (see
    /// `layers.rs`).
    pub(super) draft: bool,
}

/// How many notes a text holds, those inside its notes too.
pub(super) fn notes_in(text: &Text) -> usize {
    let of = |inline: &Inline| match &inline.kind {
        InlineKind::Note(note) => 1 + notes_in(&note.content),
        _ => 0,
    };
    text.inlines().iter().map(of).sum()
}

/// White and black, for a text that must be read on any background.
const WHITE: Color = Color { red: 255, green: 255, blue: 255 };
/// See [`WHITE`].
const BLACK: Color = Color { red: 0, green: 0, blue: 0 };

/// The color of a text on a background: the one chosen, unless it cannot be told from the
/// background; then white or black. `None` stays `None` (black) where black is read.
fn readable(chosen: Option<Color>, behind: Color) -> Option<Color> {
    // The luminance and the contrast of the accessibility guidelines (WCAG 2). Below 2 to 1
    // even large letters are lost; between 2 and 4.5 the choice of the person stands.
    let light = |channel: u8| (f64::from(channel) / 255.0).powf(2.2);
    let luminance = |color: Color| 0.2126 * light(color.red) + 0.7152 * light(color.green) + 0.0722 * light(color.blue);
    let contrast = |color: Color| {
        let (one, other) = (luminance(color) + 0.05, luminance(behind) + 0.05);
        one.max(other) / one.min(other)
    };
    if contrast(chosen.unwrap_or(BLACK)) >= 2.0 {
        return chosen;
    }
    Some(if contrast(WHITE) > contrast(BLACK) { WHITE } else { BLACK })
}

/// The call of a page with the font of its layout, which everything on it that names no
/// font of its own is set in.
pub(super) fn in_layout_font(call: Call, layout: &Layout) -> Call {
    match &layout.style.font {
        Some(font) => call.named("font", font.as_str()),
        None => call,
    }
}

impl Writer<'_> {
    /// Writes the pages of a slide: one, one a click, or its layers (see [`Pages`]).
    pub(super) fn write_slide(&mut self, index: usize, slide: &Slide, out: &mut Content) {
        // `unwrap_or_default` gives an empty layout to a slide that names none.
        let mut layout = self.presentation.layout_of(slide).unwrap_or_default();
        // The text of a theme made for light slides is not seen on a dark layout, and black is
        // not either: what has no color of its own takes one that is read there.
        let behind = slide.attrs.background.or(layout.background).unwrap_or(WHITE);
        layout.style.color = readable(layout.style.color, behind);
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let variables = Variables::of(self.presentation, index, self.options.output);
        self.number_notes(&layout, slide);
        let scene = Scene {
            slide: slide.id,
            index,
            click: None,
            layout: &layout,
            theme,
            variables: None,
            prints_notes: true,
            draft: false,
        };
        let layered = self.options.pages == Pages::Layers && slide.last_step() > 0;
        let clicks: Vec<Option<u32>> = match self.options.pages {
            Pages::Clicks => (0..=slide.last_step()).map(Some).collect(),
            Pages::Slides | Pages::Layers | Pages::Notes => vec![None],
        };
        for (rank, click) in clicks.into_iter().enumerate() {
            let scene = Scene { click, draft: layered, ..scene };
            let mut body = Content::new();
            let of_layout = Scene { variables: Some(&variables), ..scene };
            for element in &layout.elements {
                self.element(&of_layout, element, None, &mut body);
            }
            for element in &slide.elements {
                self.element(&scene, element, None, &mut body);
            }
            // The bookmarks are given once a slide, on its first page.
            let marks = if rank == 0 { self.marks(slide) } else { Vec::new() };
            let call = match self.options.pages {
                Pages::Notes => self.notes_page(slide, &variables),
                Pages::Slides | Pages::Clicks | Pages::Layers => Call::new("slides.slide"),
            };
            // What the page holds comes last: see `on_last_page`.
            let call = in_layout_font(call, &layout);
            out.value(call.named("background", background(&scene, slide)).named("marks", marks).arg(body));
            self.pages.push(PageOf { slide: slide.id, click, layer: None });
        }
        if layered {
            self.write_layers(&scene, slide, &variables, out);
        }
    }

    /// The headings a slide gives the PDF's bookmarks: the section and the subsection it
    /// starts, and its title. No level is skipped, which PDF/UA refuses: the title of a slide
    /// outside any section is of the first level.
    fn marks(&mut self, slide: &Slide) -> Vec<Value> {
        let mark = |level: usize, title: &str| Value::dict([("level", level.into()), ("title", Value::string(title))]);
        let level = |open: [bool; 2]| 1 + open.into_iter().filter(|open| *open).count();
        let mut marks = Vec::new();
        if let Some(section) = &slide.attrs.section {
            marks.push(mark(1, section));
            self.open_marks = [true, false];
        }
        if let Some(subsection) = &slide.attrs.subsection {
            marks.push(mark(level([self.open_marks[0], false]), subsection));
            self.open_marks[1] = true;
        }
        let title = slide.title();
        if !title.is_empty() {
            marks.push(mark(level(self.open_marks), &title));
        }
        marks
    }

    /// Counts the notes of a slide that is not written, for the numbers of those after it.
    pub(super) fn pass_slide(&mut self, slide: &Slide) {
        let layout = self.presentation.layout_of(slide).unwrap_or_default();
        self.number_notes(&layout, slide);
    }

    /// Works out the number of the first note of each element of a slide: the notes count
    /// on from slide to slide, those of the layout first, and an element not seen yet at a
    /// click counts too, so that a note keeps its number from click to click.
    fn number_notes(&mut self, layout: &Layout, slide: &Slide) {
        self.first_notes.clear();
        for element in layout.elements.iter().chain(&slide.elements) {
            self.number_notes_of(element);
        }
    }

    /// The same for one element, then for those inside it.
    fn number_notes_of(&mut self, element: &Element) {
        if element.attrs.hidden {
            return;
        }
        self.first_notes.insert(element.id, self.notes_before + 1);
        let texts = element.kind.parts().into_iter().filter_map(|part| element.kind.text(&part).map(notes_in));
        self.notes_before += texts.sum::<usize>();
        for child in element.kind.children() {
            self.number_notes_of(child);
        }
    }

    /// Tells the writer of texts the number of the next note, before an element is written.
    pub(super) fn begin_notes(&mut self, element: &Element, printed: bool) {
        let next = self.first_notes.get(&element.id).copied().unwrap_or(1);
        self.texts.number_notes(NumberedNotes { next, printed });
    }
}

/// Whether an element holds a note, itself or in what it holds.
pub(super) fn has_notes(element: &Element) -> bool {
    let own = element.kind.parts().iter().filter_map(|part| element.kind.text(part)).any(|text| notes_in(text) > 0);
    own || element.kind.children().iter().any(has_notes)
}

/// The background of a slide: its own, else its layout's.
pub(super) fn background(scene: &Scene, slide: &Slide) -> Value {
    slide.attrs.background.or(scene.layout.background).map_or(Value::None, color)
}
