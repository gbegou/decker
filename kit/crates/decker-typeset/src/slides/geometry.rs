//! Where the letters of the elements of a slide are: what typing on the canvas needs.
//!
//! The frames of the elements are worked out from the model (`frames.rs`); the letters
//! cannot be, since only Typst knows where it broke the lines. They are read back from
//! the page, the way a document's are (`crate::geometry`): the writer noted where each
//! character of each text went in the source, Typst notes on each glyph where in the
//! source it came from, and the reading puts the two together. Nothing here is a second
//! way of doing it: [`ElementGeometry`] holds a document's [`Geometry`] and translates
//! the names.
//!
//! Lengths are in points of the slide's page, **as if the element were not rotated**:
//! the writer puts what an element holds in a labeled box (`slides.own`), and the
//! reading takes the rotation away there. A window draws the caret of a rotated box inside
//! the element's frame, rotated with it about the center of the frame
//! ([`super::Frame::unrotate`] goes the other way, for a click).
//!
//! Only the page of one slide is read: the slide shown.

use std::collections::{BTreeMap, HashMap};

use decker_doc::BlockId;
use decker_slides::edit::Position;
use decker_slides::{Element, ElementId, ElementKind, Part, Point, Size, Slide, SlideId, TextBody};

use typst::layout::{Frame, FrameItem};

use super::Typeset;
use crate::geometry::{read_pages, Traces, ELEMENT_LABEL};
use crate::{Caret, Geometry, Spot, TextGeometry};

/// Where the letters of the elements of one slide are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SlideGeometry {
    /// The elements with text, by id.
    ///
    /// A `HashMap` finds a value by its key without going through the list.
    elements: HashMap<ElementId, ElementGeometry>,
}

/// Where the letters of the texts of one element are: its paragraphs, the cells of a
/// table, a caption.
///
/// Inside, it is a document's [`Geometry`] whose "blocks" are the texts of the element:
/// the text at rank `r` of [`ElementGeometry::parts`] is noted as the body of block `r`.
/// The questions (where is the caret, what is at a point, the line above) are then
/// answered by the document's code, among the texts of this element only.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementGeometry {
    /// The element the texts belong to.
    element: ElementId,
    /// Its texts that are on the page, in the order they were written.
    parts: Vec<Part>,
    /// Where their places are.
    geometry: Geometry,
    /// The page they are on.
    page: usize,
}

impl SlideGeometry {
    /// Where the letters of an element are; `None` for an element with no text on the
    /// page (a picture without caption, a formula: those are not typed in).
    pub fn element(&self, element: ElementId) -> Option<&ElementGeometry> {
        self.elements.get(&element)
    }
}

impl ElementGeometry {
    /// The texts of the element that are on the page, in the order they were written.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The position of the document's geometry that stands for a place of the element.
    fn inner(&self, part: &Part, offset: usize) -> Option<decker_doc::Position> {
        let rank = self.parts.iter().position(|known| known == part)?;
        Some(decker_doc::Position { block: BlockId(rank as u64), part: decker_doc::Part::Body, offset })
    }

    /// The place of the element a position of the document's geometry stands for.
    fn outer(&self, inner: &decker_doc::Position) -> Option<Position> {
        let rank = usize::try_from(inner.block.0).ok()?;
        let part = self.parts.get(rank)?.clone();
        Some(Position { element: self.element, part, offset: inner.offset })
    }

    /// Where the caret stands for a place of a text of the element; `None` when that
    /// text is not on the page.
    pub fn caret(&self, at: &Position) -> Option<Caret> {
        self.geometry.caret(&self.inner(&at.part, at.offset)?)
    }

    /// Where the caret stands after what is before a place (see `Geometry::caret_after`).
    pub fn caret_after(&self, at: &Position) -> Option<Caret> {
        self.geometry.caret_after(&self.inner(&at.part, at.offset)?)
    }

    /// Whether what is drawn at a place is on another line than what is before it.
    pub fn is_cut(&self, at: &Position) -> bool {
        self.inner(&at.part, at.offset).is_some_and(|at| self.geometry.is_cut(&at))
    }

    /// Whether the place just before another is a space.
    pub fn is_after_space(&self, at: &Position) -> bool {
        self.inner(&at.part, at.offset).is_some_and(|at| self.geometry.is_after_space(&at))
    }

    /// The boxes of a stretch of a text, one a line: what is painted behind a selection.
    pub fn stretch(&self, part: &Part, start: usize, end: usize) -> Vec<Spot> {
        let Some(inner) = self.inner(part, start) else { return Vec::new() };
        self.geometry.stretch(inner.block, &inner.part, start, end)
    }

    /// The place nearest to a point, in the line nearest to it, among the texts of the
    /// element. The point is in the element's own directions (see the module).
    pub fn hit(&self, point: Point) -> Option<Position> {
        self.outer(&self.geometry.hit(self.page, point.x, point.y)?)
    }

    /// The first and the last place of the line a place is on, in its text: where Home
    /// and End go.
    pub fn line(&self, at: &Position) -> Option<(usize, usize)> {
        self.geometry.line(&self.inner(&at.part, at.offset)?)
    }

    /// The place one line above or below another, among the texts of the element, as
    /// near as can be to `x`; `None` from the first line up, or from the last down.
    pub fn vertical(&self, at: &Position, down: bool, x: f64) -> Option<Position> {
        self.outer(&self.geometry.vertical(&self.inner(&at.part, at.offset)?, down, x)?)
    }
}

/// How large the words of the text boxes and the shapes of a slide are on its page, all their lines together.
pub fn sizes_of_words(typeset: &Typeset, slide: &Slide) -> Vec<(ElementId, Size)> {
    let found = geometry(typeset, slide.id);
    let sized = |element: &Element| {
        let (body, _) = body_of(element)?;
        let letters = found.element(element.id)?;
        let lines = body
            .paragraphs
            .iter()
            .enumerate()
            .flat_map(|(rank, paragraph)| letters.stretch(&Part::Paragraph(rank), 0, paragraph.text.len()));
        let all = lines.reduce(|all, line| Spot {
            left: all.left.min(line.left),
            top: all.top.min(line.top),
            right: all.right.max(line.right),
            bottom: all.bottom.max(line.bottom),
            ..all
        })?;
        Some((element.id, Size { width: all.right - all.left, height: all.bottom - all.top }))
    };
    slide.elements.iter().filter_map(sized).collect()
}

/// How much smaller the texts are that did not fit in a box that shrinks its text: 0.7 for one at 70 % of its size.
/// Those that fit are not there.
pub fn scales(typeset: &Typeset) -> BTreeMap<ElementId, f64> {
    /// Looks in a frame; `element` is the box it is in, until its scale is found.
    fn look(frame: &Frame, element: Option<ElementId>, found: &mut BTreeMap<ElementId, f64>) {
        for (_, item) in frame.items() {
            let FrameItem::Group(group) = item else { continue };
            let label = group.label.map(|label| label.resolve());
            let number = label.and_then(|label| label.as_str().strip_prefix(ELEMENT_LABEL)?.parse().ok());
            let element = number.map(ElementId).or(element);
            let scale = group.transform.sx.get();
            match element {
                Some(id)
                    if group.transform.sx == group.transform.sy && group.transform.kx.is_zero() && scale < 0.999 =>
                {
                    found.entry(id).or_insert(scale);
                }
                _ => look(&group.frame, element, found),
            }
        }
    }
    let mut found = BTreeMap::new();
    typeset.compiled.document.pages.iter().for_each(|page| look(&page.frame, None, &mut found));
    found
}

/// Whether words of a size go past the box of their element: higher than it, or wider when they do not wrap and its
/// edges are seen. A box that shrinks its text holds it.
pub fn goes_past(element: &Element, words: Size) -> bool {
    /// By how much words may go past a box without a word, in points: the room above the letters of a line.
    const LITTLE: f64 = 4.0;
    let Some((body, framed)) = body_of(element).filter(|(body, _)| !body.shrink) else { return false };
    let rect = element.attrs.rect;
    words.height > rect.height + LITTLE || body.no_wrap && framed && words.width > rect.width + LITTLE
}

/// The text of a text box or of a shape, and whether its edges are seen.
fn body_of(element: &Element) -> Option<(&TextBody, bool)> {
    match &element.kind {
        ElementKind::Text(text_box) => Some((&text_box.body, text_box.fill.is_some() || text_box.stroke.is_some())),
        ElementKind::Shape(shape) => Some((&shape.body, shape.fill.is_some() || shape.stroke.is_some())),
        _ => None,
    }
}

/// Where the letters of the elements of a slide are, read from its page in a
/// presentation typeset one page a slide. Empty for a slide that has no page there.
///
/// ```
/// use decker_slides::edit::Position;
/// use decker_slides::{Container, ElementAttrs, ElementKind, Point, Presentation, Rect, SlideAttrs, TextBody, TextBox};
/// use decker_typeset::slides::{self, Options};
/// use decker_typeset::{Engine, Files};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 400.0, 80.0), ..ElementAttrs::default() };
/// let kind = ElementKind::Text(TextBox { body: TextBody::plain(&["Tides"]), ..TextBox::default() });
/// let id = presentation.push_element(&Container::Slide(slide), attrs, kind).unwrap();
///
/// let typeset = slides::typeset(&Engine::new(), &presentation, &Files::none(), &Options::default())?;
/// let found = slides::geometry(&typeset, slide);
/// let letters = found.element(id).unwrap();
/// let caret = letters.caret(&Position::paragraph(id, 0, 2)).unwrap();
/// assert!(caret.x > 100.0 && caret.bottom > 100.0);
/// let point = Point { x: caret.x + 0.1, y: f64::midpoint(caret.top, caret.bottom) };
/// assert_eq!(letters.hit(point), Some(Position::paragraph(id, 0, 2)));
/// # Ok::<(), decker_typeset::CompileError>(())
/// ```
pub fn geometry(typeset: &Typeset, slide: SlideId) -> SlideGeometry {
    let written = &typeset.written;
    let Some(page) = written.pages.iter().position(|of| of.slide == slide) else { return SlideGeometry::default() };
    let traces = Traces {
        placed: &written.placed,
        texts: written.texts.iter().map(|text| (text.len, None)).collect(),
        names: written.texts.iter().enumerate().map(|(rank, text)| (text.name.as_str(), rank)).collect(),
        blocks: &[],
    };
    let found = read_pages(&typeset.compiled, &traces, page..page + 1, &typeset.compiled.starts());
    // The texts of each element, with their places, in the order they were written:
    // the parts, and the geometry of each, noted under its rank (see `ElementGeometry`).
    let mut texts: HashMap<ElementId, (Vec<Part>, Vec<TextGeometry>)> = HashMap::new();
    for ((text, spots), anchor) in written.texts.iter().zip(found.spots).zip(found.anchors) {
        // A note's text has no part, and texts of other slides drew nothing here.
        let Some(part) = text.part.clone() else { continue };
        if spots.iter().all(Option::is_none) && anchor.is_none() {
            continue;
        }
        let (parts, inner) = texts.entry(text.element).or_default();
        let block = BlockId(parts.len() as u64);
        inner.push(TextGeometry { block, part: decker_doc::Part::Body, spots, anchor });
        parts.push(part);
    }
    let elements = texts.into_iter().map(|(element, (parts, inner))| {
        (element, ElementGeometry { element, parts, geometry: Geometry::of_texts(inner), page })
    });
    SlideGeometry { elements: elements.collect() }
}

#[cfg(test)]
mod tests;
