//! The pictures in pixels inside a picture of Windows (device-independent bitmaps), made PNG.

use super::Bytes;

/// The most pixels of one picture: what a damaged file says is not believed.
const MOST: usize = 16 << 20;

/// A picture in pixels: red, green, blue and how much each is seen.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Bitmap {
    /// How many pixels it is wide.
    pub width: usize,
    /// How many it is high.
    pub height: usize,
    /// Four bytes a pixel, from the top left.
    pub pixels: Vec<u8>,
}

/// How the pixels of a bitmap are written, from its header.
struct Head {
    /// Pixels across.
    width: usize,
    /// Pixels down.
    height: usize,
    /// Whether its first line is the top one.
    from_the_top: bool,
    /// Bits of a pixel.
    depth: u16,
    /// Whether, and how, its lines are packed: 1 and 2 by runs, 3 with its own bits for each color.
    packing: u32,
    /// The bits of red, green and blue in a pixel, when it says them.
    masks: Option<[u32; 3]>,
    /// The colors a pixel names by their ranks.
    palette: Vec<[u8; 4]>,
}

impl Head {
    /// Reads a header, and the colors after it.
    fn read(header: Bytes<'_>) -> Option<Head> {
        let size = header.size(0)?;
        // The header of the first versions has numbers of 16 bits, and colors of three bytes.
        let old = size == 12;
        let (width, height, depth, packing) = if old {
            (i32::from(header.i16(4)?), i32::from(header.i16(6)?), header.u16(10)?, 0)
        } else {
            (header.i32(4)?, header.i32(8)?, header.u16(14)?, header.u32(16)?)
        };
        let from_the_top = height < 0;
        let width = usize::try_from(width).ok().filter(|width| *width > 0)?;
        let height = usize::try_from(height.checked_abs()?).ok().filter(|height| *height > 0)?;
        width.checked_mul(height).filter(|count| *count <= MOST)?;
        let used = if old { 0 } else { header.size(32)? };
        let masks = if packing == 3 { Some([header.u32(40)?, header.u32(44)?, header.u32(48)?]) } else { None };
        let colors_at = size + if packing == 3 && size == 40 { 12 } else { 0 };
        let most = if matches!(depth, 1 | 4 | 8) { 1_usize << depth } else { 0 };
        let count = if used == 0 { most } else { used.min(most) };
        let step = if old { 3 } else { 4 };
        let color = |rank: usize| -> Option<[u8; 4]> {
            let [blue, green, red] = header.at(colors_at + rank * step)?;
            Some([red, green, blue, 255])
        };
        let palette = (0..count).map_while(color).collect();
        Some(Head { width, height, from_the_top, depth, packing, masks, palette })
    }

    /// The color of a rank.
    fn known(&self, rank: usize) -> [u8; 4] {
        self.palette.get(rank).copied().unwrap_or([0, 0, 0, 255])
    }

    /// The pixel at a place of a line that starts at `at` and is not packed; its fourth byte is as the file has it.
    fn pixel(&self, bits: Bytes<'_>, at: usize, column: usize) -> Option<[u8; 4]> {
        Some(match self.depth {
            1 | 4 | 8 => {
                let per_byte = 8 / usize::from(self.depth);
                let byte = *bits.0.get(at + column / per_byte)?;
                let shift = usize::from(self.depth) * (per_byte - 1 - column % per_byte);
                self.known(usize::from(byte >> shift) & ((1 << self.depth) - 1))
            }
            16 => {
                let word = u32::from(bits.u16(at + column * 2)?);
                let [red, green, blue] = self.masks.unwrap_or([0x7C00, 0x03E0, 0x001F]);
                [part(word, red), part(word, green), part(word, blue), 255]
            }
            24 => {
                let [blue, green, red] = bits.at(at + column * 3)?;
                [red, green, blue, 255]
            }
            32 => {
                let [blue, green, red, clear] = bits.at(at + column * 4)?;
                let word = bits.u32(at + column * 4)?;
                let [red, green, blue] =
                    self.masks.map_or([red, green, blue], |masks| masks.map(|mask| part(word, mask)));
                [red, green, blue, clear]
            }
            _ => return None,
        })
    }
}

impl Bitmap {
    /// A bitmap from its header, with its colors after it, and its pixels. `left` is how many pixels may still be read in
    /// the file: `None` when it has more, and `left` is 0 then.
    pub fn read(header: Bytes<'_>, bits: Bytes<'_>, left: &mut usize) -> Option<Bitmap> {
        let head = Head::read(header)?;
        let (width, height) = (head.width, head.height);
        // Two bytes say a run of 255 pixels at most: one that has fewer bytes than its size asks for is damaged.
        if matches!(head.packing, 1 | 2) && width * height > bits.0.len().saturating_mul(255) {
            return None;
        }
        let after = left.checked_sub(width * height);
        *left = after.unwrap_or(0);
        after?;
        let row = (width * usize::from(head.depth)).div_ceil(32) * 4;
        let indices = match head.packing {
            1 | 2 => Some(unpacked(bits.0, width, height, head.packing == 2)),
            0 | 3 => None,
            _ => return None,
        };
        let mut pixels = Vec::with_capacity(width * height * 4);
        for line in 0..height {
            let line = if head.from_the_top { line } else { height - 1 - line };
            for column in 0..width {
                pixels.extend(match &indices {
                    Some(indices) => head.known(usize::from(indices[line * width + column])),
                    None => head.pixel(bits, line * row, column)?,
                });
            }
        }
        // The fourth byte says how much a pixel is seen only in the files that use it.
        if pixels.iter().skip(3).step_by(4).all(|clear| *clear == 0) {
            pixels.iter_mut().skip(3).step_by(4).for_each(|clear| *clear = 255);
        }
        Some(Bitmap { width, height, pixels })
    }

    /// The part of it in a rectangle: left, top, width, height.
    pub fn part(&self, [left, top, width, height]: [i32; 4]) -> Option<Bitmap> {
        let [left, top, width, height] = [left, top, width, height].map(|side| usize::try_from(side).ok());
        let (left, top) = (left?.min(self.width), top?.min(self.height));
        let (width, height) = (width?.min(self.width - left), height?.min(self.height - top));
        if (width, height) == (self.width, self.height) {
            return Some(self.clone());
        }
        if width == 0 || height == 0 {
            return None;
        }
        let rows = self.pixels.chunks_exact(self.width * 4).skip(top).take(height);
        let pixels = rows.flat_map(|row| row[left * 4..(left + width) * 4].iter().copied()).collect();
        Some(Bitmap { width, height, pixels })
    }

    /// The picture seen only where a mask of its size is black, as programs cut pictures out: the mask is drawn first,
    /// its white leaving what is below. A mask of another size changes nothing.
    pub fn cut_out(&mut self, mask: &Bitmap) {
        if (mask.width, mask.height) != (self.width, self.height) {
            return;
        }
        for (pixel, mask) in self.pixels.as_chunks_mut::<4>().0.iter_mut().zip(mask.pixels.as_chunks::<4>().0) {
            pixel[3] = if mask[0] > 127 { 0 } else { 255 };
        }
    }

    /// The picture with its white left out.
    pub fn without_white(&mut self) {
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            if pixel[..3] == [255; 3] {
                pixel[3] = 0;
            }
        }
    }

    /// Its mean color.
    pub fn mean(&self) -> [u8; 3] {
        let count = (self.pixels.len() / 4).max(1) as u64;
        let sum = self.pixels.as_chunks::<4>().0.iter().fold([0_u64; 3], |[red, green, blue], pixel| {
            [red + u64::from(pixel[0]), green + u64::from(pixel[1]), blue + u64::from(pixel[2])]
        });
        sum.map(|sum| u8::try_from(sum / count).unwrap_or(255))
    }

    /// The file of the picture, a PNG.
    pub fn png(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let (width, height) = (u32::try_from(self.width).ok()?, u32::try_from(self.height).ok()?);
        let opaque = self.pixels.iter().skip(3).step_by(4).all(|clear| *clear == 255);
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(if opaque { png::ColorType::Rgb } else { png::ColorType::Rgba });
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        if opaque {
            let plain: Vec<u8> =
                self.pixels.as_chunks::<4>().0.iter().flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
            writer.write_image_data(&plain).ok()?;
        } else {
            writer.write_image_data(&self.pixels).ok()?;
        }
        writer.finish().ok()?;
        Some(out)
    }
}

/// How much of a picture of two colors has the second one, from 0 to 1, from its header and its pixels. Its colors are
/// not read: such a picture often has none, and takes those of words.
pub(super) fn share_of_ones(header: Bytes<'_>, bits: Bytes<'_>) -> Option<f64> {
    let (width, height) = if header.size(0)? == 12 {
        (header.u16(4)?, header.u16(6)?)
    } else {
        (u16::try_from(header.i32(4)?).ok()?, u16::try_from(header.i32(8)?.unsigned_abs()).ok()?)
    };
    let row = usize::from(width).div_ceil(32) * 4;
    let mut ones = 0_u32;
    for line in 0..usize::from(height) {
        for column in 0..usize::from(width) {
            let byte = *bits.0.get(line * row + column / 8)?;
            ones += u32::from(byte >> (7 - column % 8) & 1);
        }
    }
    let all = f64::from(width) * f64::from(height);
    (all > 0.0).then(|| f64::from(ones) / all)
}

/// The part of a pixel a mask picks, from 0 to 255.
fn part(word: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let most = u64::from(mask >> shift);
    let value = u64::from((word & mask) >> shift);
    u8::try_from(value * 255 / most.max(1)).unwrap_or(255)
}

/// The ranks of the colors of a picture packed by runs (`BI_RLE8`, `BI_RLE4` when `half`), from the bottom line.
fn unpacked(bytes: &[u8], width: usize, height: usize, half: bool) -> Vec<u8> {
    let mut out = vec![0; width * height];
    let (mut x, mut y, mut at) = (0_usize, 0_usize, 0_usize);
    let mut put = |x: usize, y: usize, value: u8| {
        if x < width && y < height {
            out[y * width + x] = value;
        }
    };
    let digit = |byte: u8, rank: usize| match (half, rank % 2) {
        (false, _) => byte,
        (true, 0) => byte >> 4,
        (true, _) => byte & 15,
    };
    while let (Some(count), Some(value)) = (bytes.get(at), bytes.get(at + 1)) {
        at += 2;
        match (*count, *value) {
            (0, 0) => (x, y) = (0, y + 1),
            (0, 1) => break,
            (0, 2) => {
                let (Some(right), Some(up)) = (bytes.get(at), bytes.get(at + 1)) else { break };
                (x, y, at) = (x + usize::from(*right), y + usize::from(*up), at + 2);
            }
            (0, count) => {
                let count = usize::from(count);
                let length = if half { count.div_ceil(2) } else { count };
                let Some(plain) = bytes.get(at..at + length) else { break };
                for rank in 0..count {
                    put(x, y, digit(plain[if half { rank / 2 } else { rank }], rank));
                    x += 1;
                }
                at += length + length % 2;
            }
            (count, value) => {
                for rank in 0..usize::from(count) {
                    put(x, y, digit(value, rank));
                    x += 1;
                }
            }
        }
        if y >= height {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header of 40 bytes for a picture of a size and a depth, and its colors.
    fn header(width: i32, height: i32, depth: u16, packing: u32, colors: &[[u8; 4]]) -> Vec<u8> {
        let mut out = 40_u32.to_le_bytes().to_vec();
        out.extend(width.to_le_bytes());
        out.extend(height.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(depth.to_le_bytes());
        out.extend(packing.to_le_bytes());
        out.resize(40, 0);
        out.extend(colors.concat());
        out
    }

    #[test]
    fn a_picture_starts_at_its_bottom_line() {
        // Two lines of a pixel: blue below, red above.
        let head = header(1, 2, 24, 0, &[]);
        let picture = Bitmap::read(Bytes(&head), Bytes(&[255, 0, 0, 0, 0, 0, 255, 0]), &mut 1000).expect("read");
        assert_eq!(picture.pixels, [255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(picture.png().is_some_and(|png| png.starts_with(b"\x89PNG")));
        assert_eq!(picture.part([0, 1, 1, 1]).map(|part| part.pixels), Some(vec![0, 0, 255, 255]));
    }

    #[test]
    fn a_picture_with_a_table_of_colors_may_be_packed_by_runs() {
        let head = header(4, 1, 8, 1, &[[0, 0, 0, 0], [0, 0, 255, 0]]);
        // Three pixels of the color 1, then one of the color 0.
        let picture = Bitmap::read(Bytes(&head), Bytes(&[3, 1, 1, 0, 0, 1]), &mut 1000).expect("read");
        let reds: Vec<u8> = picture.pixels.iter().step_by(4).copied().collect();
        assert_eq!(reds, [255, 255, 255, 0]);
        let huge = header(i32::MAX, i32::MAX, 8, 0, &[]);
        assert_eq!(Bitmap::read(Bytes(&huge), Bytes(&[]), &mut 1000), None);
    }

    #[test]
    fn a_file_of_too_many_pixels_is_read_no_further() {
        // Packed, a few bytes make a million of them.
        let packed = [0, 1].repeat(4_000);
        let head = header(1000, 1000, 8, 1, &[[0; 4], [255; 4]]);
        let mut left = 2_500_000;
        let mut read = || Bitmap::read(Bytes(&head), Bytes(&packed), &mut left).is_some();
        assert_eq!([read(), read(), read(), read()], [true, true, false, false]);
        assert_eq!(left, 0);
        assert_eq!(Bitmap::read(Bytes(&head), Bytes(&packed[..100]), &mut 2_500_000), None, "so few bytes");
    }

    #[test]
    fn a_mask_cuts_a_picture_out() {
        let mut picture = Bitmap { width: 2, height: 1, pixels: vec![9; 8] };
        picture.cut_out(&Bitmap { width: 2, height: 1, pixels: vec![255, 255, 255, 255, 0, 0, 0, 255] });
        assert_eq!((picture.pixels[3], picture.pixels[7]), (0, 255));
    }
}
