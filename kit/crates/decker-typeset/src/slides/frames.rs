//! Where the elements of a slide are on its page: what the canvas needs to find the
//! element under a click and to draw the frame of the one selected.
//!
//! The simplest thing that works: the frames are worked out from the model, not read
//! back from the pages. A slide's page has no margin and the size of the slide, and
//! [`write()`](super::write()) places each element exactly at its rectangle, rotated about
//! its center; so the rectangle *is* where the element's frame is on the page, in the
//! same points. What an element draws may go beyond its frame (text too long for its
//! box), as in PowerPoint; a click selects by the frame.
//!
//! Inside a group, an element's rectangle is a fraction of the group's: its frame is
//! carried out of the group, and rotated with it.

use decker_slides::{Container, Element, ElementId, Point, Presentation, Rect, SlideId};

use super::elements::appearance_of;

/// Where an element is on the page of a slide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The element that stands there.
    pub element: ElementId,
    /// The group it is in; `None` for an element of the slide itself.
    pub group: Option<ElementId>,
    /// Its rectangle on the page, in points from the top left corner, before it is
    /// rotated.
    pub rect: Rect,
    /// How far it is rotated clockwise about the center of `rect`, in degrees.
    pub rotation: f64,
}

impl Frame {
    /// Whether a point of the page is inside the frame, rotated as it is.
    pub fn contains(&self, point: Point) -> bool {
        // The point is rotated back about the center, then tested against the rectangle
        // as if it were not rotated.
        let Point { x, y } = self.unrotate(point);
        x >= self.rect.x && x <= self.rect.right() && y >= self.rect.y && y <= self.rect.bottom()
    }

    /// A point of the page rotated back about the center of the frame: where it is in
    /// the element's own directions, as if the element were not rotated. The places of
    /// the letters of an element ([`super::ElementGeometry`]) are given so.
    pub fn unrotate(&self, point: Point) -> Point {
        let (centre_x, centre_y) = (self.rect.x + self.rect.width / 2.0, self.rect.y + self.rect.height / 2.0);
        let back = rotated(Point { x: point.x - centre_x, y: point.y - centre_y }, -self.rotation);
        Point { x: back.x + centre_x, y: back.y + centre_y }
    }
}

/// An offset rotated clockwise by an angle in degrees (clockwise on a page, where `y`
/// grows downwards).
fn rotated(offset: Point, degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point { x: offset.x * cos - offset.y * sin, y: offset.x * sin + offset.y * cos }
}

/// The frames of the elements of a slide, at a click (`None`: with no build played, as
/// on a page of [`super::Pages::Slides`]), in the order they are drawn: the first at
/// the back. A group comes before the elements inside it. An element not seen at the
/// click is left out; the elements of the slide's layout are not listed (they cannot be
/// selected on the slide). Empty for a slide that does not exist.
///
/// ```
/// use decker_slides::{Container, ElementAttrs, ElementKind, Point, Presentation, Rect, SlideAttrs, TextBox};
/// use decker_typeset::slides::{frames, hit};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 200.0, 50.0), ..ElementAttrs::default() };
/// let id = presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Text(TextBox::default()));
///
/// let found = frames(&presentation, slide, None);
/// assert_eq!(hit(&found, Point { x: 150.0, y: 120.0 }), id);
/// assert_eq!(hit(&found, Point { x: 50.0, y: 120.0 }), None);
/// ```
pub fn frames(presentation: &Presentation, slide: SlideId, click: Option<u32>) -> Vec<Frame> {
    presentation.slide(slide).map_or_else(Vec::new, |slide| frames_of(&slide.elements, click))
}

/// The frames of the elements of a layout or a theme, as they stand on the slides that
/// use it: what the canvas shows while the layout or the theme is edited. Empty for a
/// slide, a group, or a layout or a theme that does not exist.
pub fn design_frames(presentation: &Presentation, container: &Container) -> Vec<Frame> {
    match container {
        Container::Layout(_) | Container::Theme(_) => {
            presentation.elements(container).map_or_else(Vec::new, |elements| frames_of(elements, None))
        }
        Container::Slide(_) | Container::Group(_) => Vec::new(),
    }
}

/// The frames of some elements placed on the page, and of those inside them.
fn frames_of(elements: &[Element], click: Option<u32>) -> Vec<Frame> {
    let mut found = Vec::new();
    let page = Frame { element: ElementId(0), group: None, rect: Rect::default(), rotation: 0.0 };
    for element in elements {
        add(element, None, &page, click, &mut found);
    }
    found
}

/// Adds the frame of an element, and those of the elements inside it. `parent` is the
/// frame of the group it is in (`group` its id), or one of no size for the page.
fn add(element: &Element, group: Option<ElementId>, parent: &Frame, click: Option<u32>, found: &mut Vec<Frame>) {
    let appearance = appearance_of(element, click);
    if appearance.opacity <= 0.0 || element.attrs.hidden {
        return;
    }
    let frame = match group {
        None => Frame { element: element.id, group: None, rect: appearance.rect, rotation: appearance.rotation },
        Some(_) => {
            // Placed in the group as if it were not rotated, then rotated with it about
            // the group's center.
            let rect = appearance.rect.outside(&parent.rect);
            let centre = |rect: &Rect| Point { x: rect.x + rect.width / 2.0, y: rect.y + rect.height / 2.0 };
            let (own, of_group) = (centre(&rect), centre(&parent.rect));
            let moved = rotated(Point { x: own.x - of_group.x, y: own.y - of_group.y }, parent.rotation);
            let x = of_group.x + moved.x - rect.width / 2.0;
            let y = of_group.y + moved.y - rect.height / 2.0;
            let rect = Rect::new(x, y, rect.width, rect.height);
            Frame { element: element.id, group, rect, rotation: parent.rotation + appearance.rotation }
        }
    };
    found.push(frame);
    for child in element.kind.children() {
        add(child, Some(element.id), &frame, click, found);
    }
}

/// The element of the slide a click at a point selects: the frontmost of the slide's
/// own elements (not those inside groups: a group is selected whole) whose frame holds
/// the point. `None` when the click is on nothing.
pub fn hit(frames: &[Frame], point: Point) -> Option<ElementId> {
    // The last drawn is in front: the list is searched from its end.
    frames.iter().rev().find(|frame| frame.group.is_none() && frame.contains(point)).map(|frame| frame.element)
}
