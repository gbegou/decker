//! Pictures in the formats of Windows (EMF and WMF), made SVG.
//!
//! Such a file is a list of the calls that drew it: take this pen, draw that polygon, write these words. The two
//! formats say the same things in other words (`emf.rs`, `wmf.rs`), and both draw on one canvas (`canvas.rs`), which
//! writes SVG. The common calls are read: lines, curves, shapes, paths, words, pictures (`bitmap.rs`), clips to
//! rectangles or paths. Those left out are told, since the picture can then lack something.
//!
//! The newer calls of EMF+ are not read. A file that has them has the old ones too, most often, for older programs.

mod bitmap;
mod canvas;
mod emf;
mod wmf;

/// A picture of Windows as an SVG.
#[derive(Debug, Clone)]
pub(crate) struct Drawn {
    /// The SVG.
    pub svg: String,
    /// Its size in points.
    pub size: (f64, f64),
    /// Whether something in the file was not drawn.
    pub incomplete: bool,
}

/// Whether a file is a picture of Windows, by the ending of its name.
pub(crate) fn is_metafile(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, ending)| ["emf", "wmf"].contains(&ending.to_ascii_lowercase().as_str()))
}

/// Bytes as the letters an SVG holds a picture with (base64).
pub(crate) fn encoded(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A picture of Windows as an SVG; why it cannot be one otherwise.
pub(crate) fn svg(bytes: &[u8]) -> Result<Drawn, &'static str> {
    let canvas = if emf::is_emf(bytes) { emf::read(bytes) } else { wmf::read(bytes) };
    let canvas = canvas.ok_or("it is damaged, or is no picture of Windows")?;
    if canvas.is_empty() {
        return Err("nothing decker can draw is in it");
    }
    Ok(Drawn { incomplete: canvas.incomplete, size: canvas.size, svg: canvas.finish() })
}

/// The bytes of a file, read number by number. Past the end there is nothing: a damaged file gives no picture, or the
/// first part of one.
#[derive(Debug, Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    /// The bytes from a place on.
    fn from(self, at: usize) -> Option<Bytes<'a>> {
        self.0.get(at..).map(Bytes)
    }

    /// A few bytes at a place.
    fn at<const COUNT: usize>(self, at: usize) -> Option<[u8; COUNT]> {
        self.0.get(at..at.checked_add(COUNT)?)?.try_into().ok()
    }

    /// The number of 16 bits at a place.
    fn u16(self, at: usize) -> Option<u16> {
        self.at(at).map(u16::from_le_bytes)
    }

    /// The number of 16 bits with a sign at a place.
    fn i16(self, at: usize) -> Option<i16> {
        self.at(at).map(i16::from_le_bytes)
    }

    /// The number of 32 bits at a place.
    fn u32(self, at: usize) -> Option<u32> {
        self.at(at).map(u32::from_le_bytes)
    }

    /// The number of 32 bits with a sign at a place.
    fn i32(self, at: usize) -> Option<i32> {
        self.at(at).map(i32::from_le_bytes)
    }

    /// A length or a place in the file, of 32 bits.
    fn size(self, at: usize) -> Option<usize> {
        self.u32(at).and_then(|size| usize::try_from(size).ok())
    }

    /// The number with a fraction at a place.
    fn f32(self, at: usize) -> Option<f64> {
        self.at(at).map(f32::from_le_bytes).filter(|number| number.is_finite()).map(f64::from)
    }
}

#[cfg(test)]
mod tests;
