//! One page: a slide, or a slide at one click.
//!
//! A page is the slide's background, then the elements of its layout (those of the
//! theme first, unless the layout hides them: see [`decker_slides::Layout::resolved`]),
//! with their variables filled in, then the slide's own elements, the first at the back.

use decker_slides::{Colors, Element, Layout, Slide, SlideId, Theme};
use decker_text::{Inline, InlineKind, Text};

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
    /// The slide the element is drawn on.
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
    /// The colors of the roles of the theme on this slide.
    pub(super) colors: &'s Colors,
    /// Whether the slide is dark: its figures stand on a white plate.
    pub(super) dark: bool,
    /// The values of `{{slide}}`, `{{section}}`… while the elements of the layout are
    /// written; `None` for the slide's own elements, whose texts are written as they are.
    pub(super) variables: Option<&'s Variables>,
    /// The same values, whatever is being written: the number of a slide is one on the slide itself too.
    pub(super) values: &'s Variables,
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

/// A font of the slides, followed by the one that stands in for it where it is not found: slides
/// brought from PowerPoint name fonts decker cannot carry, and a talk in Verdana shown in the
/// letters of a book would look like another talk.
pub(super) fn font_value(family: &str) -> Value {
    match crate::fonts::stand_in(family) {
        Some(other) => {
            let same = crate::fonts::as_wide(family).iter().copied();
            let other = Some(other).filter(|other| !crate::fonts::as_wide(family).contains(other));
            Value::Array(std::iter::once(family).chain(same).chain(other).map(Value::string).collect())
        }
        None => Value::string(family),
    }
}

impl Writer<'_> {
    /// A call with a font, when there is one, and how far apart its lines are.
    pub(super) fn in_font(&self, call: Call, font: Option<&String>) -> Call {
        let Some(font) = font else { return call };
        let call = call.named("font", font_value(font));
        match self.options.leadings.of(font) {
            Some(leading) => call.named("leading", Value::Em(leading)),
            None => call,
        }
    }

    /// The call of a paragraph with the font it chose, when it did, and how much farther apart its lines are than
    /// those of the box, in another font.
    pub(super) fn in_own_font(&self, call: Call, font: Option<&String>, of_the_box: Option<&String>) -> Call {
        let Some(font) = font else { return call };
        let call = call.named("font", font_value(font));
        let leadings = &self.options.leadings;
        let farther = leadings.whole(Some(font)) - leadings.whole(of_the_box);
        let farther = (farther * 1000.0).round() / 1000.0;
        if farther == 0.0 {
            call
        } else {
            call.named("farther", Value::Em(farther))
        }
    }

    /// The call of a page with the font of its layout, which everything on it that names no
    /// font of its own is set in.
    pub(super) fn in_layout_font(&self, call: Call, layout: &Layout) -> Call {
        self.in_font(call, layout.style.font.as_ref())
    }

    /// Writes the pages of a slide: one, one a click, or its layers (see [`Pages`]).
    pub(super) fn write_slide(&mut self, index: usize, slide: &Slide, out: &mut Content) {
        let look = self.presentation.look_of(slide);
        let dark = look.is_dark();
        let (layout, colors) = (look.layout, look.colors);
        // From here on the roles of the theme are the colors they are on this slide.
        let layout = layout.painted(&colors);
        let slide = &slide.painted(&colors);
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let variables = Variables::of(self.presentation, index);
        self.number_notes(&layout, slide);
        let scene = Scene {
            slide: slide.id,
            index,
            click: None,
            layout: &layout,
            theme,
            colors: &colors,
            dark,
            variables: None,
            values: &variables,
            prints_notes: true,
            draft: false,
        };
        if let Pages::Elements(margin) = self.options.pages {
            return self.write_each(&scene, slide, f64::from(margin), out);
        }
        let layered = self.options.pages == Pages::Layers && slide.last_step() > 0;
        let clicks: Vec<Option<u32>> = match self.options.pages {
            Pages::Clicks => (0..=slide.last_step()).map(Some).collect(),
            Pages::Slides | Pages::Sheets(_) | Pages::Layers | Pages::Notes | Pages::Elements(_) => vec![None],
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
            self.foot_credits(&scene, slide, &mut body);
            // The bookmarks are given once a slide, on its first page.
            let marks = if rank == 0 { self.marks(slide) } else { Vec::new() };
            let call = match self.options.pages {
                Pages::Notes => self.notes_page(slide, &variables),
                Pages::Sheets(sheets) => Call::new("slides.on-sheet")
                    .named("sheets", super::sheet(sheets))
                    .named("rank", self.pages.len())
                    .named("width", Value::Pt(self.presentation.settings.size.width))
                    .named("height", Value::Pt(self.presentation.settings.size.height)),
                Pages::Slides | Pages::Clicks | Pages::Layers | Pages::Elements(_) => Call::new("slides.slide"),
            };
            // What the page holds comes last: see `on_last_page`.
            let call = self.in_layout_font(call, &layout);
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
        let on_sheet = matches!(self.options.pages, Pages::Sheets(_));
        self.texts.number_notes(NumberedNotes { next, printed, on_sheet });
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
