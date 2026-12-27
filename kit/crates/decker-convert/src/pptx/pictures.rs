//! Pictures: put in the package (`ppt/media/`) and drawn on slides.
//!
//! A picture is a `p:pic`: its file named by a relationship of the part (`a:blip`), what
//! is cut off it (`a:srcRect`, in 100 000ths of the picture off each edge), its frame
//! (flipped with `flipH` and `flipV`) and the shape it is cut to (a rectangle, an
//! ellipse, a rectangle with rounded corners, a path).
//!
//! decker measures a crop in points of the picture's natural size, which is read from the
//! header of its file as the Word export does ([`crate::docx::pictures::size`]). PNG, JPEG
//! and GIF pictures go in as they are (PowerPoint plays an animated GIF); SVG, PDF and WebP
//! pictures, which PowerPoint does not take alone, are painted as PNG (`crate::painted`), and an
//! SVG goes in the file beside its PNG, unless it stands on a white plate.

use std::path::{Component, Path};

use decker_slides::{Mask, PictureBox};

use super::elements::Placed;
use super::markup::{fill, share, Orientation};
use super::{Part, Writer};
use crate::docx::pictures::{size, Media};

/// A picture of the package.
pub(super) struct Stored {
    /// The name of its file in `ppt/media/`.
    pub(super) name: String,
    /// The name of the SVG it was painted from.
    svg: Option<String>,
    /// Its natural size, in points.
    natural: (f64, f64),
}

impl Writer<'_> {
    /// A picture, or a placeholder that says why it is not there.
    pub(super) fn picture(&mut self, part: &mut Part, placed: &Placed<'_>, picture: &PictureBox) -> String {
        let source = &picture.picture.source;
        let Stored { name, svg, natural } = match self.media_of(source) {
            Ok(found) => found,
            Err(why) => {
                let place = part.place.clone();
                let message = format!("Could not add the picture {source} to the PowerPoint file: {why}.");
                self.warn(&place, "pptx.picture", &message);
                return self.stand_in(part, placed, &format!("[{source}]"));
            }
        };
        if !picture.picture.caption.is_empty() {
            let place = part.place.clone();
            self.warn(&place, "pptx.caption", "PowerPoint pictures have no caption: the caption was left out.");
        }
        let id = part.relations.id("image", &format!("../media/{name}"));
        // The fill of a picture is behind it, as decker's plate. LibreOffice does not draw it behind an SVG, and
        // nothing says that every PowerPoint does: such a figure goes in as its PNG alone.
        let plated = picture.has_plate(part.dark, false);
        let svg = svg.filter(|_| !plated).map(|name| part.relations.id("image", &format!("../media/{name}")));
        let blip = crate::painted::blip(&id, svg.as_deref(), picture.opacity);
        let crop = picture.picture.crop.unwrap_or_default();
        // Each cut as a share of the picture's natural size, off its edge.
        let cut = |cut: f64, whole: f64| if whole > 0.0 { share(cut.max(0.0) / whole) } else { 0 };
        let (left, top) = (cut(crop.left, natural.0), cut(crop.top, natural.1));
        let (right, bottom) = (cut(crop.right, natural.0), cut(crop.bottom, natural.1));
        let crop = if left + top + right + bottom > 0 {
            format!("<a:srcRect l=\"{left}\" t=\"{top}\" r=\"{right}\" b=\"{bottom}\"/>")
        } else {
            String::new()
        };
        let orientation = Orientation {
            flip_horizontal: picture.flip_horizontal,
            flip_vertical: picture.flip_vertical,
            ..Orientation::default()
        };
        let [title, description] = self.said_of(&picture.picture);
        let plate = if plated { fill(Some(decker_slides::WHITE.into())) } else { String::new() };
        format!(
            "<p:pic><p:nvPicPr>{}<p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\
             <p:blipFill>{blip}{crop}<a:stretch><a:fillRect/></a:stretch></p:blipFill>\
             <p:spPr>{}{}{plate}</p:spPr></p:pic>",
            placed.identity_titled(&description, &title),
            placed.frame("a:xfrm", orientation),
            mask(&picture.mask)
        )
    }

    /// The title and the description of a picture, which PowerPoint shows to those who ask: the caption it has
    /// wherever it is used, and its alt text, or the caption again. A credit that no slide prints is after it, but
    /// in an anonymous file.
    fn said_of(&self, picture: &decker_doc::Picture) -> [String; 2] {
        let meta = &self.presentation.meta;
        let title = meta.picture(&picture.source).map(|info| crate::words::words(&info.caption)).unwrap_or_default();
        let mut description = if picture.alt.trim().is_empty() { title.clone() } else { picture.alt.clone() };
        let hidden = picture.credit == decker_doc::CreditPlace::Hidden && !meta.file.anonymous;
        if let Some(credit) = meta.credit(&picture.source).filter(|_| hidden) {
            description = format!("{description} ({})", credit.line()).trim().to_string();
        }
        [title, description]
    }

    /// The content of a file of the presentation's folder.
    pub(super) fn read_beside(&self, source: &str) -> Result<Vec<u8>, String> {
        if source.is_empty() || !Path::new(source).components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(String::from("the file is outside the presentation folder"));
        }
        std::fs::read(self.folder.join(source)).map_err(|error| decker_disk::why(source, &error))
    }

    /// A picture of `ppt/media/`, put there the first time.
    pub(super) fn media_of(&mut self, source: &str) -> Result<Stored, String> {
        let extension = source.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default();
        let kind = match extension.as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "gif" => "gif",
            painted if crate::painted::is_painted(painted) => "png",
            other => return Err(format!("PowerPoint does not take .{other} pictures")),
        };
        if let Some(media) = self.media.iter().find(|media| media.source == source) {
            let natural = size(&media.bytes).map(|size| size.points()).unwrap_or_default();
            return Ok(Stored { name: media.name.clone(), svg: media.svg_name(), natural });
        }
        let mut bytes = self.read_beside(source)?;
        if extension != "pdf" {
            // A PDF is painted: nothing of its metadata goes in the file.
            bytes = self.cleaner.file(source, bytes);
        }
        let mut svg = None;
        if crate::painted::is_painted(&extension) {
            svg = (extension == "svg").then(|| bytes.clone());
            bytes = crate::painted::painted(&mut self.engine, &extension, bytes)?;
        }
        let natural = size(&bytes).ok_or("the picture size could not be read")?.points();
        if natural.0 <= 0.0 || natural.1 <= 0.0 {
            return Err(String::from("the file is empty"));
        }
        let name = format!("image{}.{kind}", self.media.len() + 1);
        let media = Media { source: source.to_string(), name: name.clone(), bytes, svg };
        let svg = media.svg_name();
        self.media.push(media);
        Ok(Stored { name, svg, natural })
    }
}

/// The shape a picture is cut to, as a preset geometry. A rounded rectangle's radius is
/// a share of its shorter side, as decker's; a path is a geometry of its own.
fn mask(mask: &Mask) -> String {
    match mask {
        Mask::Rectangle => super::markup::geometry("rect"),
        Mask::Ellipse => super::markup::geometry("ellipse"),
        Mask::Rounded(radius) => format!(
            "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstGeom>",
            share(radius.clamp(0.0, 0.5))
        ),
        Mask::Path(nodes) => super::elements::path(nodes, true, None),
    }
}
