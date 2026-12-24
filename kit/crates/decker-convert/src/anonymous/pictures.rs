//! PNG, GIF and WebP pictures without what they say besides the picture.
//!
//! Each of these formats is a list of pieces with a name and a length: the pieces the picture is
//! drawn from are kept, the others are left out. (JPEG is cleaned in `decker-typeset`, which needs
//! it for the PDF.)

/// Why a picture could not be cleaned.
const DAMAGED: &str = "it could not be read to its end";

/// The optional chunks of a PNG that change how it is drawn: colors, transparency, resolution,
/// animation. The other optional ones are texts, dates and what programs add for themselves.
const DRAWN: [&[u8; 4]; 15] = [
    b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"bKGD", b"pHYs", b"sPLT", b"cICP", b"mDCV", b"cLLI",
    b"acTL", b"fcTL", b"fdAT",
];

/// A PNG without its texts, its dates and its EXIF data. A chunk is a length, a name of four
/// letters, the content and a checksum; the name of one that is needed starts with a capital.
pub(super) fn png(content: &[u8]) -> Result<Vec<u8>, String> {
    let mut clean = content.get(..8).ok_or(DAMAGED)?.to_vec();
    let mut at = 8;
    loop {
        let length = number(content, at, u32::from_be_bytes).ok_or(DAMAGED)?;
        let name = content.get(at + 4..at + 8).ok_or(DAMAGED)?;
        let chunk = content.get(at..at + 12 + length).ok_or(DAMAGED)?;
        if name[0].is_ascii_uppercase() || DRAWN.iter().any(|drawn| *drawn == name) {
            clean.extend(chunk);
        }
        // What follows the end is not of the picture.
        if name == b"IEND" {
            return Ok(clean);
        }
        at += chunk.len();
    }
}

/// A WebP without its EXIF and XMP data: chunks with a name, a length and a content, which takes
/// an even number of bytes.
pub(super) fn webp(content: &[u8]) -> Result<Vec<u8>, String> {
    let mut clean = content.get(..12).ok_or(DAMAGED)?.to_vec();
    let mut at = 12;
    while at < content.len() {
        let length = number(content, at + 4, u32::from_le_bytes).ok_or(DAMAGED)?;
        let end = (at + 8 + length + length % 2).min(content.len());
        let chunk = content.get(at..end).filter(|chunk| chunk.len() >= 8 + length).ok_or(DAMAGED)?;
        match &chunk[..4] {
            b"EXIF" | b"XMP " => {}
            b"VP8X" if chunk.len() > 8 => {
                clean.extend(chunk);
                // Two bits of its first byte say that the chunks left out are there.
                let flags = clean.len() - chunk.len() + 8;
                clean[flags] &= !0b1100;
            }
            _ => clean.extend(chunk),
        }
        at = end;
    }
    let size = u32::try_from(clean.len() - 8).map_err(|error| error.to_string())?;
    clean[4..8].copy_from_slice(&size.to_le_bytes());
    Ok(clean)
}

/// A GIF without its comments and what programs add (XMP); the count of its turns is kept.
pub(super) fn gif(content: &[u8]) -> Result<Vec<u8>, String> {
    /// The size of the table of colors a byte of flags announces.
    fn colors(flags: u8) -> usize {
        if flags & 0x80 == 0 {
            return 0;
        }
        3 << ((flags & 7) + 1)
    }
    let mut at = 13 + colors(*content.get(10).ok_or(DAMAGED)?);
    let mut clean = content.get(..at).ok_or(DAMAGED)?.to_vec();
    loop {
        let (start, kind) = (at, *content.get(at).ok_or(DAMAGED)?);
        let label = content.get(at + 1).copied().unwrap_or_default();
        match kind {
            0x3B => {
                clean.push(kind);
                return Ok(clean);
            }
            0x2C => at += 11 + colors(*content.get(at + 9).ok_or(DAMAGED)?),
            0x21 => at += 2,
            _ => return Err(DAMAGED.to_string()),
        }
        // The content: pieces of at most 255 bytes, each after its length, up to an empty one.
        let first = at;
        loop {
            let length = usize::from(*content.get(at).ok_or(DAMAGED)?);
            at += 1 + length;
            if length == 0 {
                break;
            }
        }
        let piece = content.get(start..at).ok_or(DAMAGED)?;
        let turns = [&b"NETSCAPE2.0"[..], b"ANIMEXTS1.0"].iter().any(|name| content[first + 1..].starts_with(name));
        let is_added = kind == 0x21 && (label == 0xFE || (label == 0xFF && !turns));
        if !is_added {
            clean.extend(piece);
        }
    }
}

/// A number of four bytes.
fn number(content: &[u8], at: usize, read: fn([u8; 4]) -> u32) -> Option<usize> {
    let four: [u8; 4] = content.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(read(four)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether some bytes hold a word.
    fn holds(bytes: &[u8], word: &[u8]) -> bool {
        bytes.windows(word.len()).any(|window| window == word)
    }

    #[test]
    fn a_png_keeps_its_picture_and_its_resolution_alone() {
        let plain = crate::docx::tests::PICTURE.to_vec();
        let sized = crate::painted::with_resolution(plain, 3.0);
        let text = [&11_u32.to_be_bytes()[..], b"tEXtAuthor\0Ana ", &[0; 4]].concat();
        let mut named = sized.clone();
        // After the first chunk, and once more after the end.
        named.splice(33..33, text.clone());
        named.extend(&text);
        assert_eq!(png(&named).as_deref(), Ok(&sized[..]));
        for length in 0..sized.len() {
            assert!(png(&sized[..length]).is_err());
        }
    }

    #[test]
    fn a_gif_loses_its_comments_and_still_turns() {
        let head = [&b"GIF89a"[..], &[1, 0, 1, 0, 0x80, 0, 0], &[0, 0, 0, 255, 255, 255]].concat();
        let turns = [&[0x21, 0xFF, 11][..], b"NETSCAPE2.0", &[3, 1, 0, 0, 0]].concat();
        let note = [&[0x21, 0xFE, 3][..], b"Ana", &[0]].concat();
        let added = [&[0x21, 0xFF, 11][..], b"XMP DataXMP", &[3], b"Ana", &[0]].concat();
        // A comment inside the data of the picture is no comment.
        let picture = [&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 3, 0x21, 0xFE, 1, 0][..], &[0x3B]].concat();
        let whole = [&head[..], &turns, &note, &added, &picture].concat();
        assert_eq!(gif(&whole), Ok([&head[..], &turns, &picture].concat()));
        for length in 0..whole.len() {
            assert!(gif(&whole[..length]).is_err());
        }
    }

    #[test]
    fn a_webp_loses_its_exif_data_and_says_so() {
        let chunk = |name: &[u8], content: &[u8]| {
            let length = u32::try_from(content.len()).expect("short").to_le_bytes();
            [name, &length, content, &[0][..content.len() % 2]].concat()
        };
        let (extended, picture) = (chunk(b"VP8X", &[0b0001_1100, 0, 0, 0]), chunk(b"VP8L", &[1, 2, 3]));
        let pieces = [&extended[..], &chunk(b"EXIF", b"Ana"), &picture, &chunk(b"XMP ", b"Ana")].concat();
        let size = u32::try_from(pieces.len() + 4).expect("short").to_le_bytes();
        let clean = webp(&[b"RIFF", &size[..], b"WEBP", &pieces].concat()).expect("cleaned");
        assert!(!holds(&clean, b"Ana") && holds(&clean, &picture));
        assert_eq!(clean[20], 0b0001_0000);
        assert_eq!(number(&clean, 4, u32::from_le_bytes), Some(clean.len() - 8));
    }
}
