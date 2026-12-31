//! A presentation as a PowerPoint file (`.pptx`): for a talk given from someone else's
//! computer, or for co-authors who work in PowerPoint.
//!
//! # What a `.pptx` is
//!
//! A `.pptx` file is a zip archive of XML parts tied by relationships, as a Word file is
//! (see [`crate::docx`]):
//!
//! ```text
//! [Content_Types].xml                       the type of each part
//! _rels/.rels                               where the presentation is
//! docProps/core.xml                         title and authors
//! ppt/presentation.xml                      the list of slides, their size, the sections
//! ppt/slideMasters/slideMaster1.xml         the slide master: decker's theme
//! ppt/slideLayouts/slideLayout1.xml …       the layouts, with their placeholders
//! ppt/theme/theme1.xml                      the theme's colors and fonts
//! ppt/slides/slide1.xml …                   the slides
//! ppt/notesSlides/notesSlide1.xml …         the speaker notes
//! ppt/media/image1.png …                    the pictures
//! ```
//!
//! A slide is a tree of shapes (`p:spTree`): `p:sp` (a text box or a drawn shape, which
//! may hold text), `p:pic` (a picture), `p:graphicFrame` (a table), `p:grpSp` (a group).
//! Each has a frame (`a:xfrm`): its place and size in English Metric Units, its orientation. Its
//! text is a `p:txBody` of paragraphs (`a:p`) made of runs (`a:r`), as in Word:
//!
//! ```xml
//! <p:sp>
//!   <p:nvSpPr><p:cNvPr id="2" name="Title 2"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
//!   <p:spPr><a:xfrm><a:off x="731520" y="342900"/><a:ext cx="10728960" cy="1028700"/></a:xfrm></p:spPr>
//!   <p:txBody><a:bodyPr anchor="t"/><a:lstStyle/>
//!     <a:p><a:r><a:rPr b="1"/><a:t>The moon pulls</a:t></a:r></a:p>
//!   </p:txBody>
//! </p:sp>
//! ```
//!
//! A shape that fills a placeholder of its layout says so (`p:ph`) and takes from it what
//! it does not set: the layout from the master, the master from its text styles.
//!
//! # What is written
//!
//! - The size of the slides; the first theme as the slide master, with its colors and
//!   fonts (`theme1.xml`), its background, its elements and its placeholders; every
//!   layout, with its background, elements and placeholders and the style of their text;
//!   the themes slides use as layouts.
//! - Slides with their layout, name, background, section (PowerPoint's sections) and
//!   editions (a slide not in the talk is a hidden slide, `show="0"`), and
//!   their elements: text boxes with paragraphs, runs and their character styles, bullets
//!   and their levels, alignment; pictures with their crop, mask and flipping; shapes,
//!   lines, arrows and paths; tables with merged cells, fills and rules; groups; rotations.
//! - Formulas as Office math (the Word export's [`crate::math::omml`]), in the text and
//!   as elements of their own, each text with a picture of it for the programs that do not read Office math
//!   (`mc:AlternateContent`, in `typst.rs`); lines and arrows that touch a shape as connectors attached to it
//!   (`connectors.rs`); speaker notes; the slide number as PowerPoint's field
//!   (`{{slide}}` in a text); transitions; builds as PowerPoint's animations (fades in
//!   and out, motion, growing, rotating, colors).
//!
//! What PowerPoint cannot be given is not dropped silently: each such place is a
//! [`Diagnostic`] naming its slide in what [`write()`] gives. A Typst element is a chart
//! of PowerPoint when its source is one decker made and nobody rewrote; otherwise a picture, with its source in its
//! description.
//!
//! # The files of this module
//!
//! | file | holds |
//! |------|-------|
//! | `markup.rs` | small pieces of XML, PowerPoint's units, relationships |
//! | `package.rs` | the parts around the slides: presentation, types, properties |
//! | `master.rs` | the slide master, the layouts and the theme part |
//! | `shrunk.rs` | how much smaller the texts are that shrink to fit their box |
//! | `slides.rs` | slides, their backgrounds and their notes |
//! | `elements.rs` | elements: text boxes, shapes, formulas, groups and the rest |
//! | `text.rs` | text bodies: paragraphs, runs, fields, formulas in the text |
//! | `looks.rs` | the alignment and the style a text takes from its placeholder or its shape |
//! | `variables.rs` | what a layout says of each slide: its section, its title |
//! | `cited.rs` | citations and the list of the entries cited |
//! | `pictures.rs` | pictures and their files |
//! | `films.rs` | videos |
//! | `charts.rs` | Typst elements that are charts, as PowerPoint's own |
//! | `typst.rs` | the other Typst elements, as pictures |
//! | `connectors.rs` | lines and arrows, attached to what they touch |
//! | `tables.rs` | tables |
//! | `builds.rs` | builds as animations, and transitions |

mod builds;
mod charts;
mod cited;
mod connectors;
mod credits;
mod elements;
pub(crate) mod films;
pub(crate) mod lists;
pub(crate) mod looks;
pub(crate) mod markup;
mod master;
mod notations;
mod package;
mod pictures;
mod shrunk;
mod slides;
mod tables;
mod text;
mod typst;
mod variables;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_charts;
#[cfg(test)]
mod tests_elements;
#[cfg(test)]
mod tests_layouts;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use decker_doc::{Diagnostic, Place, Printed};
use decker_science::notations::NotationSet;
use decker_slides::{Colors, ElementId, Layout, PlaceholderStyle, Presentation, SlideAttrs};
use decker_text::Color;

use crate::anonymous::Cleaner;
use crate::docx::formula::Symbols;
use crate::docx::pictures::Media;
use crate::from_pptx::charts::OfficeChart;
use crate::ConvertError;
pub(crate) use charts::{role_named, SOURCE_SPACE};
pub(crate) use markup::slot;
use markup::Relations;
pub(crate) use package::DEFAULT_SECTION;
pub(crate) use typst::TYPST_TITLE;

/// A presentation written as a PowerPoint file.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The `.pptx` file: a zip archive, ready to be saved.
    pub bytes: Vec<u8>,
    /// What could not be written as the presentation has it, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// What the functions of this module share while a presentation is written.
struct Writer<'a> {
    /// The presentation.
    presentation: &'a Presentation,
    /// The colors of the master: what the roles of the theme are in the file.
    colors: Colors,
    /// Its folder, where its pictures are read from.
    folder: &'a Path,
    /// Its notations, if it has some: the long and short forms of its acronyms.
    notations: Option<&'a NotationSet>,
    /// What the names of its notations stand for in a formula, by language.
    symbols: Symbols<'a>,
    /// The language of the element being written, when it has one (`ElementAttrs::language`).
    element_language: Option<String>,
    /// The language of the passage the formula or acronym being written stands in.
    atom_language: Option<String>,
    /// Whether the run being written has Arabic, whose font is then named.
    arabic: bool,
    /// The bibliography and how citations are printed.
    bibliography: crate::cited::Bibliography,
    /// The list of the entries cited is written.
    listed: bool,
    /// The pictures and the films put in the package so far.
    media: Vec<Media>,
    /// What paints the pictures PowerPoint does not take, made for the first of them.
    engine: Option<decker_typeset::Engine>,
    /// What the Typst elements are drawn with, besides their source: the notations and the definitions of the
    /// folder, read for the first of them.
    drawing_texts: Option<decker_typeset::Options>,
    /// The charts put in the package so far.
    charts: Vec<OfficeChart>,
    /// What takes the metadata out of the pictures and the films of an anonymous file.
    cleaner: Cleaner,
    /// The acronyms already written in full.
    expanded: BTreeSet<String>,
    /// The last number given to a field (the slide number), whose id PowerPoint wants
    /// unique.
    fields: usize,
    /// Whether PowerPoint counts the slides as decker does (see `variables.rs`).
    counted_alike: bool,
    /// The text being written is the stand-in of a shape for programs that do not read
    /// Office math: its formulas are written as their source.
    math_as_text: bool,
    /// Where the formula being written stands, when it is one displayed alone in its paragraph (`m:jc`).
    alone: Option<&'static str>,
    /// How much smaller the texts that do not fit in their box are.
    scales: BTreeMap<ElementId, f64>,
    /// That of the element being written.
    scale: Option<f64>,
    /// The elements whose sides hold connectors.
    held: Vec<ElementId>,
    /// Whether the words of the text being written say that they are not bold, against their placeholder.
    not_bold: bool,
    /// The text written last held a formula as Office math, so that its shape needs a
    /// stand-in (see `elements.rs`).
    wrote_math: bool,
    /// The kinds of problems reported once for the whole file.
    said: BTreeSet<&'static str>,
    /// What could not be written as it is.
    diagnostics: Vec<Diagnostic>,
}

/// A part with shapes being written: a slide, a layout, the master.
struct Part {
    /// What its ids name: its layout, its pictures, its links.
    relations: Relations,
    /// The last id given to a shape: PowerPoint wants them unique in a part.
    shape_id: u32,
    /// Where it is, in words, for the diagnostics: "Slide 3", "The layout “Title”".
    place: String,
    /// The rank of the slide, from 0, for a slide: what its outline and its fields show.
    slide: Option<usize>,
    /// The films on it.
    films: Vec<films::Film>,
    /// The color of a text without one, when it is not the one PowerPoint would give it (the master's).
    text: Option<Color>,
    /// The style of the placeholder being filled, for the signs of its lists.
    list: PlaceholderStyle,
    /// Whether it is a dark slide, whose figures stand on a white plate.
    dark: bool,
    /// Whether the group being written is turned, or one around it.
    turned: bool,
    /// The layout and the background its drawings are made for.
    drawn_on: SlideAttrs,
}

impl Part {
    /// A new part, `place` naming it in diagnostics.
    fn new(place: String, slide: Option<usize>) -> Part {
        // Id 1 is the list of shapes itself.
        Part {
            relations: Relations::default(),
            shape_id: 1,
            place,
            slide,
            films: Vec::new(),
            text: None,
            list: PlaceholderStyle::default(),
            dark: false,
            turned: false,
            drawn_on: SlideAttrs::default(),
        }
    }

    /// An id for a new shape.
    fn next_id(&mut self) -> u32 {
        self.shape_id += 1;
        self.shape_id
    }
}

/// The first theme, which is the master, as a layout put together with it.
fn master_look(presentation: &Presentation) -> Layout {
    let theme = presentation.themes().first();
    theme.map(|theme| theme.as_layout().resolved(Some(theme))).unwrap_or_default()
}

/// Writes a presentation as a PowerPoint file. `folder` is the presentation's folder,
/// where its pictures are read. Its notations give the forms of its acronyms and what the
/// names in its formulas stand for.
///
/// ```
/// use decker_doc::Asked;
/// use decker_slides::{
///     Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, TextBody, TextBox,
/// };
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let attrs = ElementAttrs { rect: Rect::new(60.0, 40.0, 840.0, 80.0), ..ElementAttrs::default() };
/// let title = ElementKind::Text(TextBox { body: TextBody::plain(&["Why the sea rises"]), ..TextBox::default() });
/// presentation.push_element(&Container::Slide(slide), attrs, title);
///
/// let printed = presentation.every_slide();
/// let written = decker_convert::pptx::write(&printed, std::path::Path::new("."))?;
/// assert!(written.bytes.starts_with(b"PK"), "a zip archive");
/// assert!(written.diagnostics.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`ConvertError::Zip`] if the archive cannot be made, which no presentation is known to
/// cause. A picture that is not there is not an error: it is a diagnostic, and a
/// placeholder stands in its place.
pub fn write(printed: &Printed<'_, Presentation>, folder: &Path) -> Result<Written, ConvertError> {
    let (numbered, notations) = (printed.with_numbers(), printed.notations());
    let presentation = &credits::spelled_out(&numbered, notations);
    let (bibliography, diagnostics) = cited::bibliography(presentation, folder);
    let mut writer = Writer {
        presentation,
        // As they look: the text of a dark theme that chose no color for it is white.
        colors: presentation.look_on(master_look(presentation), None).colors,
        folder,
        notations,
        symbols: Symbols::new(notations, &presentation.meta.language),
        element_language: None,
        atom_language: None,
        arabic: false,
        bibliography,
        listed: false,
        media: Vec::new(),
        engine: None,
        drawing_texts: None,
        charts: Vec::new(),
        cleaner: Cleaner::of(printed),
        expanded: BTreeSet::new(),
        fields: 0,
        counted_alike: variables::counted_alike(presentation),
        math_as_text: false,
        alone: None,
        scales: BTreeMap::new(),
        scale: None,
        held: Vec::new(),
        not_bold: false,
        wrote_math: false,
        said: BTreeSet::new(),
        diagnostics,
    };
    writer.scales = writer.scales_of_texts();
    let parts = writer.parts();
    let mut diagnostics = writer.diagnostics;
    diagnostics.extend(writer.cleaner.finish());
    Ok(Written { bytes: crate::docx::package::zip(&parts)?, diagnostics })
}

/// Writes a presentation, whose folder is `from`, as the PowerPoint file `to`, making the
/// folders it is in. Gives the diagnostics of [`write()`].
///
/// # Errors
///
/// [`ConvertError::Io`] when the file cannot be written, [`ConvertError::Zip`] as for
/// [`write()`].
pub fn export(printed: &Printed<'_, Presentation>, from: &Path, to: &Path) -> Result<Vec<Diagnostic>, ConvertError> {
    let written = write(printed, from)?;
    let io = |source| ConvertError::Io { path: to.display().to_string(), source };
    if let Some(parent) = to.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(to, &written.bytes).map_err(io)?;
    log::info!("PowerPoint file written, {} bytes: {}", written.bytes.len(), to.display());
    Ok(written.diagnostics)
}

impl Writer<'_> {
    /// Reports something about a place of the presentation (`place` is "Slide 3", "The
    /// layout “Title”"…).
    fn warn(&mut self, place: &str, code: &'static str, message: &str) {
        self.diagnostics.push(Diagnostic::warning(code, Place::Document, format!("{place}: {message}")));
    }

    /// Reports something once for the whole file, however often it comes.
    fn once(&mut self, code: &'static str, message: &str) {
        if self.said.insert(code) {
            self.diagnostics.push(Diagnostic::note(code, Place::Document, message));
        }
    }
}
