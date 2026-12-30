//! From a presentation to pages: the path of a document, for slides.
//!
//! A [`Presentation`] goes the same way as a document, with the same vocabulary:
//!
//! 1. [`write()`]: the presentation becomes Typst source, one page a slide (or a click,
//!    see [`Pages`]), of every slide or of the slides of one output (the talk or the
//!    handout, [`Options::output`]). Each element is placed at its rectangle, rotated by its rotation;
//!    what it is (`slides.text-box(..)`, `slides.picture(..)`…) is a call of a function
//!    of the template. The texts inside are written by the document's own writer of
//!    texts, so a citation, a formula or an acronym is printed as in a document.
//! 2. `template/slides.typ`: *how* a slide looks, in Typst, served as `/slides.typ`
//!    beside `decker.typ`, whose small functions it uses.
//! 3. [`typeset()`]: compiles; an element Typst refuses is set aside, shown as a box with
//!    the error, and the rest is compiled again ([`Typeset::diagnostics`] names the
//!    slide and the element).
//! 4. [`frames()`]: where each element's frame is on a page, for the canvas;
//!    [`geometry()`]: where the letters of its texts are, for the caret.
//! 5. Pages as SVG and the PDF come from [`crate::Compiled`], as for a document.
//!
//! # Where to start reading
//!
//! | File | What it holds |
//! |---|---|
//! | `mod.rs` | the options, what is written, the start of the source |
//! | `page.rs` | one page: the background, the layout's elements, the slide's |
//! | `layers.rs` | the layers of a slide with builds, for the windows that play it |
//! | `elements.rs` | one element: its place, its look at a click, groups |
//! | `text.rs` | text boxes, with the style of their placeholder and theme |
//! | `kinds.rs` | the other kinds: shapes, pictures, videos, tables, formulas, Typst, outlines |
//! | `notes_page.rs` | a slide with the speaker's notes under it |
//! | `variables.rs` | `{{slide}}`, `{{section}}`… in the texts of themes and layouts |
//! | `typeset.rs` | compiling, and setting aside what Typst refuses |
//! | `frames.rs` | where the elements are, for a click |
//! | `geometry.rs` | where the letters of their texts are, for the caret |

mod alone;
mod credits;
mod drawn;
mod elements;
mod frames;
mod geometry;
mod kinds;
mod layers;
mod notes_page;
mod page;
mod text;
mod typeset;
mod variables;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_builds;
#[cfg(test)]
mod tests_colors;
#[cfg(test)]
mod tests_credits;
#[cfg(test)]
mod tests_outputs;
#[cfg(test)]
mod tests_spacing;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use decker_doc::{BlockId, Document};
use decker_science::notations::NOTATIONS_MODULE;
use decker_slides::{Dash, ElementId, Output, Part, Presentation, Sheets, Slide, SlideId, Stroke};
use decker_text::{Paint, Way};

use crate::source::{Arg, Call, Content, Piece, Placed, Value};
use crate::write::{language, region, TextWriter};

pub use alone::stands_alone;
pub use credits::{corner_height, credits_away};
pub use drawn::{draw_element, DRAWN_MARGIN};
pub use frames::{design_frames, frames, hit, Frame};
pub use geometry::{geometry, goes_past, scales, sizes_of_words, ElementGeometry, SlideGeometry};
pub use layers::{LayerOf, LAYER_MARGIN};
pub use typeset::{typeset, typeset_after, Typeset};
pub use variables::Variables;

/// Which pages a presentation is typeset into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pages {
    /// One page a slide, with every element at its own place, as if no build had played:
    /// what the canvas edits, and what a handout prints.
    #[default]
    Slides,
    /// One page a click: a slide as first shown (click 0), then after each click, with
    /// the builds played up to it ([`decker_slides::Appearance::at`]). What a PDF to present
    /// from holds.
    Clicks,
    /// One page of paper a slide: the slide, smaller, and the speaker's notes under it. What
    /// a speaker prints. With the output of the talk, a slide that is only in the handout has its page too.
    Notes,
    /// The handout on paper: several slides on a page, with lines to write on or not.
    Sheets(Sheets),
    /// What a window plays a slide with: for a slide with builds, its layers (see
    /// [`LayerOf`]), each a page of its own, after a page of the whole slide that is not
    /// shown. A slide without builds is one page.
    Layers,
    /// One page an element of the slides themselves, alone and upright, on nothing: a page of its size with as many
    /// points around it. What a file of another program gets in place of an element it cannot hold.
    Elements(u16),
}

/// What [`write()`] is told besides the presentation.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// What the texts need, as for a document: the entries that can be cited, the acronyms,
    /// the notations, how tracked changes are shown. Its `failed` is not used: elements
    /// are set aside by [`Options::failed`].
    pub texts: crate::Options,
    /// One page a slide, or one a click.
    pub pages: Pages,
    /// The output made: only its slides are written, numbered among themselves. `None`
    /// (the editor's pages, and a drawing) writes every slide, drafts included.
    pub output: Option<Output>,
    /// The keys of the entries that only the slides left out cite: a file made of the rest is without them.
    pub left_out: BTreeSet<String>,
    /// Writes the pages of this slide only, with the numbers it has among the others: much
    /// quicker than all of them, and the same pages when it [`stands_alone`]. `None` writes them all.
    pub only: Option<SlideId>,
    /// The elements Typst could not typeset, with what it said: each is written as a box
    /// that says so, wherever it is drawn.
    pub failed: BTreeMap<ElementId, String>,
    /// With [`Pages::Notes`], writes the notes as plain words: they are typeset again so when
    /// Typst refused something in them (a formula with a mistake).
    pub plain_notes: bool,
    /// Leaves out the presentation's preamble ([`decker_slides::Settings::preamble`]):
    /// so it is typeset again when Typst refused the preamble itself.
    pub without_preamble: bool,
    /// The fonts of the texts that name none (no font of their own, of their
    /// placeholder or of their theme), tried in order; empty for decker's own. A drawing
    /// in a document is given the fonts of the document's text.
    pub fonts: Vec<String>,
    /// How far apart the lines of each font are ([`crate::Leadings`]): the fonts it does not hold are spaced as
    /// Fira Sans. [`typeset()`] fills it when it is empty.
    pub leadings: crate::Leadings,
}

/// Which slide a page shows, and at which click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageOf {
    /// The slide the page is of; a slide with builds has several pages.
    pub slide: SlideId,
    /// The click: 0 is the slide as first shown. `None` with [`Pages::Slides`], where no
    /// build is played.
    pub click: Option<u32>,
    /// The layer of the slide it is a picture of; `None` for a page of the whole slide.
    pub layer: Option<LayerOf>,
}

/// An element written in the source: of which slide (an element of a layout or a theme
/// is written on each slide that uses it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenElement {
    /// The slide it was written on.
    pub slide: SlideId,
    /// The element that was written.
    pub element: ElementId,
}

/// A text of an element that was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideText {
    /// The element the text belongs to.
    pub element: ElementId,
    /// Which text of the element; `None` for the text of a note inside one.
    pub part: Option<Part>,
    /// The name it has in the labels of the source (see [`crate::WrittenText::name`]).
    pub name: String,
    /// How many places it has.
    pub len: usize,
    /// The formulas in it that are printed as their source, with what is wrong.
    pub wrong: Vec<crate::write::WrongFormula>,
}

/// The source of a presentation and the way back from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The Typst source.
    pub source: String,
    /// What each page shows, in order: page 0 is `pages[0]`.
    pub pages: Vec<PageOf>,
    /// Where each element went in the source, in the order of the source. An element of
    /// a group is inside the group's range.
    pub elements: Vec<(Range<usize>, WrittenElement)>,
    /// Where the preamble went, when there is one.
    pub preamble: Option<Range<usize>>,
    /// The texts that were written: a number in [`Placed::text`] is a rank in this list.
    pub texts: Vec<SlideText>,
    /// Where the characters of those texts went in the source, in its order. With
    /// these, the letters of a text box are found as a document's are ([`geometry()`]).
    pub placed: Vec<Placed>,
}

/// The tag of the region of the preamble; those of the elements are their ranks in
/// [`Writer::regions`].
const PREAMBLE_TAG: usize = usize::MAX;

/// What the functions of this module share while a presentation is written.
struct Writer<'a> {
    /// The presentation being written.
    presentation: &'a Presentation,
    /// What was asked.
    options: &'a Options,
    /// The document's writer of texts.
    texts: TextWriter<'a>,
    /// Which text of which element each text number is, for those written here (the
    /// texts of notes are numbered by the writer of texts alone).
    parts: BTreeMap<usize, Part>,
    /// The elements written so far: the tag of a region is a rank in this list.
    regions: Vec<WrittenElement>,
    /// What each page shows, so far.
    pages: Vec<PageOf>,
    /// How many notes the slides written so far hold.
    notes_before: usize,
    /// Whether a section and a subsection are open: the level of the next title in the PDF.
    open_marks: [bool; 2],
    /// The number of the first note of each element of the slide being written.
    first_notes: BTreeMap<ElementId, usize>,
}

impl Writer<'_> {
    /// Notes an element as written on a slide and gives the tag of its region.
    fn tag(&mut self, slide: SlideId, element: ElementId) -> usize {
        self.regions.push(WrittenElement { slide, element });
        self.regions.len() - 1
    }

    /// Writes a text of an element; the characters written are noted under it.
    fn text(&mut self, text: &decker_text::Text, element: ElementId, part: Part) -> Content {
        // The writer of texts knows blocks; the element's id stands for one, and which
        // text of the element it is is kept here.
        let (content, number) = self.texts.text(text, BlockId(element.0), decker_doc::Part::Body);
        self.parts.insert(number, part);
        content
    }

    /// Writes the text of a cell: its lines, one under another when some are points of a list.
    fn cell_text(&mut self, text: &decker_text::Text, element: ElementId, part: Part) -> Content {
        let lines = decker_slides::cell::lines(text);
        if lines.iter().all(|line| line.point.is_none()) {
            let content = self.text(text, element, part);
            if !text.is_rtl() {
                return content;
            }
            let mut out = Content::new();
            out.value(Call::new("text").named("dir", Value::name("rtl")).arg(content));
            return out;
        }
        let ranges: Vec<_> = lines.iter().map(|line| line.range.clone()).collect();
        let (written, number) = self.texts.stretches(text, &ranges, BlockId(element.0), decker_doc::Part::Body);
        self.parts.insert(number, part);
        let mut call = Call::new("slides.lines");
        for (line, content) in lines.into_iter().zip(written) {
            let rtl = text.slice(line.range.clone()).is_ok_and(|words| words.is_rtl());
            let before = line.point.map_or(Value::None, |point| Value::string(&point.written()));
            call = call.arg(Value::Array(vec![
                before,
                Value::Content(content),
                Value::name(if rtl { "rtl" } else { "ltr" }),
            ]));
        }
        let mut out = Content::new();
        out.value(call);
        out
    }
}

/// A color as a Typst value: `rgb("#003366")`.
///
/// The roles of the theme were given their colors before (see `page.rs`): one left is black. A gradient is one of
/// Typst's own, which goes wherever a color does.
fn color(paint: impl Into<Paint>) -> Value {
    let paint = paint.into();
    if let Paint::Blend(blend) = paint {
        let mut call = Call::new("slides.blend");
        for stop in blend.stops() {
            call = call.arg(Value::Array(vec![color(stop.paint()), Value::Percent(f64::from(stop.at))]));
        }
        let call = match blend.way {
            Way::Line(angle) => call.named("angle", i64::from(angle)),
            Way::Around(x, y) => {
                let point = [x, y].map(|share| Value::Percent(f64::from(share)));
                call.named("around", Value::Array(point.to_vec()))
            }
        };
        return Value::Call(call);
    }
    let own = paint.fixed().unwrap_or(decker_slides::BLACK);
    let seen = paint.parts().1;
    // How much of it is seen is a fourth pair of digits, from 00 to ff.
    let clear = if seen < 100 { format!("{:02x}", u16::from(seen) * 255 / 100) } else { String::new() };
    Value::Call(Call::new("rgb").arg(own.to_hex() + &clear))
}

/// A color that may be absent, as a Typst value: `none` when it is.
fn maybe_color(maybe: Option<impl Into<Paint>>) -> Value {
    maybe.map_or(Value::None, color)
}

/// A line as a Typst stroke, `(paint: rgb(..), thickness: 2pt)`; `none` for none.
fn stroke(stroke: Option<Stroke>) -> Value {
    stroke.map_or(Value::None, |stroke| {
        let mut line = vec![("paint", color(stroke.color)), ("thickness", Value::Pt(stroke.width))];
        // Dashes and gaps, in widths of the line: those of PowerPoint. A dot is a dash of no length with round ends.
        let dashes: &[f64] = match stroke.dash {
            Dash::Solid => &[],
            Dash::Dashed => &[4.0, 3.0],
            Dash::Dotted => &[0.0, 2.0],
            Dash::DashDotted => &[4.0, 3.0, 1.0, 3.0],
        };
        if !dashes.is_empty() {
            line.push(("dash", Value::Array(dashes.iter().map(|long| Value::Pt(long * stroke.width)).collect())));
        }
        if stroke.dash == Dash::Dotted {
            line.push(("cap", Value::string("round")));
        }
        Value::dict(line)
    })
}

/// The document whose title block, bibliography and citation style the texts of a
/// presentation are written with. It has no blocks.
fn lender(presentation: &Presentation) -> Document {
    let mut document = Document::new();
    document.meta = presentation.meta.clone();
    document.layout.citations.style = presentation.settings.citation_style.clone();
    document
}

/// Writes a presentation as Typst source.
///
/// ```
/// use decker_slides::{Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, TextBody, TextBox};
/// use decker_typeset::slides::{self, Options, Pages};
/// use decker_typeset::{Engine, Files};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let attrs = ElementAttrs { rect: Rect::new(60.0, 40.0, 840.0, 80.0), ..ElementAttrs::default() };
/// let title = ElementKind::Text(TextBox { body: TextBody::plain(&["Why the sea rises"]), ..TextBox::default() });
/// presentation.push_element(&Container::Slide(slide), attrs, title);
///
/// let written = slides::write(&presentation, &Options::default());
/// assert_eq!(written.pages.len(), 1);
/// assert!(written.source.contains("Why the sea rises"));
/// let compiled = Engine::new().compile(&written.source, &Files::none())?;
/// assert_eq!(compiled.page_count(), 1);
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn write(presentation: &Presentation, options: &Options) -> Written {
    let document = lender(presentation);
    let (content, writer) = content(presentation, &document, options);
    let rendered = content.render();
    let mut elements = Vec::new();
    let mut preamble = None;
    for (range, tag) in rendered.regions {
        match writer.regions.get(tag) {
            Some(written) => elements.push((range, *written)),
            None => preamble = Some(range),
        }
    }
    let parts = writer.parts;
    let texts = writer.texts.into_texts().into_iter().enumerate().map(|(number, text)| SlideText {
        element: ElementId(text.block.0),
        part: parts.get(&number).cloned(),
        name: text.name,
        len: text.len,
        wrong: text.wrong,
    });
    Written {
        source: rendered.text,
        pages: writer.pages,
        elements,
        preamble,
        texts: texts.collect(),
        placed: rendered.placed,
    }
}

/// Writes a presentation as Typst source for a person to go on with, as
/// [`crate::write_readable`] does a document.
pub fn write_readable(presentation: &Presentation, options: &Options) -> String {
    write_readable_placed(presentation, options).0
}

/// A slide, or an element of it, and its place in the source, in bytes.
pub type SlidePlace = (SlideId, Option<ElementId>, Range<usize>);

/// As [`write_readable`], with the place of each slide, followed by those of its elements.
pub fn write_readable_placed(presentation: &Presentation, options: &Options) -> (String, Vec<SlidePlace>) {
    let document = lender(presentation);
    let (content, writer) = content(presentation, &document, options);
    let (mut source, parts) = content.readable(&crate::borrowed::rules(&options.texts.scripts));
    source.truncate(source.trim_end().len());
    source.push('\n');
    let mut places = Vec::new();
    // The preamble is a part too, without a tag of this writer.
    let slides = parts.into_iter().filter(|part| part.regions.iter().all(|(_, tag)| *tag < writer.regions.len()));
    for (part, page) in slides.zip(&writer.pages) {
        places.push((page.slide, None, part.range));
        let elements = part.regions.into_iter().filter_map(|(range, tag)| Some((writer.regions.get(tag)?, range)));
        places.extend(elements.map(|(written, range)| (page.slide, Some(written.element), range)));
    }
    (source, places)
}

/// A presentation as a tree of Typst, and the writer that made it. `document` is its
/// [`lender`].
fn content<'a>(presentation: &'a Presentation, document: &'a Document, options: &'a Options) -> (Content, Writer<'a>) {
    let texts = TextWriter::new(document, &options.texts);
    let mut writer = Writer {
        presentation,
        options,
        texts,
        parts: BTreeMap::new(),
        regions: Vec::new(),
        pages: Vec::new(),
        notes_before: 0,
        open_marks: [false; 2],
        first_notes: BTreeMap::new(),
    };
    let mut content = Content::new();
    content.pieces.push(Piece::Markup(String::from("#import \"decker.typ\"\n#import \"slides.typ\"\n")));
    if options.texts.notations.is_some() {
        content.pieces.push(Piece::Markup(format!("#import \"{NOTATIONS_MODULE}\": *\n")));
    }
    content.pieces.push(Piece::Markup(crate::write::imports(&options.texts)));
    let preamble = presentation.settings.preamble.trim();
    if !preamble.is_empty() && !options.without_preamble {
        let mut written = Content::new();
        written.pieces.push(Piece::Own(format!("{preamble}\n")));
        content.region(written, PREAMBLE_TAG);
    }
    content.rule(writer.presentation_call());
    writer.write_slides(&mut content);
    if let Some(bibliography) = writer.texts.bibliography() {
        on_last_page(&mut content, Call::new("slides.unseen").arg(bibliography));
    }
    (content, writer)
}

/// How the slides are put on the pages of a handout on paper, for the template.
fn sheet(sheets: Sheets) -> Value {
    Value::dict([("count", usize::from(sheets.sound().per_page).into()), ("lines", sheets.lines.into())])
}

/// Adds something to the last page: the list of entries, which Typst wants somewhere when
/// an entry is cited. Anything after the last page would make a page of its own.
fn on_last_page(content: &mut Content, call: Call) {
    // The last piece is the call of the last page, whose last argument is what the page
    // holds. `if let` with a pattern reaches inside both at once.
    if let Some(Piece::Value(Value::Call(page))) = content.pieces.last_mut() {
        if let Some(Arg { value: Value::Content(body), .. }) = page.args.last_mut() {
            body.value(call);
        }
    }
}

impl Options {
    /// Whether a slide has pages.
    pub fn has(&self, slide: &Slide) -> bool {
        self.output.is_none() || self.output_of(slide).is_some()
    }

    /// The output a slide is written for: `None` when it is left out, or for the pages of the editor. The
    /// speaker's notes are on paper: they have the slides of the talk, and those of the handout between them.
    fn output_of(&self, slide: &Slide) -> Option<Output> {
        let output = self.output?;
        let on_paper = (self.pages == Pages::Notes).then_some(Output::Handout);
        [Some(output), on_paper].into_iter().flatten().find(|output| slide.attrs.is_in(*output))
    }
}

impl Writer<'_> {
    /// Writes the pages of the slides asked for.
    fn write_slides(&mut self, content: &mut Content) {
        let only = self.options.only;
        // A slide keeps its rank among all: its section and numbers are worked out from it.
        let written = |slide: &&Slide| self.options.has(slide);
        let slides = self.presentation.slides().iter().enumerate().filter(|(_, slide)| written(slide));
        for (index, slide) in slides {
            match only {
                Some(only) if only != slide.id => self.pass_slide(slide),
                _ => self.write_slide(index, slide, content),
            }
            if only == Some(slide.id) {
                break;
            }
        }
    }

    /// The rule that sets up the pages and the text of the presentation.
    fn presentation_call(&self) -> Call {
        let size = self.presentation.settings.size;
        let meta = &self.presentation.meta;
        let authors = meta.printed_authors().map(|author| Value::string(&author.name)).collect();
        let title = meta.title.to_plain();
        let meta = Value::dict([
            ("title", if title.is_empty() { Value::None } else { Value::string(&title) }),
            ("authors", Value::Array(authors)),
            ("language", Value::string(&language(&meta.language))),
            ("region", region(&meta.language)),
        ]);
        let call = Call::new("slides.presentation")
            .named("width", Value::Pt(size.width))
            .named("height", Value::Pt(size.height))
            .named("meta", meta)
            .named("acronyms", self.texts.acronyms());
        let call = self.options.leadings.unnamed.map_or(call.clone(), |own| call.named("leading", Value::Em(own)));
        let call = match self.options.pages {
            Pages::Sheets(sheets) => call.named("sheets", sheet(sheets)),
            _ => call,
        };
        if self.options.fonts.is_empty() {
            return call;
        }
        let fonts = self.options.fonts.iter().map(|font| Value::string(font)).collect();
        call.named("fonts", Value::Array(fonts))
    }
}
