//! Pictures of a kind Office does not take (SVG, PDF, WebP), painted in pixels for it.
//!
//! Word and PowerPoint show PNG, JPEG and GIF pictures. Another kind is painted as a PNG,
//! sharp enough to print. An SVG goes in the file too, as Office itself does since 2016: the
//! `a:blip` names the PNG, and an extension of it names the SVG ([`blip`]). A program that knows
//! the extension draws the SVG, sharp at any size; the others show the PNG.

use std::sync::atomic::{AtomicUsize, Ordering};

use base64::prelude::BASE64_STANDARD;
use base64::Engine as _;
use decker_typeset::{typeset_picture, Compiled, Engine};

/// How many pixels a point of a picture is painted with: 216 to the inch, sharp in print.
const PIXELS_PER_POINT: f32 = 3.0;

/// The longest side of a painted picture, in pixels: a poster is not worth a file of hundreds of
/// megabytes.
const LONGEST: f32 = 6000.0;

/// The least a picture is taken to be printed at: one made small and enlarged later in Word stays readable.
const LEAST_PRINTED: f64 = 0.25;

/// Whether a kind of picture, named by the ending of its file (lower case), has to be painted.
pub(crate) fn is_painted(extension: &str) -> bool {
    matches!(extension, "svg" | "pdf" | "webp")
}

/// A picture as a PNG that says its resolution, so that it keeps its natural size. `engine` is
/// made the first time it is needed: it loads its fonts, which takes a moment.
pub(crate) fn painted(engine: &mut Option<Engine>, extension: &str, content: Vec<u8>) -> Result<Vec<u8>, String> {
    Unpainted { printed: 1.0, ..Unpainted::read(engine, extension, content, 0)? }.paint()
}

/// The first page of what was typeset, as a PNG that says its resolution.
pub(crate) fn page_painted(page: &Compiled) -> Result<Vec<u8>, String> {
    let natural = page.page_size(0).unwrap_or((1.0, 1.0));
    paint(page, natural, 1.0)
}

/// A picture read and laid out, to be painted once its size on the page is known.
pub(crate) struct Unpainted {
    /// Where the painted picture goes, for whoever keeps it.
    pub(crate) rank: usize,
    /// Its one page.
    page: Compiled,
    /// Its natural size in points, width and height.
    pub(crate) natural: (f64, f64),
    /// How large it is printed at the most, 1 being its natural size.
    pub(crate) printed: f64,
}

impl Unpainted {
    /// Reads a picture. `engine` as for [`painted`].
    pub(crate) fn read(
        engine: &mut Option<Engine>,
        extension: &str,
        content: Vec<u8>,
        rank: usize,
    ) -> Result<Unpainted, String> {
        let engine = engine.get_or_insert_with(Engine::new);
        let has_patterns = extension == "pdf" && has(&content, b"PatternType");
        let mut page = typeset_picture(engine, extension, content)?;
        let natural = page.page_size(0).ok_or("it is empty")?;
        if let Some(drawn) = has_patterns.then(|| through_svg(engine, &page)).flatten() {
            page = drawn;
        }
        Ok(Unpainted { rank, page, natural, printed: 0.0 })
    }

    /// Paints it.
    fn paint(&self) -> Result<Vec<u8>, String> {
        paint(&self.page, self.natural, self.printed)
    }
}

/// Whether some bytes hold others.
fn has(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|part| part == wanted)
}

/// The page of a PDF drawn again from its SVG. Cairo, and so Inkscape and matplotlib, often writes a surface as a
/// pattern whose tiles are far apart. Typst paints such a tile with all the empty room around it: one figure took ten
/// seconds and seven gigabytes of memory. An SVG has no such room. `None` when there is no pattern after all, or a
/// photo, which would be lost on the way.
fn through_svg(engine: &Engine, page: &Compiled) -> Option<Compiled> {
    let svg = page.svg(0)?;
    // Typst puts the picture in its own SVG, whole, as the address of an image.
    let (_, inner) = svg.split_once("data:image/svg+xml;base64,")?;
    let inner = BASE64_STANDARD.decode(inner.split('"').next()?).ok()?;
    if !has(&inner, b"<pattern") || has(&inner, b"<image") {
        return None;
    }
    typeset_picture(engine, "svg", inner).ok()
}

/// Paints pictures, several at a time. A picture printed at half its size has half the pixels on each side, a quarter
/// of the work, and is as sharp on paper.
pub(crate) fn all_painted(pictures: &[Unpainted]) -> Vec<Result<Vec<u8>, String>> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(pictures.len());
    let work = || {
        let mut done = Vec::new();
        // Each thread takes the next picture that nobody has.
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(picture) = pictures.get(at) else { return done };
            done.push((at, picture.paint()));
        }
    };
    let mut done: Vec<(usize, Result<Vec<u8>, String>)> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        // A panic goes on in the caller, as if there were no thread.
        running
            .into_iter()
            .flat_map(|one| one.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, painted)| painted).collect()
}

/// A page as a PNG that says its resolution: that of a picture `natural` points large, printed `printed` times as
/// large as it is.
fn paint(page: &Compiled, natural: (f64, f64), printed: f64) -> Result<Vec<u8>, String> {
    #[allow(clippy::cast_possible_truncation)] // A side in points fits in an `f32`, and so does a share.
    let (longest, printed) = (natural.0.max(natural.1).max(1.0) as f32, printed.clamp(LEAST_PRINTED, 1.0) as f32);
    let pixels = (PIXELS_PER_POINT * printed).min(LONGEST / longest);
    // The page can be of another size than the picture: Typst takes a pixel of an SVG for 3/4 of a point.
    let own = page.page_size(0).map_or(natural.0, |size| size.0).max(1.0);
    #[allow(clippy::cast_possible_truncation)]
    let enlarged = (natural.0 / own) as f32;
    let png = page.png(0, pixels * enlarged).ok_or("it could not be drawn")?;
    Ok(with_resolution(png, pixels))
}

/// The element that names a picture of an Office file by the id of its relationship, with the SVG
/// it was painted from when there is one. `seen` is how much of it is seen, from 0 to 1. `crop`
/// and what follows stand beside it, not in it.
pub(crate) fn blip(picture: &str, svg: Option<&str>, seen: Option<f64>) -> String {
    let clear = seen.filter(|seen| *seen < 1.0).map(|seen| {
        let share = (seen.max(0.0) * 100_000.0).round();
        format!("<a:alphaModFix amt=\"{share}\"/>")
    });
    // The address in braces is the one Office gives this extension.
    let svg = svg.map(|svg| {
        format!(
            "<a:extLst><a:ext uri=\"{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}\">\
             <asvg:svgBlip xmlns:asvg=\"http://schemas.microsoft.com/office/drawing/2016/SVG/main\" \
             r:embed=\"{svg}\"/></a:ext></a:extLst>"
        )
    });
    let inside = clear.unwrap_or_default() + &svg.unwrap_or_default();
    if inside.is_empty() {
        format!("<a:blip r:embed=\"{picture}\"/>")
    } else {
        format!("<a:blip r:embed=\"{picture}\">{inside}</a:blip>")
    }
}

/// The type of the pictures of an ending, for `[Content_Types].xml`: `image/svg+xml`, `image/png`.
pub(crate) fn mime(extension: &str) -> String {
    match extension {
        "svg" => String::from("image/svg+xml"),
        "mp4" | "m4v" => String::from("video/mp4"),
        other => format!("image/{other}"),
    }
}

/// A PNG with its resolution written in, `pixels` pixels to a point: a `pHYs` chunk after the
/// first chunk (`IHDR`, which always takes the bytes 8 to 33).
pub(crate) fn with_resolution(mut png: Vec<u8>, pixels: f32) -> Vec<u8> {
    const AFTER_THE_FIRST_CHUNK: usize = 33;
    if png.len() < AFTER_THE_FIRST_CHUNK {
        return png;
    }
    // A point is 1/72 inch, an inch 0.0254 m; the format wants pixels per meter, unit 1.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Between 1 and 9000.
    let per_meter = (pixels * 72.0 / 0.0254).round() as u32;
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(per_meter.to_be_bytes());
    chunk.extend(per_meter.to_be_bytes());
    chunk.push(1);
    let sum = checksum(&chunk);
    let mut whole = 9_u32.to_be_bytes().to_vec();
    whole.extend(chunk);
    whole.extend(sum.to_be_bytes());
    png.splice(AFTER_THE_FIRST_CHUNK..AFTER_THE_FIRST_CHUNK, whole);
    png
}

/// The checksum of a chunk of a PNG: CRC-32, a bit at a time, which is fast enough for 13 bytes.
fn checksum(bytes: &[u8]) -> u32 {
    let mut sum = u32::MAX;
    for byte in bytes {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = if sum & 1 == 1 { (sum >> 1) ^ 0xEDB8_8320 } else { sum >> 1 };
        }
    }
    !sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_printed_small_has_fewer_pixels_and_the_same_natural_size() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"/>"#;
        let mut engine = None;
        let pictures: Vec<Unpainted> = [2.0, 0.5]
            .into_iter()
            .enumerate()
            .map(|(rank, printed)| {
                let picture = Unpainted::read(&mut engine, "svg", svg.to_vec(), rank).expect("read");
                Unpainted { printed, ..picture }
            })
            .collect();
        let sizes: Vec<_> = all_painted(&pictures)
            .into_iter()
            .map(|png| crate::docx::pictures::size(&png.expect("painted")).expect("a PNG"))
            .collect();
        assert_eq!([sizes[0].width, sizes[1].width], [900, 450]);
        assert!(sizes.iter().all(|size| (size.points().0 - 300.0).abs() < 1.0), "{sizes:?}");
    }

    #[test]
    fn a_pdf_with_distant_tiles_is_painted_without_the_room_between_them() {
        // A square filled with a tile of 20 points that comes back every 9000.
        let tile = "0 0 1 rg 0 0 20 20 re f";
        let page = "/Pattern cs /P scn 0 0 20 20 re f";
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 50]/Contents 4 0 R/Resources<</Pattern<</P 5 0 R>>>>>>".to_string(),
            format!("<</Length {}>>\nstream\n{page}\nendstream", page.len()),
            format!(
                "<</PatternType 1/PaintType 1/TilingType 1/BBox[0 0 20 20]/XStep 9000/YStep 9000/Resources<<>>/Length {}>>\n\
                 stream\n{tile}\nendstream",
                tile.len()
            ),
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut places = Vec::new();
        for (rank, object) in objects.iter().enumerate() {
            places.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", rank + 1));
        }
        let table = pdf.len();
        pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
        for place in places {
            pdf.push_str(&format!("{place:010} 00000 n \n"));
        }
        pdf.push_str(&format!("trailer\n<</Size 6/Root 1 0 R>>\nstartxref\n{table}\n%%EOF"));
        let picture = Unpainted::read(&mut None, "pdf", pdf.into_bytes(), 0).expect("read");
        assert!((picture.natural.0 - 100.0).abs() < 0.1, "{:?}", picture.natural);
        assert!(picture.page.page_size(0).expect("a page").0 < 80.0, "drawn from its SVG");
        let size = crate::docx::pictures::size(&painted_whole(&picture)).expect("a PNG");
        assert_eq!((size.width, size.height), (300, 150));
        assert!((size.points().0 - 100.0).abs() < 1.0);
    }

    /// A picture painted at its natural size.
    fn painted_whole(picture: &Unpainted) -> Vec<u8> {
        paint(&picture.page, picture.natural, 1.0).expect("painted")
    }

    #[test]
    fn a_painted_picture_keeps_its_natural_size() {
        // The check value of CRC-32, given with its definition.
        assert_eq!(checksum(b"123456789"), 0xCBF4_3926);
        let svg =
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200"><rect width="9" height="9"/></svg>"#;
        let png = painted(&mut None, "svg", svg.to_vec()).expect("painted");
        let (width, height) = crate::docx::pictures::size(&png).expect("a PNG").points();
        // Typst takes a pixel of an SVG for 1/96 inch: 400 of them are 300 points.
        assert!((width - 300.0).abs() < 1.0 && (height - 150.0).abs() < 1.0, "{width} × {height}");
    }
}
