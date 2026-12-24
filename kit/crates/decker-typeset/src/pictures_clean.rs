//! Taking out of a PDF what its photographs say of who took them, for an anonymous file; and out of a
//! photograph alone, for the other formats.
//!
//! Typst puts a JPEG picture in a PDF as it is, and a camera or a phone writes in it the name of
//! its owner, its serial number, the place and the time (EXIF, XMP, IPTC). The other pictures
//! (PNG, WebP, GIF) are decoded and written anew, and lose theirs by themselves; the information
//! of a PDF used as a picture is left behind too, but not that of the photographs in it, nor of
//! those in an SVG.
//!
//! So it is the finished file that is cleaned: every JPEG in it, wherever it came from. What is
//! taken out is overwritten with zeros, never cut, because the table at the end of a PDF says
//! at which byte each object starts.
//!
//! *Written for Typst 0.14, which writes the pictures as `/DCTDecode` streams with their length
//! in the same dictionary. The tests of `tests/anonymous.rs` tell if an upgrade changes that.*

/// Overwrites the metadata of every JPEG picture of a PDF.
pub(crate) fn clean(pdf: &mut [u8]) {
    let mut from = 0;
    while let Some((start, end)) = next_stream(pdf, from) {
        let is_jpeg = pdf[start..end].starts_with(&[0xFF, 0xD8]);
        if is_jpeg {
            clean_jpeg(&mut pdf[start..end]);
        }
        from = end;
    }
}

/// A JPEG photograph without what the camera and its owner wrote in it, for a file that is copied
/// as it is (a Word file, a LaTeX folder). The picture turns as it did: which side is up is the one
/// thing kept.
///
/// ```
/// let photograph = b"\xFF\xD8\xFF\xFE\0\x05Ana\xFF\xD9";
/// assert!(!decker_typeset::clean_photograph(photograph).windows(3).any(|three| three == b"Ana"));
/// ```
pub fn clean_photograph(jpeg: &[u8]) -> Vec<u8> {
    let mut clean = jpeg.to_vec();
    clean_jpeg(&mut clean);
    if let Some(side @ 2..=8) = side_up(jpeg) {
        // The smallest EXIF there is: a segment of 34 bytes with one entry.
        let mut exif = b"\xFF\xE1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        exif.extend([side, 0, 0, 0, 0, 0, 0]);
        clean.splice(2..2, exif);
    }
    clean
}

/// Which side of a photograph is up, from its EXIF data: 1 for the picture as it is stored, 2 to
/// 8 for one to be turned or mirrored.
fn side_up(jpeg: &[u8]) -> Option<u8> {
    // The data comes before the pixels, in the first segments.
    let exif = &jpeg[find(jpeg, b"Exif\0\0")? + 6..];
    let little = exif.starts_with(b"II");
    let two = |at: usize| {
        let bytes = [*exif.get(at)?, *exif.get(at + 1)?];
        Some(if little { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let list = usize::from(two(if little { 4 } else { 6 })?);
    // Entries of twelve bytes: what it is, the kind of number, how many, the number.
    let entry = (0..usize::from(two(list)?)).map(|rank| list + 2 + 12 * rank).find(|at| two(*at) == Some(0x0112))?;
    u8::try_from(two(entry + 8)?).ok()
}

/// Where the data of the next stream of a PDF starts and ends, looking from `from` on.
///
/// The data starts after the word `stream` and a line end, and has the length its dictionary
/// says. When the length is not there as a number, the data ends at the word `endstream`.
fn next_stream(pdf: &[u8], from: usize) -> Option<(usize, usize)> {
    let word = from + find(pdf.get(from..)?, b"stream")?;
    let mut start = word + b"stream".len();
    // The word itself is also the end of `endstream`, and could be anywhere in a text.
    if pdf[..word].ends_with(b"end") {
        return Some((start, start));
    }
    start += usize::from(pdf.get(start) == Some(&b'\r'));
    if pdf.get(start) != Some(&b'\n') {
        return Some((word + 1, word + 1));
    }
    start += 1;
    let dictionary = &pdf[pdf[..word].windows(4).rposition(|four| four == b" obj").unwrap_or(from)..word];
    let end = length(dictionary).map(|length| start + length).filter(|end| *end <= pdf.len());
    let end = end.or_else(|| Some(start + find(&pdf[start..], b"endstream")?))?;
    Some((start, end))
}

/// The number after `/Length` in a dictionary; `None` when it is kept elsewhere (`12 0 R`).
fn length(dictionary: &[u8]) -> Option<usize> {
    let after = find(dictionary, b"/Length ")? + b"/Length ".len();
    let rest = std::str::from_utf8(&dictionary[after..]).ok()?;
    let digits = rest.split(|letter: char| !letter.is_ascii_digit()).next()?;
    let is_reference = rest[digits.len()..].trim_start().starts_with(|letter: char| letter.is_ascii_digit());
    if is_reference {
        None
    } else {
        digits.parse().ok()
    }
}

/// Where `word` first is in `bytes`.
fn find(bytes: &[u8], word: &[u8]) -> Option<usize> {
    bytes.windows(word.len()).position(|window| window == word)
}

/// Overwrites the metadata of a JPEG picture with zeros; the picture stays the same.
///
/// A JPEG is a list of segments: `FF`, a letter saying what it is, two bytes of length, its
/// content. After the segment "start of scan" come the pixels, up to the next `FF` that is
/// neither followed by a zero (a plain `FF` among the pixels) nor a restart mark.
fn clean_jpeg(jpeg: &mut [u8]) {
    let mut at = 2;
    while let (Some(0xFF), Some(&kind)) = (jpeg.get(at), jpeg.get(at + 1)) {
        match kind {
            // Filling between two segments.
            0xFF => at += 1,
            // The end. Telephones put a second picture after it, with metadata of its own.
            0xD9 => return jpeg[at + 2..].fill(0),
            // Marks without a content.
            0x01 | 0xD0..=0xD8 => at += 2,
            _ => {
                let Some(&[high, low]) = jpeg.get(at + 2..at + 4) else { return };
                let end = (at + 2 + usize::from(u16::from_be_bytes([high, low]))).min(jpeg.len());
                let content = at + 4..end.max(at + 4);
                if !is_needed(kind, &jpeg[content.clone()]) {
                    jpeg[content].fill(0);
                }
                at = if kind == 0xDA { end_of_pixels(jpeg, end) } else { end };
            }
        }
    }
}

/// Where the pixels that start at `from` end.
fn end_of_pixels(jpeg: &[u8], from: usize) -> usize {
    let is_end = |two: &[u8]| two[0] == 0xFF && !matches!(two[1], 0x00 | 0xD0..=0xD7);
    let end = jpeg.get(from..).and_then(|rest| rest.windows(2).position(is_end));
    end.map_or(jpeg.len(), |end| from + end)
}

/// Whether a picture needs this segment to be drawn as it should.
///
/// The "application" segments (`E0` to `EF`) and the comments (`FE`) are the metadata. Two of
/// them tell the colors: the color profile, and Adobe's note of how the colors were stored. The
/// name of the format (`JFIF`) is kept when no small picture is in it.
fn is_needed(kind: u8, content: &[u8]) -> bool {
    match kind {
        0xE0 => content.starts_with(b"JFIF\0") && content.len() == 14,
        0xE2 => content.starts_with(b"ICC_PROFILE\0"),
        0xEE => content.starts_with(b"Adobe"),
        0xE1..=0xEF | 0xFE => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A segment of a JPEG.
    fn segment(kind: u8, content: &[u8]) -> Vec<u8> {
        let length = u16::try_from(content.len() + 2).unwrap().to_be_bytes();
        [&[0xFF, kind], &length[..], content].concat()
    }

    #[test]
    fn the_pixels_and_the_colors_stay_and_the_rest_is_zeros() {
        let exif = segment(0xE1, b"Exif\0\0Owner: Ana");
        let kept =
            [segment(0xE2, b"ICC_PROFILE\0colors"), segment(0xEE, b"Adobe\0"), segment(0xDB, b"tables")].concat();
        let pixels = [segment(0xDA, b"scan"), vec![1, 0xFF, 0, 2, 0xFF, 0xD3, 7]].concat();
        let comment = segment(0xFE, b"by Ana");
        let end = [&pixels[..], &[0xFF, 0xD9]].concat();
        let mut jpeg = [&[0xFF, 0xD8][..], &exif, &kept, &pixels, &comment, &end, b"Exif Ana again"].concat();
        let before = jpeg.len();
        clean_jpeg(&mut jpeg);
        assert_eq!(jpeg.len(), before);
        assert_eq!(find(&jpeg, b"Ana"), None);
        for part in [&kept, &pixels, &end] {
            assert!(find(&jpeg, part).is_some());
        }
    }

    #[test]
    fn a_photograph_alone_still_turns() {
        for (order, entry) in [
            (&b"MM\0*\0\0\0\x08\0\x01"[..], &b"\x01\x12\0\x03\0\0\0\x01\0\x06\0\0"[..]),
            (b"II*\0\x08\0\0\0\x01\0", b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0"),
        ] {
            let exif = segment(0xE1, &[b"Exif\0\0", order, entry, b"\0\0\0\0Ana"].concat());
            let end = segment(0xDA, b"scan");
            let clean = clean_photograph(&[&[0xFF, 0xD8][..], &exif, &end, &[7, 0xFF, 0xD9]].concat());
            assert_eq!(find(&clean, b"Ana"), None);
            assert_eq!(side_up(&clean), Some(6));
            // The segment put in is whole: the one after it starts where it says.
            assert_eq!(clean[2..6], [0xFF, 0xE1, 0, 34]);
            assert_eq!(clean[38..40], [0xFF, 0xE1]);
        }
    }

    #[test]
    fn a_damaged_picture_or_file_is_no_reason_to_stop() {
        let whole = [&[0xFF, 0xD8][..], &segment(0xE1, b"Exif"), &segment(0xDA, b"s"), &[1, 2, 0xFF, 0xD9]].concat();
        for length in 0..whole.len() {
            clean_photograph(&whole[..length]);
            let file = [b"1 0 obj <</Length 900>>\nstream\n", &whole[..length], b"\nendstream"].concat();
            clean(&mut file.clone());
        }
        clean_jpeg(&mut [0xFF, 0xD8, 0xFF, 0xE1, 0, 0]);
    }

    #[test]
    fn the_length_of_a_stream_is_read_when_it_is_there() {
        assert_eq!(length(b"<</Length 31/Filter /X>>"), Some(31));
        assert_eq!(length(b"<</Length 31 0 R>>"), None);
        assert_eq!(length(b"<</Filter /X>>"), None);
    }
}
