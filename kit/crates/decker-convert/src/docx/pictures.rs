//! Pictures: put in the package (`word/media/`) and drawn in the text.
//!
//! Word draws a picture with DrawingML: a `<w:drawing>` in a run, holding an `inline`
//! frame of a size in English Metric Units, and a `pic:pic` whose `a:blip` names the file
//! by the id of a relationship (`rIdImage1`), which `document.xml.rels` ties to
//! `media/image1.png`.
//!
//! Word needs the size of the frame. It is read from the header of the file (PNG, JPEG
//! and GIF give their size in pixels, and PNG and JPEG often their resolution), so that a
//! picture keeps its proportions and, without a width of its own, its natural size up to
//! the width of the text. SVG, PDF and WebP pictures, which Word does not take, are painted as
//! PNG (`crate::painted`); an SVG goes in the file beside its PNG.

use std::path::{Component, Path};

use decker_doc::Picture;

use super::markup::{emu, plain_run, xml};
use super::Writer;

/// The resolution of a picture that does not say its own, in pixels per inch: Typst's.
const USUAL_DPI: f64 = 72.0;

/// A picture put in the package.
pub(crate) struct Media {
    /// The file it was read from, relative to the document's folder.
    pub(crate) source: String,
    /// Its name in `word/media/`: `image1.png`.
    pub(crate) name: String,
    /// The content of the file.
    pub(crate) bytes: Vec<u8>,
    /// The SVG the picture was painted from, which goes in the package beside it.
    pub(crate) svg: Option<Vec<u8>>,
}

impl Media {
    /// The name in `word/media/` of the SVG the picture was painted from: `image1.svg`.
    pub(crate) fn svg_name(&self) -> Option<String> {
        self.svg.as_ref().map(|_| Path::new(&self.name).with_extension("svg").display().to_string())
    }

    /// The files of the picture, each with its name in the package's folder of pictures.
    pub(crate) fn files(self) -> Vec<(String, Vec<u8>)> {
        let svg_name = self.svg_name();
        let mut files = vec![(self.name, self.bytes)];
        files.extend(svg_name.zip(self.svg));
        files
    }
}

/// The endings of the names of the pictures of a package, each once.
pub(crate) fn extensions(media: &[Media]) -> std::collections::BTreeSet<String> {
    let names = media.iter().flat_map(|media| [Some(media.name.clone()), media.svg_name()]).flatten();
    names.filter_map(|name| name.rsplit_once('.').map(|(_, extension)| extension.to_string())).collect()
}

/// What the header of a picture says of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Size {
    /// Its width in pixels.
    pub(crate) width: u32,
    /// Its height in pixels.
    pub(crate) height: u32,
    /// Its resolution in pixels per inch, when it says it.
    pub(crate) dpi: Option<f64>,
}

impl Writer<'_> {
    /// The run that draws a picture, `width` points wide (its natural width, up to
    /// `limit`, when `None`); a placeholder in italics when it cannot be drawn.
    pub(super) fn drawing(&mut self, picture: &Picture, width: Option<f64>, limit: f64) -> String {
        match self.try_drawing(picture, width, limit) {
            Ok(run) => run,
            Err(why) => {
                self.warn(
                    "docx.picture",
                    format!("Could not add the picture {} to the Word file: {why}.", picture.source),
                );
                plain_run("<w:i/>", &format!("[{}]", picture.source))
            }
        }
    }

    /// The run that draws a picture, or why it cannot be drawn.
    fn try_drawing(&mut self, picture: &Picture, width: Option<f64>, limit: f64) -> Result<String, String> {
        let (rank, natural) = self.media_of(&picture.source)?;
        // Word's crop is in thousandths of a percent of the picture, off each edge.
        let crop = picture.crop.unwrap_or_default();
        let share = |cut: f64, whole: f64| (cut.max(0.0) / whole).min(0.45);
        let (left, right) = (share(crop.left, natural.0), share(crop.right, natural.0));
        let (top, bottom) = (share(crop.top, natural.1), share(crop.bottom, natural.1));
        let shown = (natural.0 * (1.0 - left - right), natural.1 * (1.0 - top - bottom));
        let width = width.unwrap_or(shown.0).min(limit).max(1.0);
        let height = width * shown.1 / shown.0;
        if let Some(one) = self.unpainted.iter_mut().find(|one| one.rank == rank) {
            one.printed = one.printed.max(width / shown.0);
        }
        let cut = if left + right + top + bottom > 0.0 {
            let per = |value: f64| (value * 100_000.0).round() as i64;
            format!("<a:srcRect l=\"{}\" t=\"{}\" r=\"{}\" b=\"{}\"/>", per(left), per(top), per(right), per(bottom))
        } else {
            String::new()
        };
        self.drawings += 1;
        let id = self.drawings;
        let (cx, cy) = (emu(width), emu(height));
        let alt = if picture.alt.trim().is_empty() { &picture.source } else { picture.alt.trim() };
        // The caption the picture has wherever it is used: Word shows it nowhere, and keeps it.
        let known = self.document.meta.picture(&picture.source).map(|info| crate::words::words(&info.caption));
        let title = known.filter(|words| !words.is_empty()).map(|words| format!(" title=\"{}\"", xml(&words)));
        let title = title.unwrap_or_default();
        let drawing = format!(
            "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
             <wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"{title}/><wp:cNvGraphicFramePr>\
             <a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic>\
             <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr>\
             <pic:cNvPr id=\"{id}\" name=\"{source}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill>\
             {blip}{cut}<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr>\
             <a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>\
             </wp:inline></w:drawing>",
            alt = xml(alt),
            title = title,
            source = xml(&picture.source),
            blip = crate::painted::blip(
                &format!("rIdImage{rank}"),
                self.media[rank - 1].svg.as_ref().map(|_| format!("rIdSvg{rank}")).as_deref(),
                None
            ),
        );
        Ok(self.run("", &drawing))
    }

    /// The rank (from 1) of a picture in the package, putting it there the first time,
    /// and its natural size in points.
    fn media_of(&mut self, source: &str) -> Result<(usize, (f64, f64)), String> {
        if !Path::new(source).components().all(|part| matches!(part, Component::Normal(_))) || source.is_empty() {
            return Err(String::from("the file is outside the document folder"));
        }
        let extension = source.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default();
        let kind = match extension.as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "gif" => "gif",
            painted if crate::painted::is_painted(painted) => "png",
            other => return Err(format!("Word does not take .{other} pictures")),
        };
        if let Some(at) = self.media.iter().position(|media| media.source == source) {
            if let Some(one) = self.unpainted.iter().find(|one| one.rank == at + 1) {
                return Ok((at + 1, one.natural));
            }
            let size = size(&self.media[at].bytes).ok_or("the picture size could not be read")?;
            return Ok((at + 1, size.points()));
        }
        let rank = self.media.len() + 1;
        let name = format!("image{rank}.{kind}");
        let mut bytes = crate::files::own(self.folder, source).map_err(|error| decker_disk::why(source, &error))?;
        if extension != "pdf" {
            // A PDF is painted: nothing of its metadata goes in the file.
            bytes = self.cleaner.file(source, bytes);
        }
        if crate::painted::is_painted(&extension) {
            let svg = (extension == "svg").then(|| bytes.clone());
            let picture = crate::painted::Unpainted::read(&mut self.engine, &extension, bytes, rank)?;
            let natural = picture.natural;
            self.unpainted.push(picture);
            // Its pixels come with `paint`.
            self.media.push(Media { source: source.to_string(), name, bytes: Vec::new(), svg });
            return Ok((rank, natural));
        }
        let size = size(&bytes).ok_or("the picture size could not be read")?;
        if size.width == 0 || size.height == 0 {
            return Err(String::from("the file is empty"));
        }
        self.media.push(Media { source: source.to_string(), name, bytes, svg: None });
        Ok((rank, size.points()))
    }

    /// Paints the pictures Word does not take, now that all the text is written.
    pub(super) fn paint(&mut self) {
        let unpainted = std::mem::take(&mut self.unpainted);
        for (picture, painted) in unpainted.iter().zip(crate::painted::all_painted(&unpainted)) {
            let media = &mut self.media[picture.rank - 1];
            match painted {
                Ok(png) => media.bytes = png,
                Err(why) => {
                    let message = format!("Could not add the picture {} to the Word file: {why}.", media.source);
                    media.bytes = crate::pptx::films::GRAY.to_vec();
                    self.warn("docx.picture", message);
                }
            }
        }
    }
}

impl Size {
    /// Its natural size in points, width and height: at its own resolution, or at
    /// [`USUAL_DPI`] when it says none. The PowerPoint export and import measure crops in
    /// it too.
    pub(crate) fn points(self) -> (f64, f64) {
        let dpi = self.dpi.filter(|dpi| *dpi > 0.0).unwrap_or(USUAL_DPI);
        (f64::from(self.width) * 72.0 / dpi, f64::from(self.height) * 72.0 / dpi)
    }
}

/// The size of a PNG, JPEG or GIF picture, from its header.
pub(crate) fn size(bytes: &[u8]) -> Option<Size> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png_size(bytes)
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        jpeg_size(bytes)
    } else if bytes.starts_with(b"GIF8") {
        let width = u16::from_le_bytes([*bytes.get(6)?, *bytes.get(7)?]);
        let height = u16::from_le_bytes([*bytes.get(8)?, *bytes.get(9)?]);
        Some(Size { width: u32::from(width), height: u32::from(height), dpi: None })
    } else {
        None
    }
}

/// A number of four bytes, most significant first, at `at`.
fn big_endian(bytes: &[u8], at: usize) -> Option<u32> {
    let four: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(four))
}

/// The size of a PNG picture. A PNG file is a signature, then chunks (a length, a name,
/// the data, a checksum); the first, `IHDR`, gives the size, and a `pHYs` chunk, if any,
/// the resolution in pixels per meter.
fn png_size(bytes: &[u8]) -> Option<Size> {
    let width = big_endian(bytes, 16)?;
    let height = big_endian(bytes, 20)?;
    let mut dpi = None;
    let mut at = 8;
    while let Some(length) = big_endian(bytes, at) {
        let name = bytes.get(at + 4..at + 8)?;
        if name == b"pHYs" && bytes.get(at + 16) == Some(&1) {
            // Unit 1 is the meter: an inch is 0.0254 of one.
            dpi = big_endian(bytes, at + 8).map(|per_metre| f64::from(per_metre) * 0.0254);
        }
        if name == b"IDAT" || name == b"IEND" {
            break;
        }
        at += 12 + usize::try_from(length).ok()?;
    }
    Some(Size { width, height, dpi })
}

/// The size of a JPEG picture. A JPEG file is a list of segments, each a marker (`FF`
/// and a byte) and, for most, a length; a "start of frame" segment gives the size, and
/// the `APP0` segment of JFIF the resolution.
fn jpeg_size(bytes: &[u8]) -> Option<Size> {
    let mut at = 2;
    let mut dpi = None;
    loop {
        if *bytes.get(at)? != 0xff {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        let length = usize::from(u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?]));
        if marker == 0xe0 && bytes.get(at + 4..at + 9) == Some(b"JFIF\0".as_slice()) {
            let density = f64::from(u16::from_be_bytes([*bytes.get(at + 12)?, *bytes.get(at + 13)?]));
            // Unit 1: dots per inch; unit 2: per centimeter.
            dpi = match bytes.get(at + 11)? {
                1 => Some(density),
                2 => Some(density * 2.54),
                _ => None,
            };
        }
        // The frames: C0 to CF, but C4 (tables), C8 and CC, which are not.
        if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
            let height = u16::from_be_bytes([*bytes.get(at + 5)?, *bytes.get(at + 6)?]);
            let width = u16::from_be_bytes([*bytes.get(at + 7)?, *bytes.get(at + 8)?]);
            return Some(Size { width: u32::from(width), height: u32::from(height), dpi });
        }
        at += 2 + length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_read_from_the_header() {
        let png = super::super::tests::PICTURE;
        assert_eq!(size(&png), Some(Size { width: 1, height: 1, dpi: None }));
        // A JPEG with a JFIF segment at 300 dots per inch and a frame of 640 × 480.
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 1, 0x01, 0x2c, 0x01, 0x2c, 0, 0, 0xff,
            0xc0, 0, 17, 8, 0x01, 0xe0, 0x02, 0x80,
        ];
        assert_eq!(size(&jpeg), Some(Size { width: 640, height: 480, dpi: Some(300.0) }));
        let gif = [b'G', b'I', b'F', b'8', b'9', b'a', 10, 0, 20, 0];
        assert_eq!(size(&gif), Some(Size { width: 10, height: 20, dpi: None }));
        assert_eq!(size(b"<svg/>"), None);
    }
}
