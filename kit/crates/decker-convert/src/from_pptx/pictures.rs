//! Pictures and videos, and their files.
//!
//! A picture (`p:pic`) names its file by a relationship of the part (`a:blip r:embed`),
//! says what is cut off it (`a:srcRect`, in 100 000ths of the picture off each edge), and
//! may be seen through (`a:alphaModFix`), has a frame, flipped or not, the shape it is cut to (`a:prstGeom`), and sometimes a fill
//! behind it: white is decker's plate. decker
//! measures a crop in points of the picture's natural size, read from the header of its
//! file ([`crate::docx::pictures::size`]).
//!
//! A video is a picture (its still) that also names a film (`a:videoFile`, or
//! PowerPoint 2010's `p14:media`). The files are written beside the presentation under
//! `media/`.

use decker_doc::{Crop, Picture, PictureInfo};
use decker_slides::{Element, ElementKind, Mask, PictureBox, Play, Rect, TypstBox, Video};
use decker_typeset::slides::DRAWN_MARGIN;
use roxmltree::Node;

use super::pen::Piece;
use super::presets;
use super::recolored;
use super::shapes::{custom_pieces, frame, identity, joined, Read, Space};
use super::tiled;
use super::xml::{child, descendant, number, relation, A, P};
use super::{Reader, Sheet};
use crate::docx::pictures::size;
use crate::metafile;
use crate::pptx::TYPST_TITLE;

/// How many of the units of the file make a point.
const EMU_PER_POINT: u16 = 12_700;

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
        self.picture_at(sheet, node, space, None)
    }

    /// The same, in the rectangle `usual` when the shape says none.
    pub(super) fn picture_at(
        &mut self,
        sheet: &Sheet,
        node: Node<'_, '_>,
        space: &Space,
        usual: Option<Rect>,
    ) -> Option<Read> {
        let (id, mut attrs, description) = identity(node);
        let properties = child(node, P, "spPr");
        let xfrm = properties.and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        let rect = usual.filter(|_| xfrm.is_none()).unwrap_or(rect);
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
        // A Typst element, as decker's own export writes it: its source is the description.
        if super::shapes::title(node) == TYPST_TITLE && !description.is_empty() {
            let margin = space.unit.0.recip() * f64::from(EMU_PER_POINT) * f64::from(DRAWN_MARGIN);
            let down = space.unit.1.recip() * f64::from(EMU_PER_POINT) * f64::from(DRAWN_MARGIN);
            let (width, height) = (rect.width - 2.0 * margin, rect.height - 2.0 * down);
            attrs.rect = Rect::new(rect.x + margin, rect.y + down, width.max(0.0), height.max(0.0));
            return Some(Read { id, attrs, kind: ElementKind::Typst(TypstBox { source: description }) });
        }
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
        let (source, crop) = self.image(fill, &part, (rect.width, rect.height))?;
        let source = blip.and_then(|blip| self.recolored(sheet, blip, &part)).unwrap_or(source);
        if let Some(film) = self.film(sheet, node) {
            let video = Video { source: film, poster: Some(source), play: Play::OnClick, ..Video::default() };
            return Some(Read { id, attrs, kind: ElementKind::Video(video) });
        }
        let title = super::shapes::title(node);
        if !title.is_empty() {
            let known = self.presentation.meta.picture(&source).cloned().unwrap_or_default();
            let info = PictureInfo { file: source.clone(), caption: decker_text::Text::plain(title), ..known };
            self.presentation.meta.set_picture(info);
        }
        let picture = PictureBox {
            picture: Picture { source, alt: description, crop, ..Picture::default() },
            mask: properties.map(|properties| self.mask(sheet, properties)).unwrap_or_default(),
            flip_horizontal: orientation.flip_horizontal,
            flip_vertical: orientation.flip_vertical,
            plate: self.is_on_white(sheet, properties).then_some(true),
            opacity: blip.and_then(seen),
        };
        Some(Read { id, attrs, kind: ElementKind::Picture(picture) })
    }

    /// The file a fill shows in a frame of a size in points, and what is cut off it: the file of a part, or one made of
    /// it when the fill repeats it.
    pub(super) fn image(
        &mut self,
        fill: Option<Node<'_, '_>>,
        part: &str,
        frame: (f64, f64),
    ) -> Option<(String, Option<Crop>)> {
        if let Some(made) = fill.and_then(tiled::tile).and_then(|tile| self.repeated(tile, part, frame)) {
            return Some((made, None));
        }
        let source = self.file_of(part)?;
        let natural = self.package.bytes(part).and_then(|bytes| match size(bytes) {
            Some(size) => Some(size.points()),
            None if metafile::is_metafile(part) => metafile::svg(bytes).ok().map(|drawn| drawn.size),
            None => None,
        });
        Some((source, fill.and_then(|fill| child(fill, A, "srcRect")).and_then(|cut| crop(cut, natural))))
    }

    /// The file of a picture in the colors its slide gives it; `None` when it keeps its own.
    fn recolored(&mut self, sheet: &Sheet, blip: Node<'_, '_>, part: &str) -> Option<String> {
        let made =
            recolored::ends(blip, &sheet.scheme).and_then(|ends| recolored::svg(self.package.bytes(part)?, ends));
        if made.is_none() && (recolored::is_changed_otherwise(blip) || recolored::ends(blip, &sheet.scheme).is_some()) {
            let message = "PowerPoint changes the colors of this picture. decker shows those of its file: if they are \
                           not right, change the picture in another program and add it again.";
            self.warn(&sheet.place, "pptx.recolor", message);
        }
        let made = made?;
        // Pixels, which every program shows in these colors: LibreOffice leaves the filters of an SVG out.
        match crate::painted::painted(&mut None, "svg", made.clone().into_bytes()) {
            Ok(png) => Some(self.made_of(part, "recolored.png", png)),
            Err(_) => Some(self.made_of(part, "recolored.svg", made.into_bytes())),
        }
    }

    /// The name of a file made of another part; `ending` tells how. Two pictures that come to the same share it.
    fn made_of(&mut self, part: &str, ending: &str, made: Vec<u8>) -> String {
        if let Some(same) = self.files.iter().find(|file| file.content == made) {
            return same.name.clone();
        }
        let file = part.rsplit('/').next().unwrap_or(part);
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        self.put(&format!("{stem}-{ending}"), made)
    }

    /// The file of a picture repeated over a frame, made of that of the picture; `None` when it cannot be.
    fn repeated(&mut self, tile: Node<'_, '_>, part: &str, frame: (f64, f64)) -> Option<String> {
        let made = tiled::svg(tile, self.package.bytes(part)?, frame)?;
        Some(self.made_of(part, "repeated.svg", made.into_bytes()))
    }

    /// The shape a picture is cut to, from its geometry: its rectangle, an ellipse, a rectangle with rounded corners
    /// (the radius a share of the shorter side, PowerPoint's sixth when it says none), or the outline of any other.
    fn mask(&mut self, sheet: &Sheet, properties: Node<'_, '_>) -> Mask {
        let preset = child(properties, A, "prstGeom");
        match preset.and_then(|preset| preset.attribute("prst")) {
            Some("rect") => return Mask::Rectangle,
            Some("ellipse") => return Mask::Ellipse,
            Some("roundRect") => {
                let adjusted = preset.and_then(|preset| descendant(preset, A, "gd"));
                let value = adjusted
                    .and_then(|guide| guide.attribute("fmla"))
                    .and_then(|formula| formula.strip_prefix("val "))
                    .and_then(|value| value.trim().parse().ok());
                return Mask::Rounded(value.unwrap_or(16_667.0) / 100_000.0);
            }
            _ => {}
        }
        let (width, height) = presets::frame_size(properties);
        let pieces = match child(properties, A, "custGeom") {
            Some(custom) => Some(custom_pieces(custom, (width, height))),
            None if preset.is_none() => return Mask::Rectangle,
            None => presets::outline(properties, width, height),
        };
        let mut filled: Vec<Piece> = pieces.into_iter().flatten().filter(Piece::has_inside).collect();
        // What is drawn inside another path (the eyes of a face) cuts nothing.
        let whole = filled.clone();
        filled.retain(|piece| !whole.iter().any(|other| other.surrounds(piece)));
        match filled.as_slice() {
            [] => {
                let message = "A picture in an unsupported shape was converted to a rectangle.";
                self.warn(&sheet.place, "pptx.geometry", message);
                Mask::Rectangle
            }
            [only] => Mask::Path(only.nodes.clone()),
            _ => Mask::Path(joined(&filled)),
        }
    }

    /// Whether a picture is filled with white behind what it shows, as decker's plate is.
    fn is_on_white(&self, sheet: &Sheet, properties: Option<Node<'_, '_>>) -> bool {
        let fill = properties.and_then(|properties| child(properties, A, "solidFill"));
        fill.and_then(|fill| sheet.scheme.color_in(fill)) == Some(decker_slides::WHITE)
    }

    /// The part a relationship of the sheet names inside the package.
    pub(super) fn part_of(&self, sheet: &Sheet, id: &str) -> Option<String> {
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

/// How much of a picture is seen (`a:alphaModFix` of its `a:blip`), from 0 to 1; `None` for all of it.
pub(super) fn seen(blip: Node<'_, '_>) -> Option<f64> {
    let share = number(child(blip, A, "alphaModFix")?, "amt")? / 100_000.0;
    (share < 1.0).then_some(share.max(0.0))
}

/// What is cut off a picture (`a:srcRect`), in points of its natural size; `None` when
/// nothing is, or the size is not known.
pub(super) fn crop(cut: Node<'_, '_>, natural: Option<(f64, f64)>) -> Option<Crop> {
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
