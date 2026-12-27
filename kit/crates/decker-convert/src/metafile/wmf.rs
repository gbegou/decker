//! The calls of a WMF picture ([MS-WMF]), the older format: numbers of 16 bits, the last argument of a call first.
//! The places in a record are counted from its first argument.

use super::bitmap::{share_of_ones, Bitmap};
use super::canvas::{Arc, Brush, Canvas, Clip, Font, Pen, Point, Tool};
use super::emf::{color, filled, from_the_bottom, COPY};
use super::Bytes;

/// The number a file with its size starts with.
const PLACEABLE: u32 = 0x9AC6_CDD7;

/// The longest side of a picture that does not say its size, in points.
const USUAL: f64 = 288.0;

/// The kind of the record that says the corner of the window of the picture.
const WINDOW_CORNER: u16 = 0x020B;
/// The kind of the one that says its size.
const WINDOW_SIZE: u16 = 0x020C;

/// Draws a WMF; `None` when it is none, or does not say its window.
pub(super) fn read(bytes: &[u8]) -> Option<Canvas> {
    let whole = Bytes(bytes);
    let placed = whole.u32(0) == Some(PLACEABLE);
    let head = if placed { whole.from(22)? } else { whole };
    if !matches!(head.u16(0)?, 1 | 2) || head.u16(2)? != 9 {
        return None;
    }
    let records = Records { bytes: head.from(18)? };
    let window = |kind: u16| records.clone().find(|(own, _)| *own == kind).and_then(|(_, record)| turned(record, 0));
    let corner = window(WINDOW_CORNER).unwrap_or((0.0, 0.0));
    let size = window(WINDOW_SIZE).filter(|size| size.0 != 0.0 && size.1 != 0.0);
    let own = || -> Option<[f64; 5]> {
        let side = |at: usize| whole.i16(at).map(f64::from);
        let (left, top, right, bottom) = (side(6)?, side(8)?, side(10)?, side(12)?);
        let inch = f64::from(whole.u16(14).filter(|inch| *inch > 0)?);
        (placed && left != right && top != bottom).then_some([left, top, right - left, bottom - top, inch])
    };
    let (window, points) = match (own(), size) {
        (Some([left, top, width, height, inch]), _) => {
            (((left, top), (width, height)), (width.abs() / inch * 72.0, height.abs() / inch * 72.0))
        }
        (None, Some(size)) => {
            let scale = USUAL / size.0.abs().max(size.1.abs());
            ((corner, size), (size.0.abs() * scale, size.1.abs() * scale))
        }
        (None, None) => return None,
    };
    // A unit of the SVG is a pixel of a screen.
    let room = (points.0 / 0.75, points.1 / 0.75);
    let mut canvas = Canvas::new([0.0, 0.0, room.0, room.1], points)?;
    canvas.state.window = window;
    canvas.state.view = ((0.0, 0.0), room);
    canvas.state.mode = 8;
    let mut player = Player { canvas, tools: Vec::new() };
    for (kind, record) in records {
        // A record too short for its kind is left out.
        if player.play(kind, record).is_none() {
            player.canvas.incomplete = true;
        }
    }
    player.canvas.incomplete |= player.canvas.pixels_left == 0;
    Some(player.canvas)
}

/// The records of a file: the kind of each and its arguments.
#[derive(Clone)]
struct Records<'a> {
    /// What is left of them.
    bytes: Bytes<'a>,
}

impl<'a> Iterator for Records<'a> {
    type Item = (u16, Bytes<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let size = self.bytes.size(0)?.checked_mul(2).filter(|size| *size >= 6)?;
        let kind = self.bytes.u16(4).filter(|kind| *kind != 0)?;
        let record = self.bytes.0.get(6..size.min(self.bytes.0.len()))?;
        self.bytes = Bytes(self.bytes.0.get(size..).unwrap_or_default());
        Some((kind, Bytes(record)))
    }
}

/// A number of 16 bits.
fn side(record: Bytes<'_>, at: usize) -> Option<f64> {
    record.i16(at).map(f64::from)
}

/// A place, whose height comes first.
fn turned(record: Bytes<'_>, at: usize) -> Option<Point> {
    Some((side(record, at + 2)?, side(record, at)?))
}

/// Two corners, the second first.
fn rectangle(record: Bytes<'_>, at: usize) -> Option<[f64; 4]> {
    let ((right, bottom), (left, top)) = (turned(record, at)?, turned(record, at + 4)?);
    Some([left, top, right, bottom])
}

/// Places, one after the other.
fn points(record: Bytes<'_>, at: usize, count: usize) -> Option<Vec<Point>> {
    (0..count).map(|rank| Some((side(record, at + rank * 4)?, side(record, at + rank * 4 + 2)?))).collect()
}

/// A bitmap, its colors and its pixels, one after the other. `left` is as in [`Bitmap::read`].
fn bitmap(bytes: Bytes<'_>, left: &mut usize) -> Option<Bitmap> {
    let size = bytes.size(0)?;
    let (depth, packing, used) =
        if size == 12 { (bytes.u16(10)?, 0, 0) } else { (bytes.u16(14)?, bytes.u32(16)?, bytes.size(32)?) };
    let colors = match depth {
        1 | 4 | 8 if used == 0 => 1 << depth,
        _ => used.min(256),
    };
    let masks = if packing == 3 && size == 40 { 12 } else { 0 };
    let after = size.checked_add(masks + colors * if size == 12 { 3 } else { 4 })?;
    Bitmap::read(bytes, bytes.from(after)?, left)
}

/// Words of a byte a letter, by their set of characters: those of western Europe, and the signs of a font of signs.
/// Other letters than those without accents are lost in the other sets, which is told.
pub(super) fn letters(bytes: &[u8], charset: u8, incomplete: &mut bool) -> String {
    /// What the bytes 0x80 to 0x9F are in Windows for western Europe.
    const OF_WINDOWS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    const OF_SIGNS: u8 = 2;
    let letter = |byte: u8| match byte {
        0x80..=0x9F if charset != OF_SIGNS => OF_WINDOWS.chars().nth(usize::from(byte) - 0x80).unwrap_or(' '),
        _ => char::from(byte),
    };
    if charset > OF_SIGNS && charset != 77 && charset != 255 && bytes.iter().any(|byte| *byte > 0x7F) {
        *incomplete = true;
        return bytes.iter().map(|byte| if *byte > 0x7F { '\u{FFFD}' } else { char::from(*byte) }).collect();
    }
    bytes.iter().map(|byte| letter(*byte)).collect()
}

/// What plays the calls of a WMF.
struct Player {
    /// What they draw on.
    canvas: Canvas,
    /// What they made. A new tool takes the first free place, which is its number.
    tools: Vec<Option<Tool>>,
}

impl Player {
    /// Keeps a tool.
    fn keep(&mut self, tool: Tool) {
        match self.tools.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some(tool),
            None => self.tools.push(Some(tool)),
        }
    }

    /// Plays a record; `None` when it is damaged.
    #[allow(clippy::too_many_lines)] // One line or two a call: a table reads better in one piece.
    fn play(&mut self, kind: u16, record: Bytes<'_>) -> Option<()> {
        let canvas = &mut self.canvas;
        match kind {
            0x001E => canvas.save(),
            0x0127 => canvas.restore(i32::from(record.i16(0)?)),
            0x0102 => canvas.state.opaque = record.u16(0)? == 2,
            0x0104 => canvas.state.draws = record.u16(0)? != 11,
            0x0106 => canvas.state.holes = record.u16(0)? != 2,
            0x012E => canvas.state.align = u32::from(record.u16(0)?),
            0x0201 => canvas.state.paper = color(record, 0)?,
            0x0209 => canvas.state.ink = color(record, 0)?,
            WINDOW_CORNER => canvas.state.window.0 = turned(record, 0)?,
            WINDOW_SIZE => canvas.state.window.1 = turned(record, 0)?,
            0x020F => {
                let ((x, y), (across, down)) = (canvas.state.window.0, turned(record, 0)?);
                canvas.state.window.0 = (x + across, y + down);
            }
            0x0410 => {
                let share = |at: usize| Some(side(record, at + 2)? / side(record, at)?);
                let ((down, across), (width, height)) = ((share(0)?, share(4)?), canvas.state.window.1);
                if across.is_finite() && down.is_finite() {
                    canvas.state.window.1 = (width * across, height * down);
                }
            }
            0x0213 => canvas.go_on(&[turned(record, 0)?], false),
            0x0214 => canvas.go(turned(record, 0)?),
            0x0415 => canvas.clip_to(&[rectangle(record, 0)?], Clip::Without, false),
            0x0416 => canvas.clip_to(&[rectangle(record, 0)?], Clip::Both, false),
            0x0418 => canvas.ellipse(rectangle(record, 0)?),
            0x041B => canvas.rectangle(rectangle(record, 0)?, (0.0, 0.0)),
            0x061C => canvas.rectangle(rectangle(record, 4)?, turned(record, 0)?),
            0x0817 | 0x081A | 0x0830 => {
                let how = match kind {
                    0x0817 => Arc::Open,
                    0x081A => Arc::Pie,
                    _ => Arc::Chord,
                };
                canvas.arc(rectangle(record, 8)?, turned(record, 4)?, turned(record, 0)?, how);
            }
            0x061D => {
                let ((width, height), (x, y)) = (turned(record, 4)?, turned(record, 8)?);
                filled(canvas, [x, y, width, height], record.u32(0)?)?;
            }
            0x041F => {
                let (x, y) = turned(record, 4)?;
                canvas.block([x, y, x + 1.0, y + 1.0], color(record, 0)?);
            }
            0x0324 | 0x0325 => {
                canvas.polygons(&[points(record, 2, usize::from(record.u16(0)?))?], kind == 0x0324);
            }
            0x0538 => {
                let count = usize::from(record.u16(0)?);
                let mut at = 2 + count * 2;
                let mut each = Vec::new();
                for rank in 0..count {
                    let length = usize::from(record.u16(2 + rank * 2)?);
                    each.push(points(record, at, length)?);
                    at += length * 4;
                }
                canvas.polygons(&each, true);
            }
            0x0521 => {
                let count = usize::from(record.u16(0)?);
                let text = letters(record.0.get(2..2 + count)?, canvas.state.font.charset, &mut canvas.incomplete);
                canvas.words(turned(record, 2 + count.next_multiple_of(2))?, &text, &[]);
            }
            0x0A32 => self.words(record)?,
            0x0940 | 0x0B41 | 0x0F43 | 0x0D33 => self.bitmap(kind, record)?,
            0x012D => {
                let tool = self.tools.get(usize::from(record.u16(0)?)).cloned().flatten().unwrap_or(Tool::Other);
                self.canvas.take(&tool);
            }
            0x01F0 => {
                if let Some(place) = self.tools.get_mut(usize::from(record.u16(0)?)) {
                    *place = None;
                }
            }
            0x02FA => {
                let pen = Pen::new(u32::from(record.u16(0)? & 0xFF), side(record, 2)?, color(record, 6)?);
                self.keep(Tool::Pen(pen));
            }
            0x02FC => {
                let brush = Brush::new(u32::from(record.u16(0)?), color(record, 2)?, u32::from(record.u16(6)?));
                self.keep(Tool::Brush(brush));
            }
            0x0142 => {
                const OF_TWO_COLORS: u16 = 1;
                let own = record.from(4)?;
                // A pattern of two colors takes those of words, unless it asks for its own.
                let brush = if record.u16(0)? == 3 && own.u16(14)? == OF_TWO_COLORS {
                    // Two colors after a header of 40 bytes.
                    let ones = own.from(48).and_then(|bits| share_of_ones(own, bits));
                    Brush::Mixed(ones.unwrap_or(0.5))
                } else {
                    Brush::Color(bitmap(own, &mut canvas.pixels_left).map_or([128; 3], |picture| picture.mean()))
                };
                self.keep(Tool::Brush(brush));
            }
            0x01F9 => self.keep(Tool::Brush(Brush::Mixed(0.5))),
            0x02FB => {
                let font = font(record)?;
                self.keep(Tool::Font(font));
            }
            // Palettes and regions hold a place among the tools.
            0x00F7 | 0x06FF => self.keep(Tool::Other),
            0x012C => {
                if record.u16(0)? == 0 {
                    canvas.unclip();
                } else {
                    canvas.incomplete = true;
                }
            }
            // The way units are counted is that of the window; what is said to a printer, and of palettes.
            0x0103 | 0x0105 | 0x0107 | 0x0108 | 0x020A | 0x020D | 0x020E | 0x0211 | 0x0412 | 0x0626 | 0x0234
            | 0x0035 | 0x0037 | 0x0139 | 0x0436 | 0x0149 | 0x0231 => {}
            _ => canvas.incomplete = true,
        }
        Some(())
    }

    /// A bitmap laid on a rectangle.
    fn bitmap(&mut self, kind: u16, record: Bytes<'_>) -> Option<()> {
        // Where the sizes start, whether the bitmap is stretched, and where it is.
        let (at, stretched, own) = match kind {
            0x0B41 => (4, true, 20),
            0x0F43 => (6, true, 22),
            0x0940 => (4, false, 16),
            _ => (6, false, 18),
        };
        let mix = if kind == 0x0D33 { COPY } else { record.u32(0)? };
        let short = |at: usize| record.i16(at).map(i32::from);
        let (part, to) = if stretched {
            ([short(at + 6)?, short(at + 4)?, short(at + 2)?, short(at)?], at + 8)
        } else {
            ([short(at + 2)?, short(at)?, short(at + 6)?, short(at + 4)?], at + 4)
        };
        let Some(picture) = record.from(own).filter(|bytes| bytes.0.len() > 12) else {
            // Without a bitmap, a number that says nothing is before the size.
            let to = if stretched { to } else { to + 2 };
            let ((width, height), (x, y)) = (turned(record, to)?, turned(record, to + 4)?);
            return filled(&mut self.canvas, [x, y, width, height], mix);
        };
        let ((width, height), (x, y)) = (turned(record, to)?, turned(record, to + 4)?);
        let picture = bitmap(picture, &mut self.canvas.pixels_left)?;
        let picture =
            if kind == 0x0F43 || kind == 0x0D33 { from_the_bottom(&picture, part) } else { picture.part(part) };
        self.canvas.bitmap(picture?, [x, y, width, height], mix);
        Some(())
    }

    /// Words, with the rectangle behind them.
    fn words(&mut self, record: Bytes<'_>) -> Option<()> {
        const OPAQUE: u16 = 2;
        const CLIPPED: u16 = 4;
        let (at, count, options) = (turned(record, 0)?, usize::from(record.u16(4)?), record.u16(6)?);
        let mut start = 8;
        if options & (OPAQUE | CLIPPED) != 0 {
            let frame = [side(record, 8)?, side(record, 10)?, side(record, 12)?, side(record, 14)?];
            if options & OPAQUE != 0 {
                let paper = self.canvas.state.paper;
                self.canvas.block(frame, paper);
            }
            start = 16;
        }
        let charset = self.canvas.state.font.charset;
        let text = letters(record.0.get(start..start + count)?, charset, &mut self.canvas.incomplete);
        let widths = start + count.next_multiple_of(2);
        let steps: Option<Vec<f64>> = (0..count).map(|rank| side(record, widths + rank * 2)).collect();
        self.canvas.words(at, &text, &steps.unwrap_or_default());
        Some(())
    }
}

/// A font.
fn font(record: Bytes<'_>) -> Option<Font> {
    let name = record.0.get(18..)?.split(|byte| *byte == 0).next().unwrap_or_default();
    let name: String = name.iter().take(32).copied().map(char::from).collect();
    let [slanted, underlined, struck, charset] = record.at(10)?;
    Some(Font {
        name: if name.is_empty() { Font::default().name } else { name },
        height: side(record, 0)?,
        angle: side(record, 4)?,
        weight: u32::from(record.u16(8)?),
        slanted: slanted != 0,
        underlined: underlined != 0,
        struck: struck != 0,
        charset,
    })
}
