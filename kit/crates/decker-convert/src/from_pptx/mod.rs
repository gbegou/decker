//! A PowerPoint file (`.pptx`) read as a decker presentation: one written by PowerPoint,
//! by LibreOffice, or by decker's own export ([`crate::pptx`]).
//!
//! A `.pptx` is a zip archive of XML parts (see [`crate::pptx`] for its shape). This
//! module reads `ppt/presentation.xml` for the size of the slides, their order and their
//! sections, then:
//!
//! - each slide master as a theme: the name of its theme part, its colors (the accents
//!   as the palette) and fonts, its background, its shapes and its placeholders, the style
//!   of each from its list style and the master's text styles;
//! - each layout as a layout of that theme: its name, background, shapes and placeholders,
//!   and whether it hides the master's shapes;
//! - each slide: its name, layout, background, section, transition and tags (a
//!   hidden slide is in the handout only), its shapes, its
//!   builds (PowerPoint's animations of the main sequence) and its speaker notes;
//! - the title, the authors, the keywords and the language of `docProps/core.xml`.
//!
//! Shapes become elements: a text box or a placeholder a [`decker_slides::TextBox`], a
//! drawn shape a [`decker_slides::Shape`] (rectangles, ellipses, lines, arrows, paths),
//! a picture a [`decker_slides::PictureBox`] with its crop, mask and flipping, a table a
//! [`decker_slides::TableBox`], a group a [`decker_slides::Group`], a text box of one
//! formula a [`decker_slides::Formula`], a chart a [`decker_slides::TypstBox`], a SmartArt
//! diagram the group of its shapes. Formulas are read from Office math
//! ([`crate::math::from_omml`]); the slide number field is `{{slide}}`.
//!
//! A picture shown in other colors is saved in them (`recolored.rs`), and the room of a text box between its frame and
//! its text, which decker has fixed, changes the frame instead (`insets.rs`). A second size in a paragraph is not
//! read; macros are left out and said.
//!
//! Reading never fails on what PowerPoint wrote: what is not understood
//! (embedded objects, ink, sound) is left out and said, as a [`Diagnostic`]
//! whose code starts with `pptx.` and whose message names the slide.
//!
//! # What comes back different from decker's own export
//!
//! A presentation exported with [`crate::pptx::write`] and read back is the same
//! presentation, with these differences, which the format does not carry:
//!
//! - pictures come back under the names of the file (`media/image1.png`); a picture
//!   PowerPoint does not take (SVG, PDF), a video, an outline and a Typst element that could
//!   not be shown come back as what stood in their place (a still picture, a text box);
//!   a Typst element comes back whole, from the description of its placeholder;
//! - every layout belongs to the first theme (the file has one master), and those of
//!   other themes come back with their theme's style folded in; a layout's own fonts and
//!   colors, a subsection, a placeholder's prefix (written into each slide's text), a
//!   caption, a character style's name, and tracked changes (the text as it reads) are
//!   not kept;
//! - a theme with an accent and no palette comes back with the accent as its palette;
//!   a style of a placeholder equal to the theme's (the same size, color or font) comes
//!   back unset;
//! - languages: every run is written with its language, and a run in another language than
//!   the presentation's comes back with it (a file that does not name its own has the
//!   language most of its text is in); the usual region of a language is not kept
//!   (`fr-FR` is `fr`);
//! - formulas come back in Typst written anew (`omega` is `ω`); notes, citations,
//!   cross-references and acronyms come back as the words printed; a paragraph whose runs
//!   have several sizes or fonts comes back with the first; a text of one empty
//!   paragraph comes back empty;
//! - an element with the name PowerPoint would give it (`Text 3`, `Picture 2`) comes back
//!   without a name; the handles of a path that are at their node come back as none;
//! - builds: the first step of a click starts with it whatever its trigger; two steps of
//!   one element in one click that start together and last as long come back as one;
//!   ranks among the steps of a click are numbered again; a change at click 0 other than
//!   hiding is not written, and steps of the elements of a group neither;
//! - a table is never rotated, its columns come back without widths when they are all
//!   alike, and its header is one row at most;
//! - a broken line comes back dashed, dotted or both, whatever the length of its dashes; the room around a
//!   paragraph given as a share of a line comes back in points, for the size of its text;
//! - editions: PowerPoint has one switch, a hidden slide (`show="0"`), which it skips
//!   when presenting and prints. A slide in the handout only and a draft are both
//!   written hidden, and a hidden slide is read as in the handout only: a draft comes
//!   back in the handout only, and a slide in the talk only comes back everywhere.
//!
//! # The files of this module
//!
//! | file | reads |
//! |------|-------|
//! | `mod.rs` (this file) | the interface, the presentation part, what the others share |
//! | `xml.rs` | namespaces, helpers, units and colors |
//! | `master.rs` | slide masters as themes, layouts, placeholders and their styles |
//! | `slides.rs` | slides, their notes, sections, the properties of the file |
//! | `shapes.rs` | the shapes of a slide as elements: text boxes, shapes, groups |
//! | `text.rs` | text bodies: paragraphs, runs, fields, formulas |
//! | `pictures.rs` | pictures, videos and their files |
//! | `recolored.rs` | pictures shown in one or two colors |
//! | `spaces.rs` | the room above, under and between the lines of a paragraph |
//! | `fitted.rs` | the texts that shrink to fit, and the size PowerPoint gave them |
//! | `insets.rs` | the room between the frame of a box and its text |
//! | `tables.rs` | tables |
//! | `presets.rs` | the outlines of ready-made shapes, as paths |
//! | `charts/` | charts, as Typst; Word's too |
//! | `smartart.rs` | SmartArt, as the shapes it was drawn with; Word's too |
//! | `outline.rs` | SmartArt without its shapes, as Typst |
//! | `builds.rs` | animations as builds, and transitions |

mod backgrounds;
mod builds;
pub(crate) mod charts;
mod drawings;
mod fitted;
mod guides;
mod insets;
mod lists;
mod master;
mod outline;
mod pen;
mod pictures;
mod presets;
mod recolored;
mod shapes;
mod slides;
pub(crate) mod smartart;
mod spaces;
mod table_styles;
mod tables;
mod text;
mod tiled;
mod xml;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_colors;
#[cfg(test)]
mod tests_fitted;
#[cfg(test)]
mod tests_formulas;
#[cfg(test)]
mod tests_languages;
#[cfg(test)]
mod tests_lists;
#[cfg(test)]
mod tests_powerpoint;
#[cfg(test)]
mod tests_shapes;
#[cfg(test)]
mod tests_styles;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use decker_doc::{Align, Diagnostic, Place};
use decker_slides::{ElementId, Presentation, Size};
use decker_text::{Color, Paint, Role, Shade};
use roxmltree::Node;

use crate::from_docx::package::{Package, Relationship};
use crate::from_docx::File;
use crate::metafile;
use crate::ConvertError;
use xml::{child, children, number, points, relation, Scheme, P};

/// A PowerPoint file read as a decker presentation.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The presentation.
    pub presentation: Presentation,
    /// The files the presentation needs beside it, its pictures and videos, at the names
    /// it gives them.
    pub files: Vec<File>,
    /// What was not understood, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
    /// The texts that shrink to fit whose size the file says, and that size, as a share of their own.
    pub(crate) fitted: Vec<(ElementId, f64)>,
}

/// What the parts of this module share while a file is read.
struct Reader<'p> {
    /// The parts of the file.
    package: &'p Package,
    /// The presentation being built.
    presentation: Presentation,
    /// The masters read, by the names of their parts.
    masters: HashMap<String, master::Master>,
    /// The layouts read, by the names of their parts.
    layouts: HashMap<String, master::LayoutPart>,
    /// The files to write beside the presentation.
    files: Vec<File>,
    /// The name each part of the package was written under, by the part's name.
    written: HashMap<String, String>,
    /// The pictures that are the background of a master or a layout, which another background takes the place of.
    behind: HashSet<ElementId>,
    /// The layouts made for slides that do not take all of theirs, by its name and by what they leave
    /// (see [`backgrounds::Apart`]).
    apart: HashMap<(String, bool, bool, Option<String>), String>,
    /// What was not understood.
    diagnostics: Vec<Diagnostic>,
    /// The kinds of things already reported, each said once.
    said: BTreeSet<&'static str>,
    /// How the texts that fill no placeholder are aligned (`p:defaultTextStyle`).
    free: Option<Align>,
    /// Whether those texts are written from the right, when the file says.
    free_rtl: Option<bool>,
    /// Whether the text being read is in the place of the slide's number, where decker counts by itself.
    in_number: bool,
    /// The room around the paragraphs of the placeholder being read, by level.
    spaces: spaces::Levels,
    /// Whether a text in the placeholder being read shrinks to fit, when the text does not say.
    shrinks: bool,
    /// The texts of the slide being read that shrink, by their words, and the size each had reached.
    reached: Vec<(String, f64)>,
    /// Those of the slides read.
    fitted: Vec<(ElementId, f64)>,
    /// Whether the words of the text being read that say nothing of it are bold, where decker would not know.
    usual_bold: bool,
}

/// A part with shapes being read: a slide, a layout or a master.
#[derive(Default)]
struct Sheet {
    /// What the part is, for the messages: "Slide 3", "The layout “Title”".
    place: String,
    /// Its relationships, by their ids.
    relationships: HashMap<String, Relationship>,
    /// The colors of its theme.
    scheme: Scheme,
    /// The name of its theme part, for the backgrounds it names there.
    theme_part: String,
    /// The placeholders its own placeholders take from: the layout's for a slide (with
    /// the master's under them), the master's for a layout.
    placeholders: Vec<master::Spot>,
    /// The master's placeholders under a slide's layout, for a slide that fills one its
    /// layout does not have (LibreOffice writes its layouts empty).
    fallback: Vec<master::Spot>,
    /// The layout of a slide, which takes in the master's placeholders the slide fills.
    layout: Option<String>,
    /// The color decker gives by itself to a text of the slide without one, when PowerPoint would give it
    /// another: white on a dark slide of a light theme. A text of that color has none of its own.
    plain: Option<Color>,
    /// What is behind everything, on a slide.
    behind: Option<Color>,
}

impl Sheet {
    /// The color inside a shape: `None` for one that is not seen at all.
    fn paint(&self, holder: Node<'_, '_>) -> Option<Paint> {
        self.scheme.softened(holder).filter(|paint| paint.parts().1 > 0)
    }

    /// Whether the part is a slide, and not a layout or a master.
    fn is_slide(&self) -> bool {
        self.behind.is_some()
    }

    /// The color behind the elements.
    fn under(&self) -> Color {
        let theme = self.scheme.roles.as_ref().map(|roles| roles.background);
        self.behind.or(theme).unwrap_or(decker_slides::WHITE)
    }

    /// The color a paint is in PowerPoint.
    fn color_of(&self, paint: Paint) -> Color {
        let roles = self.scheme.roles.as_ref();
        roles.map_or_else(|| paint.fixed().unwrap_or(decker_slides::BLACK), |roles| roles.color(paint))
    }

    /// The color PowerPoint gives by itself to a text, where decker must say it: `None` when decker gives the
    /// same one by itself.
    fn text_color(&self, paint: Paint) -> Option<Paint> {
        let color = self.color_of(paint);
        let own = self.plain.or_else(|| self.scheme.roles.as_ref().map(|roles| roles.text));
        let seen = paint.parts().1;
        if color == own.unwrap_or(decker_slides::BLACK) && seen == 100 {
            return None;
        }
        // The text of the theme is not the text of this slide.
        let is_text = matches!(paint.parts().0, Shade::Theme(Role::Text));
        Some(if is_text { Paint::Fixed(color).seen_at(seen) } else { paint })
    }

    /// A line or the inside of a shape as PowerPoint has it: the color of the theme's text is said itself where
    /// decker gives the texts of this slide another.
    fn drawn(&self, paint: Paint) -> Paint {
        let is_text = matches!(paint.parts().0, Shade::Theme(Role::Text));
        if is_text && self.plain.is_some() {
            return Paint::Fixed(self.color_of(paint)).seen_at(paint.parts().1);
        }
        paint
    }

    /// A color of a text, unless it is the one it has anyway.
    fn chosen(&self, paint: Option<Paint>) -> Option<Paint> {
        paint.filter(|paint| self.plain.map(Paint::Fixed) != Some(*paint))
    }
}

/// Reads a PowerPoint file, given as its bytes, as a decker presentation.
///
/// ```
/// use decker_slides::{Container, ElementAttrs, ElementKind, Presentation, Rect, SlideAttrs, TextBody, TextBox};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let text = ElementKind::Text(TextBox { body: TextBody::plain(&["The moon pulls"]), ..TextBox::default() });
/// let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 300.0, 40.0), ..ElementAttrs::default() };
/// presentation.push_element(&Container::Slide(slide), attrs, text);
///
/// let printed = presentation.every_slide();
/// let written = decker_convert::pptx::write(&printed, std::path::Path::new("."))?;
/// let imported = decker_convert::from_pptx::read(&written.bytes)?;
/// // The file's slide master comes back as a theme; the slides as they were.
/// assert_eq!(imported.presentation.renumbered().slides(), presentation.renumbered().slides());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`ConvertError::Zip`] when the bytes are not a zip archive,
/// [`ConvertError::NotPowerPoint`] when the archive is not a presentation or its main
/// part is not well-formed XML. Anything else not understood is not an error: it is a
/// diagnostic.
pub fn read(bytes: &[u8]) -> Result<Imported, ConvertError> {
    let package = Package::read(bytes)?;
    let text = package
        .text("ppt/presentation.xml")
        .ok_or_else(|| ConvertError::NotPowerPoint(String::from("it has no ppt/presentation.xml")))?;
    let tree = roxmltree::Document::parse(&text)
        .map_err(|error| ConvertError::NotPowerPoint(format!("ppt/presentation.xml is not well formed: {error}")))?;
    let mut reader = Reader::new(&package);
    // The properties come first: the language of the presentation tells which runs have a
    // language of their own.
    reader.properties();
    let usual = xml::child(tree.root_element(), xml::P, "defaultTextStyle");
    (reader.free, reader.free_rtl) = (master::aligned(usual), master::written_from_the_right(usual));
    reader.presentation_part(tree.root_element());
    let Reader { presentation, files, diagnostics, fitted, .. } = reader;
    Ok(Imported { presentation, files, diagnostics, fitted })
}

/// Reads the PowerPoint file `from` and writes the decker presentation in the folder
/// `to`: `presentation.toml`, and beside it its pictures and videos.
///
/// # Errors
///
/// [`ConvertError::Io`] when `from` cannot be read or a file cannot be written, and the
/// errors of [`read`].
pub fn import(from: &Path, to: &Path, automatic: bool) -> Result<Imported, ConvertError> {
    let bytes =
        crate::files::source(from).map_err(|source| ConvertError::Io { path: from.display().to_string(), source })?;
    let mut imported = read(&bytes)?;
    imported.typed(automatic);
    let text = decker_slides::format::write(&imported.presentation).map_err(|error| ConvertError::Io {
        path: decker_slides::format::FILE_NAME.to_string(),
        source: std::io::Error::other(error.to_string()),
    })?;
    crate::files::write(to, decker_slides::format::FILE_NAME, text.as_bytes())?;
    for file in &imported.files {
        crate::files::write(to, &file.name, &file.content)?;
    }
    Ok(imported)
}

impl Imported {
    /// Puts the numbers and the footers typed on every slide in the layouts (`automatic`), or says that they are typed.
    fn typed(&mut self, automatic: bool) {
        use decker_slides::edit::{Command, Editor, Selection, Stamp};
        let (numbers, footers) = decker_slides::edit::repeated_boxes(&self.presentation);
        if numbers.max(footers) == 0 {
            return;
        }
        if automatic {
            let nothing = Selection::Slides(Vec::new());
            let done = Editor::new(&mut self.presentation, Stamp::default()).run(Command::ShareRepeated, &nothing);
            if done.is_ok() {
                return;
            }
        }
        let what = match (numbers, footers) {
            (0, _) => format!("The same footer is typed on {footers} slides"),
            (_, 0) => format!("The slide number is typed on {numbers} slides"),
            _ => format!("The slide number is typed on {numbers} slides, and a footer too"),
        };
        let message = format!("{what}: it does not follow when you move or add slides.");
        let hint =
            "In Stage, choose \"Automatic numbers and footers\" in the Insert menu. With the command line, import \
                    with --automatic-numbers.";
        self.diagnostics.push(Diagnostic::note(TYPED, decker_doc::Place::Document, message).with_hint(hint));
    }
}

/// The code of what is said of numbers and footers typed on every slide.
const TYPED: &str = "pptx.typed-numbers";

/// The colors of a part of theme; none when it is not there.
fn scheme_of(package: &Package, theme: Option<&str>) -> Scheme {
    let text = theme.and_then(|part| package.text(part)).unwrap_or_default();
    let Ok(tree) = roxmltree::Document::parse(&text) else { return Scheme::default() };
    let colors = xml::descendant(tree.root_element(), xml::A, "clrScheme");
    colors.map(Scheme::read).unwrap_or_default()
}

impl<'p> Reader<'p> {
    /// A reader of a package, with nothing read.
    fn new(package: &'p Package) -> Reader<'p> {
        Reader {
            package,
            presentation: Presentation::new(),
            masters: HashMap::new(),
            layouts: HashMap::new(),
            files: Vec::new(),
            written: HashMap::new(),
            behind: HashSet::new(),
            apart: HashMap::new(),
            diagnostics: Vec::new(),
            said: BTreeSet::new(),
            free: None,
            free_rtl: None,
            in_number: false,
            spaces: spaces::Levels::default(),
            shrinks: false,
            reached: Vec::new(),
            fitted: Vec::new(),
            usual_bold: false,
        }
    }

    /// Reports something about a place of the presentation ("Slide 3").
    fn warn(&mut self, place: &str, code: &'static str, message: &str) {
        self.diagnostics.push(Diagnostic::warning(code, Place::Document, format!("{place}: {message}")));
    }

    /// Reports something once for the whole file, however often it comes, naming the
    /// first place it was seen.
    fn once(&mut self, place: &str, code: &'static str, message: &str) {
        if self.said.insert(code) {
            self.warn(place, code, message);
        }
    }

    /// The text of a part, checked to be XML; `None`, reported, when the part is not
    /// there or not well-formed XML.
    fn text_of(&mut self, part: &str, place: &str) -> Option<String> {
        let text = self.package.text(part);
        let well_formed = text.as_deref().is_some_and(|text| roxmltree::Document::parse(text).is_ok());
        if !well_formed {
            self.warn(place, "pptx.part", &format!("The part {part} is missing or not well formed: it is left out."));
            return None;
        }
        text
    }

    /// `ppt/presentation.xml`: the size of the slides, then the masters with their
    /// layouts, then the slides in order with their sections.
    fn presentation_part(&mut self, root: Node<'_, '_>) {
        if let Some(size) = child(root, P, "sldSz") {
            let width = number(size, "cx").map_or(960.0, points);
            let height = number(size, "cy").map_or(540.0, points);
            self.presentation.settings.size = Size { width, height };
        }
        let relationships = self.package.relationships("ppt/presentation.xml");
        let masters = child(root, P, "sldMasterIdLst").into_iter().flat_map(|list| children(list, P, "sldMasterId"));
        for master in masters {
            let target = relation(master, "id").and_then(|id| relationships.get(id)).map(|found| found.target.clone());
            if let Some(target) = target {
                self.master_part(&target);
            }
        }
        let mut slides = Vec::new();
        for slide in child(root, P, "sldIdLst").into_iter().flat_map(|list| children(list, P, "sldId")) {
            let id = slide.attribute("id").unwrap_or_default().to_string();
            let target = relation(slide, "id").and_then(|id| relationships.get(id)).map(|found| found.target.clone());
            if let Some(target) = target {
                slides.push((id, target));
            }
        }
        if self.presentation.meta.language.is_empty() {
            self.presentation.meta.language = self.common_language(&slides);
        }
        let sections = slides::sections(root);
        for (rank, (id, part)) in slides.iter().enumerate() {
            self.slide_part(rank, part, sections.get(id).cloned());
        }
        self.left_behind();
    }

    /// Says what of the whole file is not in the presentation, or not as it was.
    fn left_behind(&mut self) {
        const PLACE: &str = "The presentation";
        if self.package.bytes("ppt/vbaProject.bin").is_some() {
            let message = "Its macros (VBA) were left out: decker does not run them.";
            self.warn(PLACE, "pptx.macros", message);
        }
        let hidden = |slide: &&decker_slides::Slide| !slide.attrs.only.is_empty();
        let hidden = self.presentation.slides().iter().filter(hidden).count();
        if hidden > 0 {
            let message = if hidden == 1 {
                String::from(
                    "One hidden slide is now shown in the handout only. You can change it in the slide's panel.",
                )
            } else {
                format!("{hidden} hidden slides are now shown in the handout only. You can change it in their panels.")
            };
            self.warn(PLACE, "pptx.hidden", &message);
        }
    }

    /// The name a part of the package is written under beside the presentation
    /// (`media/image1.png` for `ppt/media/image1.png`), putting its bytes among the
    /// files the first time.
    fn file_of(&mut self, part: &str) -> Option<String> {
        if let Some(name) = self.written.get(part) {
            return Some(name.clone());
        }
        let mut bytes = self.package.bytes(part)?.to_vec();
        let mut file = part.rsplit('/').next().unwrap_or(part).to_string();
        if metafile::is_metafile(&file) {
            // Without one, the file stays as it is: the picture says it cannot be shown.
            if let Ok(drawn) = metafile::svg(&bytes) {
                file = format!("{}.svg", file.rsplit_once('.').map_or(&*file, |(stem, _)| stem));
                bytes = drawn.svg.into_bytes();
                if drawn.incomplete {
                    let message =
                        "A picture of Windows (EMF or WMF) holds things decker does not draw: compare it with \
                                   the original.";
                    self.warn(&file, "pptx.metafile", message);
                }
            }
        }
        let name = self.put(&file, bytes);
        self.written.insert(part.to_string(), name.clone());
        Some(name)
    }

    /// Puts a file among those written beside the presentation, and gives its name there.
    fn put(&mut self, file: &str, content: Vec<u8>) -> String {
        let mut name = format!("media/{file}");
        // Two parts of one file name in different folders are told apart.
        let mut rank = 1;
        while self.files.iter().any(|written| written.name == name) {
            rank += 1;
            name = format!("media/{rank}-{file}");
        }
        self.files.push(File { name: name.clone(), content });
        name
    }
}
