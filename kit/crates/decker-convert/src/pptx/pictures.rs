//! Pictures: put in the package (`ppt/media/`) and drawn on slides.
//!
//! A picture is a `p:pic`: its file named by a relationship of the part (`a:blip`), what
//! is cut off it (`a:srcRect`, in 100 000ths of the picture off each edge), its frame
//! (mirrored with `flipH` and `flipV`) and the shape it is cut to (a rectangle, an
//! ellipse, a rectangle with rounded corners).
//!
//! decker measures a crop in points of the picture's natural size, which is read from the
//! header of its file as the Word export does ([`crate::docx::pictures::size`]). PNG, JPEG
//! and GIF pictures go in as they are (PowerPoint plays an animated GIF); SVG and PDF
//! pictures, which PowerPoint does not take alone, are reported and a placeholder stands
//! in their place.

use std::path::{Component, Path};

use decker_slides::{Mask, PictureBox, Video};

use super::elements::Placed;
use super::markup::{share, Turn};
use super::{Part, Writer};
use crate::docx::pictures::{size, Media};

impl Writer<'_> {
    /// A picture, or a placeholder that says why it is not there.
    pub(super) fn picture(&mut self, part: &mut Part, placed: &Placed<'_>, picture: &PictureBox) -> String {
        let source = &picture.picture.source;
        let (name, natural) = match self.media_of(source) {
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
        let turn =
            Turn { flip_horizontal: picture.flip_horizontal, flip_vertical: picture.flip_vertical, ..Turn::default() };
        format!(
            "<p:pic><p:nvPicPr>{}<p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\
             <p:blipFill><a:blip r:embed=\"{id}\"/>{crop}<a:stretch><a:fillRect/></a:stretch></p:blipFill>\
             <p:spPr>{}{}</p:spPr></p:pic>",
            placed.identity(&picture.picture.alt),
            placed.frame("a:xfrm", turn),
            mask(picture.mask)
        )
    }

    /// A video. An animated GIF is a picture, which PowerPoint plays; a film is not put in
    /// the file: its still picture stands in its place, and it is reported.
    pub(super) fn video(&mut self, part: &mut Part, placed: &Placed<'_>, video: &Video) -> String {
        let as_picture = |source: &str| PictureBox {
            picture: decker_doc::Picture { source: source.to_string(), ..decker_doc::Picture::default() },
            ..PictureBox::default()
        };
        if video.source.to_lowercase().ends_with(".gif") {
            return self.picture(part, placed, &as_picture(&video.source));
        }
        let place = part.place.clone();
        let message = format!(
            "The video {} was not added to the PowerPoint file: its poster frame takes its place.",
            video.source
        );
        self.warn(&place, "pptx.video", &message);
        match &video.poster {
            Some(poster) => self.picture(part, placed, &as_picture(poster)),
            None => self.stand_in(part, placed, &format!("[{}]", video.source)),
        }
    }

    /// The name of a picture in `ppt/media/`, putting it there the first time, and its
    /// natural size in points.
    fn media_of(&mut self, source: &str) -> Result<(String, (f64, f64)), String> {
        if source.is_empty() || !Path::new(source).components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(String::from("the file is outside the presentation folder"));
        }
        let extension = source.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default();
        let kind = match extension.as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "gif" => "gif",
            "svg" | "pdf" => return Err(format!("PowerPoint does not take .{extension} pictures; convert it to PNG")),
            other => return Err(format!("PowerPoint does not take .{other} pictures")),
        };
        if let Some(media) = self.media.iter().find(|media| media.source == source) {
            let natural = size(&media.bytes).map(|size| size.points()).unwrap_or_default();
            return Ok((media.name.clone(), natural));
        }
        let bytes = std::fs::read(self.folder.join(source)).map_err(|error| {
            format!(
                "the file could not be read \
         ({error})"
            )
        })?;
        let natural = size(&bytes).ok_or("the picture size could not be read")?.points();
        if natural.0 <= 0.0 || natural.1 <= 0.0 {
            return Err(String::from("the file is empty"));
        }
        let name = format!("image{}.{kind}", self.media.len() + 1);
        self.media.push(Media { source: source.to_string(), name: name.clone(), bytes });
        Ok((name, natural))
    }
}

/// The shape a picture is cut to, as a preset geometry. A rounded rectangle's radius is
/// a share of its shorter side, as decker's.
fn mask(mask: Mask) -> String {
    match mask {
        Mask::Rectangle => super::markup::geometry("rect"),
        Mask::Ellipse => super::markup::geometry("ellipse"),
        Mask::Rounded(radius) => format!(
            "<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstGeom>",
            share(radius.clamp(0.0, 0.5))
        ),
    }
}
