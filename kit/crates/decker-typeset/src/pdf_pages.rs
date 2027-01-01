//! A PDF made elsewhere (a Beamer talk, a PowerPoint export), read to be presented by
//! decker Talk: its pages drawn as SVG pictures, their sizes, and their links.
//!
//! decker writes PDF with Typst; reading one is another matter. It is done with `hayro`,
//! the PDF reader Typst itself uses to put a PDF picture in a page (so it is already part
//! of the program): pure Rust, Apache-2.0, with the fonts a PDF may leave out (the
//! standard fourteen) built in. Nothing is fetched from anywhere.
//!
//! A page is drawn as SVG, the very form the pages of a presentation take, so a window shows
//! a page of a PDF as it shows a slide, sharp at any size. A page of a Beamer talk made with
//! `show notes on second screen` is twice as wide: its left half is the slide, its right half
//! the notes. [`PagePart`] draws one half.

use std::collections::HashMap;
use std::sync::Arc;

use hayro::{InterpreterSettings, Pdf};
use hayro_syntax::object::{Array, Dict, Name, Object, ObjectIdentifier};
use hayro_syntax::page::Page;
use kurbo::Point;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which part of a page to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum PagePart {
    /// The whole page.
    Whole,
    /// Its left half: the slide of a page whose right half holds the notes.
    Left,
    /// Its right half: the notes.
    Right,
}

/// What a window needs to know of a PDF before it draws a page.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PdfLayout {
    /// The pages, in order.
    pub pages: Vec<PdfPageLayout>,
}

/// One page of a PDF: its size and its links.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PdfPageLayout {
    /// Its width as shown, in points (a page turned a quarter has width and height swapped).
    pub width: f64,
    /// Its height as shown, in points.
    pub height: f64,
    /// The places on it that lead somewhere.
    pub links: Vec<PdfLink>,
}

/// A place on a page that leads somewhere when clicked.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PdfLink {
    /// Its left edge, as a fraction of the page's width (0 left, 1 right).
    pub x: f64,
    /// Its top edge, as a fraction of the page's height (0 top, 1 bottom).
    pub y: f64,
    /// Its width, as a fraction of the page's width.
    pub width: f64,
    /// Its height, as a fraction of the page's height.
    pub height: f64,
    /// Where it leads.
    pub target: LinkTarget,
}

/// Where a link of a PDF leads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum LinkTarget {
    /// Another page of the same PDF, by its rank from 0.
    Page(u32),
    /// An address outside (a web page, a mail address), as the PDF writes it.
    Address(String),
}

/// A PDF read, ready to draw its pages. Cheap to share between threads: the bytes are read
/// once and the pages are found again for each drawing.
#[derive(Clone)]
pub struct PdfPages {
    /// The document, as `hayro` reads it.
    pdf: Arc<Pdf>,
}

/// Why a PDF could not be read.
#[derive(Debug, thiserror::Error)]
#[error("This file is not a readable PDF ({0}).")]
pub struct PdfReadError(String);

impl PdfPages {
    /// Reads a PDF from its bytes.
    ///
    /// # Errors
    ///
    /// When the bytes are not a PDF this reader understands, or it has no page.
    pub fn read(bytes: Vec<u8>) -> Result<PdfPages, PdfReadError> {
        let pdf = Pdf::new(Arc::new(bytes)).map_err(|error| PdfReadError(format!("{error:?}")))?;
        if pdf.pages().is_empty() {
            return Err(PdfReadError("it has no page".to_string()));
        }
        Ok(PdfPages { pdf: Arc::new(pdf) })
    }

    /// How many pages it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Whether it has no page (never, once read: [`PdfPages::read`] refuses such a file).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The size of a page as shown, in points: width and height; `None` when there is no such page.
    #[must_use]
    pub fn size(&self, rank: usize) -> Option<(f64, f64)> {
        let (width, height) = self.pdf.pages().get(rank)?.render_dimensions();
        Some((f64::from(width), f64::from(height)))
    }

    /// The sizes and links of every page.
    #[must_use]
    pub fn layout(&self) -> PdfLayout {
        let pages = self.pdf.pages();
        let ranks: HashMap<ObjectIdentifier, u32> = pages
            .iter()
            .enumerate()
            .filter_map(|(rank, page)| Some((page.raw().obj_id()?, u32::try_from(rank).ok()?)))
            .collect();
        let names = NamedDestinations::of(&self.pdf);
        let pages = pages
            .iter()
            .map(|page| {
                let (width, height) = page.render_dimensions();
                let links = links_of(page, &ranks, &names);
                PdfPageLayout { width: f64::from(width), height: f64::from(height), links }
            })
            .collect();
        PdfLayout { pages }
    }

    /// A page drawn as an SVG picture, whole or one half; `None` when there is no such page.
    #[must_use]
    pub fn svg(&self, rank: usize, part: PagePart) -> Option<String> {
        let page = self.pdf.pages().get(rank)?;
        let svg = smoothed(&hayro_svg::convert(page, &InterpreterSettings::default()));
        let (width, height) = page.render_dimensions();
        Some(cropped(&svg, f64::from(width), f64::from(height), part))
    }
}

/// How `hayro-svg` ends the element of a picture that the PDF does not ask to interpolate.
const PIXELATED: &str = r#"image-rendering: pixelated""#;
/// The size, in pixels, under which a picture keeps its squares: a small table of colors, a QR code.
const SMALL: u32 = 64;

/// The page with its pictures drawn smoothly at any size, as programs that show PDF files do.
///
/// A PDF says of each picture whether to interpolate it, and hardly any program that writes one does (nor does Typst). A
/// window takes that by the letter: it then drops lines of pixels from a plot shown smaller than it is, and its axes with
/// them. A very small picture is left: its pixels are meant to be seen.
fn smoothed(svg: &str) -> String {
    let mut parts = svg.split(PIXELATED);
    // `mut`: the pieces are put together again, each with its own way to draw.
    let mut smooth = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let is_small = [" width=\"", " height=\""].iter().any(|name| last_number(&smooth, name) < SMALL);
        smooth.push_str(if is_small { PIXELATED } else { "image-rendering: auto" });
        smooth.push_str(part);
    }
    smooth
}

/// The number of the last attribute `name` in some SVG; 0 when it has none.
fn last_number(svg: &str, name: &str) -> u32 {
    let value = svg.rsplit_once(name).and_then(|(_, after)| after.split('"').next());
    value.and_then(|number| number.parse().ok()).unwrap_or(0)
}

/// An SVG picture of a page cut to one part: the picture is put inside another, whose
/// view box shows only that part. The whole page is given back as it is.
fn cropped(svg: &str, width: f64, height: f64, part: PagePart) -> String {
    let half = width / 2.0;
    let left = match part {
        PagePart::Whole => return svg.to_string(),
        PagePart::Left => 0.0,
        PagePart::Right => half,
    };
    // The inner picture keeps its own size; the outer one is half as wide and looks at
    // one half. An XML declaration may only come first: it is left out of the inner one.
    let inner = svg.strip_prefix("<?xml").and_then(|rest| rest.split_once("?>")).map_or(svg, |(_, rest)| rest);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{half}" height="{height}" viewBox="{left} 0 {half} {height}">{inner}</svg>"#
    )
}

/// The links of a page, with their places as fractions of the page.
fn links_of(page: &Page<'_>, ranks: &HashMap<ObjectIdentifier, u32>, names: &NamedDestinations) -> Vec<PdfLink> {
    let Some(annotations) = page.raw().get::<Array<'_>>(b"Annots".as_slice()) else { return Vec::new() };
    let (width, height) = page.render_dimensions();
    let (width, height) = (f64::from(width), f64::from(height));
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    // From the PDF's own coordinates (from the bottom left, in points) to the page as shown.
    let transform = page.initial_transform(true);
    annotations
        .iter::<Dict<'_>>()
        .filter(|annotation| annotation.get::<Name<'_>>(b"Subtype".as_slice()).is_some_and(|kind| &*kind == b"Link"))
        .filter_map(|annotation| {
            let target = target_of(&annotation, ranks, names)?;
            let rect = annotation.get::<kurbo::Rect>(b"Rect".as_slice())?;
            let a = transform * Point::new(rect.x0, rect.y0);
            let b = transform * Point::new(rect.x1, rect.y1);
            Some(PdfLink {
                x: a.x.min(b.x) / width,
                y: a.y.min(b.y) / height,
                width: (a.x - b.x).abs() / width,
                height: (a.y - b.y).abs() / height,
                target,
            })
        })
        .collect()
}

/// Where a link annotation leads: its action (`/A`, a web address or a jump) or its
/// destination (`/Dest`). Other actions (run a program, a sound) are not followed.
fn target_of(
    annotation: &Dict<'_>,
    ranks: &HashMap<ObjectIdentifier, u32>,
    names: &NamedDestinations,
) -> Option<LinkTarget> {
    if let Some(action) = annotation.get::<Dict<'_>>(b"A".as_slice()) {
        let kind = action.get::<Name<'_>>(b"S".as_slice())?;
        return match &*kind {
            b"URI" => {
                let address = action.get::<hayro_syntax::object::String<'_>>(b"URI".as_slice())?;
                Some(LinkTarget::Address(String::from_utf8_lossy(&address.get()).into_owned()))
            }
            b"GoTo" => destination(action.get::<Object<'_>>(b"D".as_slice())?, ranks, names),
            _ => None,
        };
    }
    destination(annotation.get::<Object<'_>>(b"Dest".as_slice())?, ranks, names)
}

/// The page a destination names: an array whose first item is the page, or a name to look up.
fn destination(
    object: Object<'_>,
    ranks: &HashMap<ObjectIdentifier, u32>,
    names: &NamedDestinations,
) -> Option<LinkTarget> {
    match object {
        Object::Array(array) => page_of_array(&array, ranks).map(LinkTarget::Page),
        Object::Name(name) => names.get(&name).map(LinkTarget::Page),
        Object::String(name) => names.get(&name.get()).map(LinkTarget::Page),
        Object::Dict(dict) => destination(dict.get::<Object<'_>>(b"D".as_slice())?, ranks, names),
        _ => None,
    }
}

/// The page of an explicit destination (`[page /XYZ left top zoom]`): its first item, a
/// reference to the page's object, or a page number in a destination of another file.
fn page_of_array(array: &Array<'_>, ranks: &HashMap<ObjectIdentifier, u32>) -> Option<u32> {
    let first = array.raw_iter().next()?;
    match first.as_obj_ref() {
        Some(reference) => ranks.get(&ObjectIdentifier::from(reference)).copied(),
        None => array.iter::<u32>().next(),
    }
}

/// The named destinations of a PDF (what `\hyperlink` and Beamer's buttons jump to): a
/// name, and the page it leads to.
struct NamedDestinations {
    /// The page of each name, by the bytes of the name.
    pages: HashMap<Vec<u8>, u32>,
}

impl NamedDestinations {
    /// Reads the named destinations of a PDF: the name tree `/Names /Dests` of its catalog,
    /// and the older dictionary `/Dests`.
    fn of(pdf: &Pdf) -> NamedDestinations {
        let mut found = NamedDestinations { pages: HashMap::new() };
        let ranks: HashMap<ObjectIdentifier, u32> = pdf
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(rank, page)| Some((page.raw().obj_id()?, u32::try_from(rank).ok()?)))
            .collect();
        let Some(catalog) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else { return found };
        if let Some(tree) =
            catalog.get::<Dict<'_>>(b"Names".as_slice()).and_then(|names| names.get::<Dict<'_>>(b"Dests".as_slice()))
        {
            found.read_tree(&tree, &ranks, 0);
        }
        if let Some(dests) = catalog.get::<Dict<'_>>(b"Dests".as_slice()) {
            for key in dests.keys() {
                if let Some(page) = dests.get::<Object<'_>>(&*key).and_then(|value| explicit_page(value, &ranks)) {
                    found.pages.insert(key.to_vec(), page);
                }
            }
        }
        found
    }

    /// Reads one node of a name tree: its pairs (`/Names [name value …]`) and its children.
    /// `depth` stops a tree that loops.
    fn read_tree(&mut self, node: &Dict<'_>, ranks: &HashMap<ObjectIdentifier, u32>, depth: u8) {
        if depth > 32 {
            return;
        }
        if let Some(pairs) = node.get::<Array<'_>>(b"Names".as_slice()) {
            let mut items = pairs.iter::<Object<'_>>();
            while let (Some(key), Some(value)) = (items.next(), items.next()) {
                let key = match key {
                    Object::String(text) => text.get().to_vec(),
                    Object::Name(name) => name.to_vec(),
                    _ => continue,
                };
                if let Some(page) = explicit_page(value, ranks) {
                    self.pages.insert(key, page);
                }
            }
        }
        if let Some(kids) = node.get::<Array<'_>>(b"Kids".as_slice()) {
            for kid in kids.iter::<Dict<'_>>() {
                self.read_tree(&kid, ranks, depth + 1);
            }
        }
    }

    /// The page a name leads to, if the PDF names it.
    fn get(&self, name: &[u8]) -> Option<u32> {
        self.pages.get(name).copied()
    }
}

/// The page of the value of a named destination: an array, or a dictionary holding it as `/D`.
fn explicit_page(value: Object<'_>, ranks: &HashMap<ObjectIdentifier, u32>) -> Option<u32> {
    match value {
        Object::Array(array) => page_of_array(&array, ranks),
        Object::Dict(dict) => page_of_array(&dict.get::<Array<'_>>(b"D".as_slice())?, ranks),
        _ => None,
    }
}

#[cfg(test)]
#[path = "pdf_pages_tests.rs"]
mod tests;
