//! The pictures of a page, brought down to the size a view shows them at.
//!
//! A page travels to a window as SVG, with its pictures (photos, plots) inside, whole. The web
//! view of Linux draws a picture far smaller than it is by taking one pixel here and there: a
//! line one or two pixels wide, such as the axis of a plot, falls between them and is not
//! there. A plot is often made for a whole slide and shown at a quarter of it, so this happens on the
//! canvas and on the screen of a talk as well as in a thumbnail. So each picture is first
//! brought down to the size it is shown at, each new pixel being the mean of those it covers:
//! the line becomes paler, and stays.
//!
//! The text and the drawings of the page are left as they are: they are drawn well at any size.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::sync::{Arc, Mutex, PoisonError};

use base64::prelude::{Engine as _, BASE64_STANDARD};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::{resize, FilterType};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, RgbaImage};
use roxmltree::{Attribute, Document, Node};
use svgtypes::Transform;

/// How many letters of pictures are kept at most, all together (64 MB).
const ROOM: usize = 64_000_000;
/// The size, in pixels, under which a picture is left as it is: a small table of colors, a QR code.
pub(crate) const TINY: u32 = 64;
/// How well a photo is written again, out of 100: what is lost cannot be seen.
const PHOTO: u8 = 93;

/// Makes the pictures of pages small, and remembers those it made: while a person types beside
/// a picture, the page changes at every key and the picture does not.
#[derive(Debug, Default)]
pub struct SmallPictures {
    /// The pictures made.
    kept: Mutex<Kept>,
}

/// The pictures kept, and the room they take.
#[derive(Debug, Default)]
struct Kept {
    /// By a fingerprint of the whole picture and of the size asked; `None` for one that is to
    /// be left as it is. (`Arc`: shared with whoever reads it, not copied.)
    pictures: HashMap<u64, Option<Arc<str>>>,
    /// The letters of them all.
    room: usize,
}

/// A piece of the SVG to write again: from where to where, and what to put there.
type Change = (std::ops::Range<usize>, Arc<str>);

impl SmallPictures {
    /// A page for a view `scale` pixels to the point: the same SVG, where a picture that has more
    /// pixels than the view shows is replaced by a smaller one.
    #[must_use]
    pub fn shrunk(&self, svg: String, scale: f64) -> String {
        if !svg.contains("<image") {
            return svg;
        }
        // An SVG that cannot be read is sent as it is: the window makes what it can of it.
        let Ok(document) = Document::parse(&svg) else { return svg };
        let images = document.descendants().filter(|node| node.has_tag_name((SVG, "image")));
        let changes: Vec<Change> = images.filter_map(|image| self.change(image, scale)).collect();
        rewritten(&svg, &changes)
    }

    /// What to change for one picture; `None` to leave it as it is.
    fn change(&self, image: Node<'_, '_>, scale: f64) -> Option<Change> {
        // One whose pixels are meant to be seen.
        if image.attribute("style").is_some_and(|style| style.contains("pixelated")) {
            return None;
        }
        let address = address_of(image)?;
        let shown = shown_size(image, scale)?;
        // The fingerprint stands for the picture: the text of a photo is several million letters.
        let mut hasher = DefaultHasher::new();
        (address.value(), shown).hash(&mut hasher);
        let print = hasher.finish();
        let known = self.kept().pictures.get(&print).cloned();
        let small = known.unwrap_or_else(|| {
            // Made outside the lock: a photo takes a while, and other windows ask too.
            let made = smaller(address.value(), shown).map(Arc::from);
            self.kept().keep(print, made.clone());
            made
        });
        Some((address.range_value(), small?))
    }

    /// The pictures kept, locked for the caller.
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept {
    /// Keeps one more picture. When there is no room left, the others are forgotten: those still
    /// shown are made again when they are next asked for.
    fn keep(&mut self, print: u64, made: Option<Arc<str>>) {
        let size = made.as_ref().map_or(0, |picture| picture.len());
        if self.room + size > ROOM {
            *self = Kept::default();
        }
        self.room += size;
        self.pictures.insert(print, made);
    }
}

/// The name space of SVG, and that of the addresses in it.
const SVG: &str = "http://www.w3.org/2000/svg";
/// See [`SVG`].
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// The attribute that holds a picture: `xlink:href`, or `href` alone.
fn address_of<'a, 'input>(image: Node<'a, 'input>) -> Option<Attribute<'a, 'input>> {
    image.attribute_node((XLINK, "href")).or_else(|| image.attribute_node("href"))
}

/// The SVG with the changes made. They come in the order of the text, and apart from each other.
fn rewritten(svg: &str, changes: &[Change]) -> String {
    // `mut`: what is between the changes is copied, then the change, and so on to the end.
    let mut text = String::with_capacity(svg.len());
    let mut done = 0;
    for (place, new) in changes {
        text.push_str(&svg[done..place.start]);
        text.push_str(new);
        done = place.end;
    }
    text.push_str(&svg[done..]);
    text
}

/// How many pixels wide and high a picture is shown, in a view `scale` pixels to the point.
///
/// The picture has a size of its own, which the transforms on it and around it change. (For one
/// inside a pattern, the scale of the pattern is not known here and is taken for 1.)
fn shown_size(image: Node<'_, '_>, scale: f64) -> Option<(u32, u32)> {
    let side = |name: &str| image.attribute(name).and_then(|value| value.parse::<f64>().ok());
    let (width, height) = (side("width")?, side("height")?);
    // The sides of the picture as two arrows; each transform, from the nearest out, turns and
    // stretches them. Where the picture is does not matter, so the shifts are left out.
    let (mut across, mut down) = ((width, 0.0), (0.0, height));
    for node in image.ancestors() {
        let Some(written) = node.attribute("transform") else { continue };
        let by: Transform = written.parse().ok()?;
        let turned = |(x, y): (f64, f64)| (by.a * x + by.c * y, by.b * x + by.d * y);
        (across, down) = (turned(across), turned(down));
    }
    let pixels = |(x, y): (f64, f64)| (x.hypot(y) * scale).ceil().clamp(1.0, f64::from(u32::MAX));
    // Between 1 and the largest `u32`, and whole: nothing is lost.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((pixels(across) as u32, pixels(down) as u32))
}

/// A picture brought down to at most a size, as the address that holds it; `None` when it is
/// left as it is: it is not larger, or it is none that can be read here (a drawing in SVG).
fn smaller(address: &str, (width, height): (u32, u32)) -> Option<String> {
    let (_, data) = address.strip_prefix("data:image/")?.split_once(";base64,")?;
    let bytes = BASE64_STANDARD.decode(data.trim()).ok()?;
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    // A photo stays a photo: as PNG it would take ten times the room.
    let is_photo = reader.format() == Some(ImageFormat::Jpeg);
    let mut decoder = reader.into_decoder().ok()?;
    // The colors of print: what they look like depends on a profile that is not read here.
    if matches!(decoder.original_color_type(), ExtendedColorType::Cmyk8) {
        return None;
    }
    let (profile, orientation) = (decoder.icc_profile().ok().flatten(), decoder.orientation().ok()?);
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    // The way the camera was held: the window reads it in the photo, and could not in what is
    // written here.
    picture.apply_orientation(orientation);
    let (wide, high) = (picture.width(), picture.height());
    if wide.min(high) < TINY || (wide <= width && high <= height) {
        return None;
    }
    let small = brought_down(picture, width.min(wide), height.min(high));
    let mut file = Vec::new();
    let kind = if is_photo {
        written(JpegEncoder::new_with_quality(&mut file, PHOTO), &small, profile)?;
        "jpeg"
    } else {
        written(PngEncoder::new(&mut file), &small, profile)?;
        "png"
    };
    Some(format!("data:image/{kind};base64,{}", BASE64_STANDARD.encode(file)))
}

/// Writes a picture, with what its colors mean (`profile`) if it said so; `None` when it cannot
/// be written.
fn written(mut encoder: impl ImageEncoder, picture: &DynamicImage, profile: Option<Vec<u8>>) -> Option<()> {
    if let Some(profile) = profile {
        // One that cannot be written is left out.
        let _ = encoder.set_icc_profile(profile);
    }
    let (wide, high, color) = (picture.width(), picture.height(), picture.color());
    encoder.write_image(picture.as_bytes(), wide, high, color.into()).ok()
}

/// A picture at another size, each pixel the mean of those it covers.
fn brought_down(picture: DynamicImage, width: u32, height: u32) -> DynamicImage {
    if !picture.color().has_alpha() {
        return DynamicImage::ImageRgb8(resize(&picture.to_rgb8(), width, height, FilterType::Triangle));
    }
    // The color under a clear pixel is not seen (it is often black): each color first counts as
    // much as it is seen, or a dark line would appear around what is cut out.
    let mut pixels = picture.to_rgba8();
    each_color(&mut pixels, |color, seen| color * seen / 255);
    let mut small = resize(&pixels, width, height, FilterType::Triangle);
    each_color(&mut small, |color, seen| (color * 255).checked_div(seen).unwrap_or(0).min(255));
    DynamicImage::ImageRgba8(small)
}

/// Changes the red, the green and the blue of every pixel, from its color and how much it is
/// seen (from 0, clear, to 255).
fn each_color(picture: &mut RgbaImage, change: impl Fn(u32, u32) -> u32) {
    for pixel in picture.pixels_mut() {
        let [red, green, blue, seen] = pixel.0;
        let changed = |color: u8| u8::try_from(change(u32::from(color), u32::from(seen))).unwrap_or(u8::MAX);
        pixel.0 = [changed(red), changed(green), changed(blue), seen];
    }
}

#[cfg(test)]
#[path = "small_tests.rs"]
mod tests;
