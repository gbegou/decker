//! Pictures of a kind Office does not take (SVG, PDF, WebP), painted in pixels for it.
//!
//! Word and PowerPoint show PNG, JPEG and GIF pictures. Another kind is painted as a PNG,
//! sharp enough to print. An SVG goes in the file too, as Office itself does since 2016: the
//! `a:blip` names the PNG, and an extension of it names the SVG ([`blip`]). A program that knows
//! the extension draws the SVG, sharp at any size; the others show the PNG.

use decker_typeset::{typeset_picture, Compiled, Engine};

/// How many pixels a point of a picture is painted with: 216 to the inch, sharp in print.
const PIXELS_PER_POINT: f32 = 3.0;

/// The longest side of a painted picture, in pixels: a poster is not worth a file of hundreds of
/// megabytes.
const LONGEST: f32 = 6000.0;

/// Whether a kind of picture, named by the ending of its file (lower case), has to be painted.
pub(crate) fn is_painted(extension: &str) -> bool {
    matches!(extension, "svg" | "pdf" | "webp")
}

/// A picture as a PNG that says its resolution, so that it keeps its natural size. `engine` is
/// made the first time it is needed: it loads its fonts, which takes a moment.
pub(crate) fn painted(engine: &mut Option<Engine>, extension: &str, content: Vec<u8>) -> Result<Vec<u8>, String> {
    let engine = engine.get_or_insert_with(Engine::new);
    page_painted(&typeset_picture(engine, extension, content)?)
}

/// The first page of what was typeset, as a PNG that says its resolution.
pub(crate) fn page_painted(page: &Compiled) -> Result<Vec<u8>, String> {
    let (width, height) = page.page_size(0).unwrap_or((1.0, 1.0));
    #[allow(clippy::cast_possible_truncation)] // A side in points fits in an `f32`.
    let longest = width.max(height).max(1.0) as f32;
    let pixels = PIXELS_PER_POINT.min(LONGEST / longest);
    let png = page.png(0, pixels).ok_or("it could not be drawn")?;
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
