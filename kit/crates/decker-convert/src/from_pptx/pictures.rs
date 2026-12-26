//! Pictures and videos, and their files.
//!
//! A picture (`p:pic`) names its file by a relationship of the part (`a:blip r:embed`),
//! says what is cut off it (`a:srcRect`, in 100 000ths of the picture off each edge), and
//! has a frame, flipped or not, the shape it is cut to (`a:prstGeom`), and sometimes a fill
//! behind it: white is decker's plate. decker
//! measures a crop in points of the picture's natural size, read from the header of its
//! file ([`crate::docx::pictures::size`]).
//!
//! A video is a picture (its still) that also names a film (`a:videoFile`, or
//! PowerPoint 2010's `p14:media`). The files are written beside the presentation under
//! `media/`.

use decker_doc::{Crop, Picture};
use decker_slides::{Changes, Element, ElementAttrs, ElementKind, Mask, PictureBox, Play, Rect, Size, Step, Video};
use roxmltree::Node;

use super::shapes::{frame, identity, Read, Space};
use super::xml::{child, descendant, number, relation, A, P};
use super::{Reader, Sheet};
use crate::docx::pictures::size;

/// On a dark slide decker puts a white plate behind a figure, and PowerPoint does not: a picture that has
/// none in the file is told so, and one that has it is as usual.
pub(super) fn plate_said(element: &mut Element) {
    match &mut element.kind {
        ElementKind::Picture(picture) => {
            picture.plate = if picture.plate == Some(true) { None } else { Some(false) };
        }
        ElementKind::Group(group) => group.elements.iter_mut().for_each(plate_said),
        _ => {}
    }
}

impl Reader<'_> {
    /// A picture, or a video when it names a film; also a shape filled with a picture.
    pub(super) fn picture(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, description) = identity(node);
        let properties = child(node, P, "spPr");
        let xfrm = properties.and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
        // A picture's own fill, or the picture a shape is filled with (LibreOffice's way).
        let fill =
            child(node, P, "blipFill").or_else(|| properties.and_then(|properties| child(properties, A, "blipFill")));
        let blip = fill.and_then(|fill| child(fill, A, "blip"));
        let part = blip.and_then(|blip| relation(blip, "embed")).and_then(|id| self.part_of(sheet, id));
        let Some(part) = part else {
            let message = "A linked picture was left out: its file is not in the PowerPoint file.";
            self.warn(&sheet.place, "pptx.picture", message);
            return None;
        };
        let source = self.file_of(&part)?;
        if let Some(film) = self.film(sheet, node) {
            let video = Video { source: film, poster: Some(source), play: Play::OnClick, ..Video::default() };
            return Some(Read { id, attrs, kind: ElementKind::Video(video) });
        }
        let natural = self.package.bytes(&part).and_then(size).map(|size| size.points());
        let crop = fill.and_then(|fill| child(fill, A, "srcRect")).and_then(|cut| crop(cut, natural));
        let picture = PictureBox {
            picture: Picture { source, alt: description, crop, ..Picture::default() },
            mask: properties.map(mask).unwrap_or_default(),
            flip_horizontal: orientation.flip_horizontal,
            flip_vertical: orientation.flip_vertical,
            plate: self.is_on_white(sheet, properties).then_some(true),
        };
        Some(Read { id, attrs, kind: ElementKind::Picture(picture) })
    }

    /// The picture behind a slide, a layout or a master (`a:blipFill` of its `p:bg`), as an element: decker's
    /// backgrounds are colors. It is to go behind the others. A gradient is one color, reported.
    pub(super) fn behind_all(&mut self, sheet: &Sheet, tree_node: Option<Node<'_, '_>>) -> Option<Element> {
        let own = child(child(tree_node?, P, "bg")?, P, "bgPr")?;
        if child(own, A, "gradFill").is_some() {
            self.warn(&sheet.place, "pptx.background", "A gradient behind the slide became its first color.");
        }
        let fill = child(own, A, "blipFill")?;
        let blip = child(fill, A, "blip")?;
        let part = relation(blip, "embed").and_then(|id| self.part_of(sheet, id))?;
        let source = self.file_of(&part)?;
        let share = |node: Option<Node<'_, '_>>, name: &str| {
            node.and_then(|node| number(node, name)).map_or(0.0, |share| share / 100_000.0)
        };
        let edges = descendant(fill, A, "fillRect");
        let (left, top) = (share(edges, "l"), share(edges, "t"));
        let (across, down) = (1.0 - left - share(edges, "r"), 1.0 - top - share(edges, "b"));
        let Size { width, height } = self.presentation.settings.size;
        let rect = Rect::new(left * width, top * height, across * width, down * height);
        let mut attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        if let Some(seen) = child(blip, A, "alphaModFix").and_then(|alpha| number(alpha, "amt")) {
            let changes = Changes { opacity: Some(seen / 100_000.0), ..Changes::default() };
            attrs.steps.push(Step { changes, ..Step::default() });
        }
        let natural = self.package.bytes(&part).and_then(size).map(|size| size.points());
        let crop = child(fill, A, "srcRect").and_then(|cut| crop(cut, natural));
        let picture = Picture { source, crop, ..Picture::default() };
        let kind = ElementKind::Picture(PictureBox { picture, plate: Some(false), ..PictureBox::default() });
        Some(self.presentation.new_element(attrs, kind))
    }

    /// Whether a picture is filled with white behind what it shows, as decker's plate is.
    fn is_on_white(&self, sheet: &Sheet, properties: Option<Node<'_, '_>>) -> bool {
        let fill = properties.and_then(|properties| child(properties, A, "solidFill"));
        fill.and_then(|fill| sheet.scheme.color_in(fill)) == Some(decker_slides::WHITE)
    }

    /// The part a relationship of the sheet names inside the package.
    fn part_of(&self, sheet: &Sheet, id: &str) -> Option<String> {
        let found = sheet.relationships.get(id)?;
        (!found.external).then(|| found.target.clone())
    }

    /// The file of the film a picture plays, written beside the presentation; `None`
    /// when it plays none, or one outside the file (reported).
    fn film(&mut self, sheet: &Sheet, node: Node<'_, '_>) -> Option<String> {
        let names = child(node, P, "nvPicPr").and_then(|names| child(names, P, "nvPr"))?;
        let linked = descendant(names, A, "videoFile").and_then(|video| relation(video, "link"));
        let embedded = names
            .descendants()
            .find(|candidate| candidate.tag_name().name() == "media")
            .and_then(|media| relation(media, "embed"));
        let id = embedded.or(linked)?;
        match self.part_of(sheet, id) {
            Some(part) => self.file_of(&part),
            None => {
                self.warn(
                    &sheet.place,
                    "pptx.video",
                    "A linked video was replaced by its poster frame: its file is not in the PowerPoint file.",
                );
                None
            }
        }
    }
}

/// What is cut off a picture (`a:srcRect`), in points of its natural size; `None` when
/// nothing is, or the size is not known.
fn crop(cut: Node<'_, '_>, natural: Option<(f64, f64)>) -> Option<Crop> {
    let (width, height) = natural?;
    let share = |name: &str| number(cut, name).unwrap_or(0.0) / 100_000.0;
    let crop = Crop {
        left: share("l") * width,
        top: share("t") * height,
        right: share("r") * width,
        bottom: share("b") * height,
    };
    (crop != Crop::default()).then_some(crop)
}

/// The shape a picture is cut to, from its preset geometry: an ellipse, a rectangle with
/// rounded corners (its radius a share of the shorter side, PowerPoint's sixth when it
/// says none), or its rectangle.
fn mask(properties: Node<'_, '_>) -> Mask {
    let Some(preset) = child(properties, A, "prstGeom") else { return Mask::Rectangle };
    match preset.attribute("prst") {
        Some("ellipse") => Mask::Ellipse,
        Some("roundRect") => {
            let adjusted = descendant(preset, A, "gd").and_then(|guide| guide.attribute("fmla"));
            let value =
                adjusted.and_then(|formula| formula.strip_prefix("val ")).and_then(|value| value.trim().parse().ok());
            Mask::Rounded(value.unwrap_or(16_667.0) / 100_000.0)
        }
        _ => Mask::Rectangle,
    }
}
