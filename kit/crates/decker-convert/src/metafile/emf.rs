//! The calls of an EMF picture ([MS-EMF]). The places in a record are counted from its start.

use super::bitmap::{share_of_ones, Bitmap};
use super::canvas::{Arc, Brush, Canvas, Clip, Font, Pen, Point, Tool, Turn};
use super::Bytes;

/// Points in a hundredth of a millimeter.
const POINTS: f64 = 72.0 / 2540.0;

/// What fills a rectangle with the brush, with black, with white.
pub(super) const PATTERN: u32 = 0x00F0_0021;
/// What fills a rectangle with black.
pub(super) const BLACKNESS: u32 = 0x0000_0042;
/// What fills a rectangle with white.
pub(super) const WHITENESS: u32 = 0x00FF_0062;
/// What draws a bitmap as it is.
pub(super) const COPY: u32 = 0x00CC_0020;

/// Whether a file is an EMF.
pub(super) fn is_emf(bytes: &[u8]) -> bool {
    Bytes(bytes).u32(0) == Some(1) && Bytes(bytes).at(40) == Some(*b" EMF")
}

/// Draws an EMF; `None` when its first record is damaged.
pub(super) fn read(bytes: &[u8]) -> Option<Canvas> {
    let head = Bytes(bytes);
    let frame = rectangle(head, 24)?;
    let (pixels, millimeters) = (point(head, 72)?, point(head, 80)?);
    let per_millimeter = (pixels.0 / millimeters.0, pixels.1 / millimeters.1);
    let sound = |scale: f64| scale.is_finite() && scale > 0.0;
    if !sound(per_millimeter.0) || !sound(per_millimeter.1) {
        return None;
    }
    let [left, top, right, bottom] = frame;
    let (wide, high) = (right - left, bottom - top);
    let (across, down) = (per_millimeter.0 / 100.0, per_millimeter.1 / 100.0);
    let mut canvas =
        Canvas::new([left * across, top * down, wide * across, high * down], (wide * POINTS, high * POINTS))?;
    canvas.per_millimeter = per_millimeter.0;
    // A window that is not said is a pixel laid on a pixel.
    canvas.state.window = ((0.0, 0.0), (1.0, 1.0));
    canvas.state.view = canvas.state.window;
    let mut player = Player { canvas, tools: Vec::new() };
    let mut at = 0;
    while let (Some(kind), Some(size)) = (head.u32(at), head.size(at + 4)) {
        const LAST: u32 = 14;
        let Some(record) = at.checked_add(size).and_then(|end| bytes.get(at..end)).filter(|_| size >= 8) else {
            player.canvas.incomplete = true;
            break;
        };
        if kind == LAST {
            break;
        }
        // A record too short for its kind is left out.
        if player.play(kind, Bytes(record)).is_none() {
            player.canvas.incomplete = true;
        }
        at += size;
    }
    player.canvas.incomplete |= player.canvas.pixels_left == 0;
    Some(player.canvas)
}

/// A place of two numbers of 32 bits.
fn point(record: Bytes<'_>, at: usize) -> Option<Point> {
    Some((f64::from(record.i32(at)?), f64::from(record.i32(at + 4)?)))
}

/// Two corners.
fn rectangle(record: Bytes<'_>, at: usize) -> Option<[f64; 4]> {
    let ((left, top), (right, bottom)) = (point(record, at)?, point(record, at + 8)?);
    Some([left, top, right, bottom])
}

/// A color.
pub(super) fn color(record: Bytes<'_>, at: usize) -> Option<[u8; 3]> {
    record.at(at)
}

/// Places of numbers of 16 or 32 bits, one after the other.
fn points(record: Bytes<'_>, at: usize, count: usize, short: bool) -> Option<Vec<Point>> {
    let step = if short { 4 } else { 8 };
    // Read only as many as there are bytes for.
    record.0.get(at..at.checked_add(count.checked_mul(step)?)?)?;
    let place = |rank: usize| {
        let at = at + rank * step;
        if short {
            Some((f64::from(record.i16(at)?), f64::from(record.i16(at + 2)?)))
        } else {
            point(record, at)
        }
    };
    (0..count).map(place).collect()
}

/// The rectangles of a region, from its header.
fn region(record: Bytes<'_>, at: usize) -> Option<Vec<[f64; 4]>> {
    let count = record.size(at + 8)?;
    record.0.get(at + 32..(at + 32).checked_add(count.checked_mul(16)?)?)?;
    (0..count).map(|rank| rectangle(record, at + 32 + rank * 16)).collect()
}

/// A turn of the world.
fn turn(record: Bytes<'_>, at: usize) -> Option<Turn> {
    let mut parts = [0.0; 6];
    for (rank, part) in parts.iter_mut().enumerate() {
        *part = record.f32(at + rank * 4)?;
    }
    Some(Turn(parts))
}

/// A bitmap whose header and pixels are at places the record gives; `None` for none. `left` is as in [`Bitmap::read`].
fn bitmap(record: Bytes<'_>, places: usize, left: &mut usize) -> Option<Bitmap> {
    let (header, bits) = (record.size(places)?, record.size(places + 8)?);
    if header == 0 || record.size(places + 4)? == 0 {
        return None;
    }
    Bitmap::read(record.from(header)?, record.from(bits)?, left)
}

/// What plays the calls of an EMF.
struct Player {
    /// What they draw on.
    canvas: Canvas,
    /// What they made, by its number.
    tools: Vec<Tool>,
}

impl Player {
    /// Keeps a tool under its number.
    fn keep(&mut self, record: Bytes<'_>, tool: Tool) -> Option<()> {
        let number = record.size(8).filter(|number| *number < 1 << 16)?;
        if self.tools.len() <= number {
            self.tools.resize(number + 1, Tool::Other);
        }
        self.tools[number] = tool;
        Some(())
    }

    /// Takes a tool by its number: one made, or one of those Windows always has.
    fn take(&mut self, number: u32) {
        const OF_WINDOWS: u32 = 0x8000_0000;
        let gray = |tone: u8| Tool::Brush(Brush::Color([tone; 3]));
        let tool = match number.checked_sub(OF_WINDOWS) {
            Some(0) => gray(255),
            Some(1) => gray(192),
            Some(2) => gray(128),
            Some(3) => gray(64),
            Some(4) => gray(0),
            Some(5) => Tool::Brush(Brush::None),
            Some(6) => Tool::Pen(Pen::new(0, 0.0, [255; 3])),
            Some(7) => Tool::Pen(Pen::new(0, 0.0, [0; 3])),
            Some(8) => Tool::Pen(Pen::new(5, 0.0, [0; 3])),
            Some(10..=17) => Tool::Font(Font::default()),
            Some(_) => Tool::Other,
            None => {
                usize::try_from(number).ok().and_then(|number| self.tools.get(number)).cloned().unwrap_or(Tool::Other)
            }
        };
        self.canvas.take(&tool);
    }

    /// Plays a record; `None` when it is damaged.
    #[allow(clippy::too_many_lines)] // One line or two a call: a table reads better in one piece.
    fn play(&mut self, kind: u32, record: Bytes<'_>) -> Option<()> {
        let canvas = &mut self.canvas;
        match kind {
            2 | 85 => canvas.bezier(&points(record, 28, record.size(24)?, kind == 85)?),
            3 | 86 => canvas.polygons(&[points(record, 28, record.size(24)?, kind == 86)?], true),
            4 | 87 => canvas.polygons(&[points(record, 28, record.size(24)?, kind == 87)?], false),
            5 | 88 => canvas.go_on(&points(record, 28, record.size(24)?, kind == 88)?, true),
            6 | 89 => canvas.go_on(&points(record, 28, record.size(24)?, kind == 89)?, false),
            7 | 8 | 90 | 91 => {
                let (count, total) = (record.size(24)?, record.size(28)?);
                let mut rest = points(record, 32_usize.checked_add(count.checked_mul(4)?)?, total, kind >= 90)?;
                let mut each = Vec::new();
                for rank in 0..count {
                    let length = record.size(32 + rank * 4)?.min(rest.len());
                    let after = rest.split_off(length);
                    each.push(std::mem::replace(&mut rest, after));
                }
                canvas.polygons(&each, matches!(kind, 8 | 91));
            }
            9 => canvas.state.window.1 = point(record, 8)?,
            10 => canvas.state.window.0 = point(record, 8)?,
            11 => canvas.state.view.1 = point(record, 8)?,
            12 => canvas.state.view.0 = point(record, 8)?,
            15 => {
                let (x, y) = point(record, 8)?;
                canvas.block([x, y, x + 1.0, y + 1.0], color(record, 16)?);
            }
            17 => canvas.state.mode = record.u32(8)?,
            18 => canvas.state.opaque = record.u32(8)? == 2,
            19 => canvas.state.holes = record.u32(8)? != 2,
            20 => canvas.state.draws = record.u32(8)? != 11,
            22 => canvas.state.align = record.u32(8)?,
            24 => canvas.state.ink = color(record, 8)?,
            25 => canvas.state.paper = color(record, 8)?,
            27 => canvas.go(point(record, 8)?),
            29 => canvas.clip_to(&[rectangle(record, 8)?], Clip::Without, false),
            30 => canvas.clip_to(&[rectangle(record, 8)?], Clip::Both, false),
            31 | 32 => {
                let share = |at: usize| Some(f64::from(record.i32(at)?) / f64::from(record.i32(at + 4)?));
                let (across, down) = (share(8)?, share(16)?);
                let size = if kind == 31 { &mut canvas.state.view.1 } else { &mut canvas.state.window.1 };
                if across.is_finite() && down.is_finite() {
                    *size = (size.0 * across, size.1 * down);
                }
            }
            33 => canvas.save(),
            34 => canvas.restore(record.i32(8)?),
            35 => canvas.state.world = turn(record, 8)?,
            36 => {
                let world = canvas.state.world;
                canvas.state.world = match record.u32(32)? {
                    1 => Turn::NONE,
                    2 => turn(record, 8)?.then(world),
                    3 => world.then(turn(record, 8)?),
                    _ => turn(record, 8)?,
                };
            }
            37 => self.take(record.u32(8)?),
            38 => {
                let pen = Pen::new(record.u32(12)? & 0xFF, f64::from(record.i32(16)?), color(record, 24)?);
                self.keep(record, Tool::Pen(pen))?;
            }
            39 => {
                let brush = Brush::new(record.u32(12)?, color(record, 16)?, record.u32(20)?);
                self.keep(record, Tool::Brush(brush))?;
            }
            40 => self.keep(record, Tool::Other)?,
            41 => {
                let ((x, y), radius) = (point(record, 8)?, f64::from(record.u32(16)?));
                let (start, sweep) = (-record.f32(20)?.to_radians(), -record.f32(24)?.to_radians());
                canvas.swept([x - radius, y - radius, x + radius, y + radius], start, sweep, Arc::GoesOn);
            }
            42 => canvas.ellipse(rectangle(record, 8)?),
            43 => canvas.rectangle(rectangle(record, 8)?, (0.0, 0.0)),
            44 => canvas.rectangle(rectangle(record, 8)?, point(record, 24)?),
            45 | 46 | 47 | 55 => {
                let how = match kind {
                    45 => Arc::Open,
                    46 => Arc::Chord,
                    47 => Arc::Pie,
                    _ => Arc::GoesOn,
                };
                canvas.arc(rectangle(record, 8)?, point(record, 24)?, point(record, 32)?, how);
            }
            54 => canvas.go_on(&[point(record, 8)?], false),
            56 | 92 => {
                let (count, short) = (record.size(24)?, kind == 92);
                let places = points(record, 28, count, short)?;
                let kinds = record.0.get(28 + count * if short { 4 } else { 8 }..)?.get(..count)?;
                let mut curve = Vec::new();
                for (place, kind) in places.into_iter().zip(kinds) {
                    match kind & 6 {
                        6 => canvas.go(place),
                        4 => {
                            curve.push(place);
                            if curve.len() == 3 {
                                canvas.go_on(&curve, true);
                                curve.clear();
                            }
                        }
                        _ => canvas.go_on(&[place], false),
                    }
                    if kind & 1 == 1 {
                        canvas.close();
                    }
                }
            }
            57 => canvas.state.clockwise = record.u32(8)? == 2,
            59 => canvas.begin(),
            60 => canvas.end(),
            61 => canvas.close(),
            62 => canvas.draw_made(true, false),
            63 => canvas.draw_made(true, true),
            64 => canvas.draw_made(false, true),
            67 => {
                let how = clip(record.u32(8)?, &mut canvas.incomplete);
                canvas.clip_to_made(how);
            }
            68 => canvas.path = None,
            70 => {
                // The newer calls, without the old ones beside them: what they draw is missing.
                const HEADER: u16 = 0x4001;
                let is_newer = record.at(12) == Some(*b"EMF+") && record.u16(16) == Some(HEADER);
                if is_newer && record.u16(18).is_some_and(|flags| flags & 1 == 0) {
                    canvas.incomplete = true;
                }
            }
            71 | 74 => {
                let each = region(record, if kind == 71 { 32 } else { 28 })?;
                if kind == 74 {
                    canvas.blocks(&each);
                } else {
                    let brush = canvas.state.brush;
                    self.take(record.u32(28)?);
                    self.canvas.blocks(&each);
                    self.canvas.state.brush = brush;
                }
            }
            75 => {
                if record.size(8)? == 0 {
                    canvas.unclip();
                } else {
                    let how = clip(record.u32(12)?, &mut canvas.incomplete);
                    canvas.clip_to(&region(record, 16)?, how, true);
                }
            }
            76 | 77 | 78 | 114 | 116 => self.stretched(kind, record)?,
            79 => {
                let picture = bitmap(record, 96, &mut canvas.pixels_left)?;
                let part = [record.i32(48)?, record.i32(52)?, record.i32(56)?, record.i32(60)?];
                let ((x, y), (right, right_y), (low, low_y)) =
                    (point(record, 24)?, point(record, 32)?, point(record, 40)?);
                let place = Turn([right - x, right_y - y, low - x, low_y - y, x, y]);
                canvas.bitmap_on(picture.part(part)?, place, COPY);
            }
            80 | 81 => {
                let ((x, y), size) = (point(record, 24)?, point(record, 40)?);
                let (mix, (width, height)) =
                    if kind == 81 { (record.u32(68)?, point(record, 72)?) } else { (COPY, size) };
                let frame = [x, y, width, height];
                match bitmap(record, 48, &mut canvas.pixels_left) {
                    Some(picture) => {
                        let part = [record.i32(32)?, record.i32(36)?, record.i32(40)?, record.i32(44)?];
                        canvas.bitmap(from_the_bottom(&picture, part)?, frame, mix);
                    }
                    None => filled(canvas, frame, mix)?,
                }
            }
            82 => {
                let font = font(record)?;
                self.keep(record, Tool::Font(font))?;
            }
            83 | 84 => self.words(record, kind == 84)?,
            93 | 94 => {
                let brush = if kind == 93 {
                    let ones = share_of_ones(record.from(record.size(16)?)?, record.from(record.size(24)?)?);
                    Brush::Mixed(ones.unwrap_or(0.5))
                } else {
                    Brush::Color(bitmap(record, 16, &mut canvas.pixels_left).map_or([128; 3], |picture| picture.mean()))
                };
                self.keep(record, Tool::Brush(brush))?;
            }
            95 => {
                const OF_ITS_OWN: u32 = 7;
                let style = record.u32(28)?;
                let mut pen = Pen::new(style, f64::from(record.u32(32)?), color(record, 40)?);
                if record.u32(36)? == 1 {
                    pen.color = None;
                }
                if style & 15 == OF_ITS_OWN && pen.width > 0.0 {
                    let count = record.size(48)?.min(16);
                    let dash = |rank: usize| Some(f64::from(record.u32(52 + rank * 4)?) / pen.width);
                    pen.dashes = (0..count).map(dash).collect::<Option<_>>()?;
                }
                self.keep(record, Tool::Pen(pen))?;
            }
            108 => {
                let (at, count, options) = (point(record, 8)?, record.size(16)?, record.u32(20)?);
                let start = if options & 0x100 == 0 { 52 } else { 36 };
                let text = if options & 0x200 == 0 {
                    wide(record, start, count)?
                } else {
                    let bytes = record.0.get(start..start.checked_add(count)?)?;
                    bytes.iter().copied().map(char::from).collect()
                };
                canvas.words(at, &text, &[]);
            }
            118 => {
                let (vertices, count, mode) = (record.size(24)?, record.size(28)?, record.u32(32)?);
                let shapes = vertices.checked_mul(16)?.checked_add(36)?;
                let vertex = |at: usize| -> Option<(Point, [u8; 3])> {
                    let at = record.size(at)?.checked_mul(16)?.checked_add(36)?;
                    let tone = |rank: usize| Some(record.at::<2>(at + 8 + rank * 2)?[1]);
                    Some((point(record, at)?, [tone(0)?, tone(1)?, tone(2)?]))
                };
                if mode > 1 {
                    canvas.incomplete = true;
                    return Some(());
                }
                for rank in 0..count {
                    let (from, to) = (vertex(shapes + rank * 8)?, vertex(shapes + rank * 8 + 4)?);
                    canvas.gradient([from.0 .0, from.0 .1, to.0 .0, to.0 .1], [from.1, to.1], mode == 1);
                }
            }
            // The header, what changes nothing in an SVG, and what says how pixels and palettes are handled.
            1 | 13 | 16 | 21 | 23 | 26 | 28 | 48..=52 | 58 | 65 | 98..=101 | 104 | 109..=113 | 115 | 119..=122 => {}
            _ => canvas.incomplete = true,
        }
        Some(())
    }

    /// A bitmap laid on a rectangle, whole or cut by a mask or a color.
    fn stretched(&mut self, kind: u32, record: Bytes<'_>) -> Option<()> {
        let ((x, y), (width, height), mix) = (point(record, 24)?, point(record, 32)?, record.u32(40)?);
        let frame = [x, y, width, height];
        let Some(mut picture) = bitmap(record, 84, &mut self.canvas.pixels_left) else {
            // Without a bitmap, a blend draws nothing.
            return if kind < 100 { filled(&mut self.canvas, frame, mix) } else { Some(()) };
        };
        let (from_x, from_y) = (record.i32(44)?, record.i32(48)?);
        let (wide, high) = if matches!(kind, 76 | 78) {
            // One pixel of the bitmap is one unit of the picture.
            (record.i32(32)?, record.i32(36)?)
        } else {
            (record.i32(100)?, record.i32(104)?)
        };
        match kind {
            78 => {
                // The mask is white where the picture is seen.
                if let Some(mut mask) = bitmap(record, 112, &mut self.canvas.pixels_left) {
                    mask.pixels.iter_mut().for_each(|tone| *tone = 255 - *tone);
                    picture.cut_out(&mask);
                    self.canvas.bitmap(picture.part([from_x, from_y, wide, high])?, frame, COPY);
                    return Some(());
                }
            }
            114 => {
                let [_, _, seen, by_pixel] = record.at(40)?;
                for pixel in picture.pixels.as_chunks_mut::<4>().0 {
                    let own = if by_pixel == 0 { 255 } else { pixel[3] };
                    // Such a bitmap holds its colors already darkened by how much they are seen.
                    if own > 0 && own < 255 {
                        for tone in &mut pixel[..3] {
                            *tone = u8::try_from(u32::from(*tone) * 255 / u32::from(own)).unwrap_or(255);
                        }
                    }
                    pixel[3] = u8::try_from(u32::from(own) * u32::from(seen) / 255).unwrap_or(255);
                }
            }
            116 => {
                let clear = color(record, 40)?;
                for pixel in picture.pixels.as_chunks_mut::<4>().0.iter_mut().filter(|pixel| pixel[..3] == clear) {
                    pixel[3] = 0;
                }
            }
            _ => {}
        }
        let mix = if kind > 100 { COPY } else { mix };
        self.canvas.bitmap(picture.part([from_x, from_y, wide, high])?, frame, mix);
        Some(())
    }

    /// Words, with the rectangle behind them.
    fn words(&mut self, record: Bytes<'_>, is_wide: bool) -> Option<()> {
        const OPAQUE: u32 = 2;
        const GLYPHS: u32 = 0x10;
        const TWO_WAYS: u32 = 0x2000;
        let (at, count, options) = (point(record, 36)?, record.size(44)?, record.u32(52)?);
        if options & OPAQUE != 0 {
            let paper = self.canvas.state.paper;
            self.canvas.block(rectangle(record, 56)?, paper);
        }
        if count == 0 {
            return Some(());
        }
        // The ranks of the letters in a font that is not here say nothing.
        if options & GLYPHS != 0 {
            self.canvas.incomplete = true;
            return Some(());
        }
        let start = record.size(48)?;
        let text = if is_wide {
            wide(record, start, count)?
        } else {
            let bytes = record.0.get(start..start.checked_add(count)?)?;
            super::wmf::letters(bytes, self.canvas.state.font.charset, &mut self.canvas.incomplete)
        };
        let step = if options & TWO_WAYS == 0 { 4 } else { 8 };
        let widths = record.size(72).filter(|at| *at > 0);
        let width = |rank: usize| record.u32(widths?.checked_add(rank.checked_mul(step)?)?).map(f64::from);
        let steps: Option<Vec<f64>> = (0..count).map(width).collect();
        self.canvas.words(at, &text, &steps.unwrap_or_default());
        Some(())
    }
}

/// Words of two bytes a letter.
fn wide(record: Bytes<'_>, at: usize, count: usize) -> Option<String> {
    let bytes = record.0.get(at..at.checked_add(count.checked_mul(2)?)?)?;
    let letters: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Some(String::from_utf16_lossy(&letters))
}

/// A font.
fn font(record: Bytes<'_>) -> Option<Font> {
    let name = wide(record, 40, 32).or_else(|| wide(record, 40, record.0.len().saturating_sub(40) / 2))?;
    let name = name.split('\0').next().unwrap_or_default().to_string();
    let [slanted, underlined, struck, charset] = record.at(32)?;
    Some(Font {
        name: if name.is_empty() { Font::default().name } else { name },
        height: f64::from(record.i32(12)?),
        angle: f64::from(record.i32(20)?),
        weight: record.u32(28)?,
        slanted: slanted != 0,
        underlined: underlined != 0,
        struck: struck != 0,
        charset,
    })
}

/// How an outline changes the one before it. Those SVG cannot say so (joined to it) are told, and stand alone.
fn clip(how: u32, incomplete: &mut bool) -> Clip {
    match how {
        1 => Clip::Both,
        4 => Clip::Without,
        5 => Clip::Instead,
        _ => {
            *incomplete = true;
            Clip::Instead
        }
    }
}

/// The part of a bitmap whose places are counted from its bottom line.
pub(super) fn from_the_bottom(picture: &Bitmap, [left, low, wide, high]: [i32; 4]) -> Option<Bitmap> {
    let whole = i32::try_from(picture.height).ok()?;
    let top = whole.checked_sub(low)?.checked_sub(high)?.max(0);
    picture.part([left, top, wide, high])
}

/// A rectangle (left, top, width, height) without a bitmap, filled as `mix` says.
pub(super) fn filled(canvas: &mut Canvas, [x, y, width, height]: [f64; 4], mix: u32) -> Option<()> {
    let frame = [x, y, x + width, y + height];
    match mix {
        PATTERN => canvas.blocks(&[frame]),
        BLACKNESS => canvas.block(frame, [0; 3]),
        WHITENESS => canvas.block(frame, [255; 3]),
        // What is below stays.
        0x00AA_0029 => {}
        _ => return None,
    }
    Some(())
}
