//! What the calls of a picture of Windows draw on: a canvas that writes SVG.
//!
//! The calls give places in the units of the picture (logical units). Two steps lead to the units of the SVG: the
//! turn and scale of the world (`world`, of EMF alone), then a window of the picture laid on a rectangle of the SVG.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::bitmap::Bitmap;
use crate::symbol_fonts;

/// A place.
pub(super) type Point = (f64, f64);

/// The most pixels painted in one picture, all its bitmaps together.
const MOST_PIXELS: usize = 48 << 20;

/// How far from the ends of a quarter of an ellipse the handles of its curve are, in radii.
const ROUND: f64 = 0.552_284_749_8;

/// The height of the letters above their line, in sizes of the font: that of the usual fonts of Windows.
const ASCENT: f64 = 0.905;
/// The height of the letters below the line.
const DESCENT: f64 = 0.212;

/// A turn, a scale and a move: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Turn(pub [f64; 6]);

impl Turn {
    /// The one that changes nothing.
    pub const NONE: Turn = Turn([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// Where it leads a place.
    pub fn of(self, (x, y): Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// This one, then another.
    pub fn then(self, next: Turn) -> Turn {
        let [a, b, c, d, e, f] = self.0;
        let [na, nb, nc, nd, ..] = next.0;
        let (x, y) = next.of((e, f));
        Turn([a * na + b * nc, a * nb + b * nd, c * na + d * nc, c * nb + d * nd, x, y])
    }

    /// How many times larger it makes a surface; under 0 when it mirrors.
    fn surface(self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        a * d - b * c
    }
}

/// How lines are drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pen {
    /// Its color; `None` draws nothing.
    pub color: Option<[u8; 3]>,
    /// Its width in units of the picture; 0 is as thin as can be.
    pub width: f64,
    /// Its dashes and gaps, in widths; empty for a full line.
    pub dashes: Vec<f64>,
    /// The words of SVG for the ends of its lines, and for their corners.
    pub ends: (&'static str, &'static str),
}

impl Pen {
    /// A pen from its style, as both formats write it.
    pub fn new(style: u32, width: f64, color: [u8; 3]) -> Pen {
        let dashes: &[f64] = match style & 15 {
            1 => &[3.0, 1.0],
            2 => &[1.0, 1.0],
            3 => &[3.0, 1.0, 1.0, 1.0],
            4 => &[3.0, 1.0, 1.0, 1.0, 1.0, 1.0],
            _ => &[],
        };
        let end = match style & 0xF00 {
            0 if dashes.is_empty() => "round",
            0x100 => "square",
            _ => "butt",
        };
        let corner = match style & 0xF000 {
            0 => "round",
            0x1000 => "bevel",
            _ => "miter",
        };
        Pen { color: (style & 15 != 5).then_some(color), width, dashes: dashes.to_vec(), ends: (end, corner) }
    }
}

/// How surfaces are filled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Brush {
    /// They are not.
    None,
    /// With a color. A brush made of a small picture of many colors is its mean color.
    Color([u8; 3]),
    /// With lines, by their rank: across, down, falling, rising, a cross, a slanted cross.
    Lines([u8; 3], u32),
    /// With a small picture of two colors, those of words and of what is behind them: how much of it is the second.
    /// It is filled with the mean color.
    Mixed(f64),
}

impl Brush {
    /// A brush from its style, as both formats write it.
    pub fn new(style: u32, color: [u8; 3], lines: u32) -> Brush {
        match style {
            1 => Brush::None,
            2 => Brush::Lines(color, lines),
            _ => Brush::Color(color),
        }
    }
}

/// How words are written.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Font {
    /// Its name.
    pub name: String,
    /// The height of its letters in units of the picture: over 0 with the room above them, under 0 without it.
    pub height: f64,
    /// The angle of its lines, in tenths of a degree against the clock.
    pub angle: f64,
    /// How bold it is, from 100 to 900; 0 for the usual.
    pub weight: u32,
    /// Whether it is slanted.
    pub slanted: bool,
    /// Whether its words are underlined.
    pub underlined: bool,
    /// Whether they are struck out.
    pub struck: bool,
    /// The set of characters of words written with a byte a letter.
    pub charset: u8,
}

impl Default for Font {
    fn default() -> Font {
        Font {
            name: String::from("Arial"),
            height: -12.0,
            angle: 0.0,
            weight: 400,
            slanted: false,
            underlined: false,
            struck: false,
            charset: 0,
        }
    }
}

/// Something made by a call, to be taken by a later one.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tool {
    /// For lines.
    Pen(Pen),
    /// For surfaces.
    Brush(Brush),
    /// For words.
    Font(Font),
    /// Something decker does not use, which holds its place among the others.
    Other,
}

/// How the next call draws: what a picture saves and takes back.
#[derive(Debug, Clone)]
pub(super) struct State {
    /// The pen in hand.
    pub pen: Pen,
    /// The brush in hand.
    pub brush: Brush,
    /// The font in hand.
    pub font: Font,
    /// The color of words.
    pub ink: [u8; 3],
    /// The color behind words and lines of brushes.
    pub paper: [u8; 3],
    /// Whether that color is drawn.
    pub opaque: bool,
    /// Where words are from their place, in the bits of Windows.
    pub align: u32,
    /// Whether a surface inside another is a hole.
    pub holes: bool,
    /// Whether arcs go with the clock.
    pub clockwise: bool,
    /// Whether calls draw at all.
    pub draws: bool,
    /// Where the last line ended, in units of the picture.
    pub at: Point,
    /// The turn and scale of the world.
    pub world: Turn,
    /// The window of the picture: its corner and its size.
    pub window: (Point, Point),
    /// The rectangle it is laid on: its corner and its size.
    pub view: (Point, Point),
    /// The way units are counted (`MM_…`): 1 is a pixel, 7 and 8 the window laid on the rectangle.
    pub mode: u32,
    /// The rank of the outline all is cut to.
    clip: Option<usize>,
}

/// What a bitmap waits for: programs cut a picture out in two or three calls.
#[derive(Debug, Clone)]
struct Held {
    /// Where it goes.
    place: Turn,
    /// The bitmap.
    bitmap: Bitmap,
    /// Whether it is the mask, whose white leaves what is below.
    is_mask: bool,
}

/// A canvas, and what was drawn on it.
#[derive(Debug, Clone)]
pub(super) struct Canvas {
    /// How the next call draws.
    pub state: State,
    /// The states saved.
    saved: Vec<State>,
    /// Whether something was not drawn.
    pub incomplete: bool,
    /// The path being made, in the units of the SVG, when the calls make one.
    pub path: Option<String>,
    /// The path made.
    made: String,
    /// The rectangle of the picture: left, top, width, height.
    frame: [f64; 4],
    /// Its size in points.
    pub size: Point,
    /// How many units of the SVG a millimeter is.
    pub per_millimeter: f64,
    /// What was drawn, in SVG.
    body: String,
    /// The outlines, patterns and gradients it refers to.
    shared: String,
    /// The outlines all was cut to, by what they are, and the patterns.
    known: HashMap<String, usize>,
    /// The bitmap that waits.
    held: Option<Held>,
    /// How many pixels were painted.
    painted: usize,
}

/// A number as SVG has it, without the zeros at its end.
fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        String::from("0")
    } else {
        text.to_string()
    }
}

/// A color as SVG has it.
fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Words as XML has them, without the characters it refuses.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            letter if letter.is_control() || matches!(letter, '\u{fffe}' | '\u{ffff}') => {}
            letter => out.push(letter),
        }
    }
    out
}

impl Canvas {
    /// An empty canvas: the rectangle of the picture in the units of the SVG, and its size in points.
    pub fn new(frame: [f64; 4], size: Point) -> Option<Canvas> {
        let [left, top, width, height] = frame;
        let sound = |side: f64| side.is_finite() && side > 0.0 && side < 1e7;
        if ![width, height, size.0, size.1].into_iter().all(sound) {
            return None;
        }
        let whole = ((left, top), (width, height));
        let state = State {
            pen: Pen::new(0, 0.0, [0; 3]),
            brush: Brush::Color([255; 3]),
            font: Font::default(),
            ink: [0; 3],
            paper: [255; 3],
            opaque: true,
            align: 0,
            holes: true,
            clockwise: false,
            draws: true,
            at: (0.0, 0.0),
            world: Turn::NONE,
            window: whole,
            view: whole,
            mode: 1,
            clip: None,
        };
        Some(Canvas {
            state,
            saved: Vec::new(),
            incomplete: false,
            path: None,
            made: String::new(),
            frame,
            size,
            per_millimeter: 96.0 / 25.4,
            body: String::new(),
            shared: String::new(),
            known: HashMap::new(),
            held: None,
            painted: 0,
        })
    }

    /// Whether nothing was drawn.
    pub fn is_empty(&self) -> bool {
        self.body.is_empty() && self.held.is_none()
    }

    /// The SVG.
    pub fn finish(mut self) -> String {
        self.let_go();
        let [left, top, width, height] = self.frame.map(number);
        // A unit of the size of an SVG is 1/96 inch.
        let (across, down) = (number(self.size.0 / 0.75), number(self.size.1 / 0.75));
        let shared = if self.shared.is_empty() { String::new() } else { format!("<defs>{}</defs>\n", self.shared) };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{across}\" \
             height=\"{down}\" viewBox=\"{left} {top} {width} {height}\">\n{shared}{}</svg>\n",
            self.body
        )
    }

    /// Saves how the next call draws.
    pub fn save(&mut self) {
        // A sound file saves a few states; a damaged one could fill the memory.
        if self.saved.len() < 1000 {
            self.saved.push(self.state.clone());
        }
    }

    /// Takes back a state saved: the last for -1, or one by its rank from 1.
    pub fn restore(&mut self, which: i32) {
        let count = usize::try_from(which.unsigned_abs()).unwrap_or(usize::MAX);
        let rank = if which < 0 { self.saved.len().checked_sub(count) } else { count.checked_sub(1) };
        if let Some(state) = rank.and_then(|rank| self.saved.get(rank).cloned()) {
            self.state = state;
            self.saved.truncate(rank.unwrap_or(0));
        }
    }

    /// Takes a tool in hand.
    pub fn take(&mut self, tool: &Tool) {
        match tool {
            Tool::Pen(pen) => self.state.pen = pen.clone(),
            Tool::Brush(brush) => self.state.brush = *brush,
            Tool::Font(font) => self.state.font = font.clone(),
            Tool::Other => {}
        }
    }

    /// The way from the window of the picture to the SVG.
    pub fn page(&self) -> Turn {
        let State { window: (corner, wide), view: (to, room), mode, .. } = self.state;
        let (mut across, mut down) = match mode {
            // Tenths and hundredths of a millimeter, hundredths and thousandths of an inch, twentieths of a point.
            2..=6 => {
                let unit = [0.1, 0.01, 0.254, 0.0254, 25.4 / 1440.0][usize::try_from(mode - 2).unwrap_or(0)];
                (unit * self.per_millimeter, -unit * self.per_millimeter)
            }
            7 | 8 if wide.0 != 0.0 && wide.1 != 0.0 => (room.0 / wide.0, room.1 / wide.1),
            _ => (1.0, 1.0),
        };
        if mode == 7 {
            let least = across.abs().min(down.abs());
            (across, down) = (least.copysign(across), least.copysign(down));
        }
        Turn([across, 0.0, 0.0, down, to.0 - corner.0 * across, to.1 - corner.1 * down])
    }

    /// The way from the units of the picture to those of the SVG.
    pub fn turn(&self) -> Turn {
        self.state.world.then(self.page())
    }

    /// Adds a line through places to a path, from where it is when `goes_on`.
    fn line(&self, path: &mut String, points: &[Point], goes_on: bool, closed: bool) {
        let turn = self.turn();
        for (rank, point) in points.iter().enumerate() {
            let (x, y) = turn.of(*point);
            let word = if rank == 0 && !goes_on { 'M' } else { 'L' };
            let _ = write!(path, "{word}{} {}", number(x), number(y));
        }
        if closed {
            path.push('Z');
        }
    }

    /// Adds curves through places, three each, to a path.
    fn curves(&self, path: &mut String, points: &[Point]) {
        let turn = self.turn();
        for curve in points.as_chunks::<3>().0 {
            path.push('C');
            for point in curve {
                let (x, y) = turn.of(*point);
                let _ = write!(path, "{} {} ", number(x), number(y));
            }
        }
    }

    /// Draws a path, or adds it to the one being made.
    fn put(&mut self, path: &str, filled: bool) {
        match &mut self.path {
            Some(made) => made.push_str(path),
            None => self.draw(path, filled, true),
        }
    }

    /// Draws a path with the brush and the pen in hand.
    fn draw(&mut self, path: &str, filled: bool, lined: bool) {
        if path.is_empty() || !self.state.draws {
            return;
        }
        let brush = if filled { self.state.brush } else { Brush::None };
        let fill = self.paint(brush);
        let pen = self.state.pen.clone();
        let line = pen.color.filter(|_| lined);
        if fill.is_none() && line.is_none() {
            return;
        }
        self.let_go();
        let _ = write!(self.body, "<path d=\"{path}\"");
        self.attribute("fill", fill.as_deref().unwrap_or("none"));
        if fill.is_some() && self.state.holes {
            self.attribute("fill-rule", "evenodd");
        }
        if let Some(color) = line {
            // A line is never thinner than a pixel of the screen the picture was drawn for.
            let width = (pen.width * self.turn().surface().abs().sqrt()).max(1.0);
            self.attribute("stroke", &hex(color));
            self.attribute("stroke-width", &number(width));
            self.attribute("stroke-linecap", pen.ends.0);
            self.attribute("stroke-linejoin", pen.ends.1);
            if !pen.dashes.is_empty() {
                let dashes: Vec<String> = pen.dashes.iter().map(|dash| number(dash * width)).collect();
                self.attribute("stroke-dasharray", &dashes.join(" "));
            }
        }
        self.cut();
        self.body.push_str("/>\n");
    }

    /// Writes an attribute of the element being drawn.
    fn attribute(&mut self, name: &str, value: &str) {
        let _ = write!(self.body, " {name}=\"{value}\"");
    }

    /// Writes the outline the element being drawn is cut to.
    fn cut(&mut self) {
        if let Some(clip) = self.state.clip {
            self.attribute("clip-path", &format!("url(#o{clip})"));
        }
    }

    /// What SVG calls a brush; `None` for one that fills nothing.
    fn paint(&mut self, brush: Brush) -> Option<String> {
        let (color, lines) = match brush {
            Brush::None => return None,
            Brush::Color(color) => return Some(hex(color)),
            Brush::Lines(color, lines) => (color, lines),
            Brush::Mixed(share) => {
                let State { ink, paper, .. } = self.state;
                let tone = |rank: usize| f64::from(ink[rank]) * (1.0 - share) + f64::from(paper[rank]) * share;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Between two bytes.
                return Some(hex([0, 1, 2].map(|rank| tone(rank).round() as u8)));
            }
        };
        let path = match lines {
            0 => "M0 4H8",
            1 => "M4 0V8",
            2 => "M-1 -1L9 9M-1 7L1 9M7 -1L9 1",
            3 => "M-1 9L9 -1M-1 1L1 -1M7 9L9 7",
            4 => "M0 4H8M4 0V8",
            _ => "M-1 -1L9 9M-1 9L9 -1",
        };
        // Eight pixels of a screen, whatever the picture was drawn for.
        let scale = number(self.per_millimeter * 25.4 / 96.0);
        let paper = if self.state.opaque {
            format!("<path d=\"M0 0H8V8H0Z\" fill=\"{}\"/>", hex(self.state.paper))
        } else {
            String::new()
        };
        let rank = self.share(
            &format!(
            "width=\"8\" height=\"8\" patternUnits=\"userSpaceOnUse\" patternTransform=\"scale({scale})\">{paper}<path \
             d=\"{path}\" stroke=\"{}\" fill=\"none\"/>",
            hex(color)
        ),
            "pattern",
        );
        Some(format!("url(#o{rank})"))
    }

    /// The rank of something drawn elements refer to, written once.
    fn share(&mut self, what: &str, element: &str) -> usize {
        if let Some(rank) = self.known.get(what) {
            return *rank;
        }
        let rank = self.known.len() + 1;
        let _ = write!(self.shared, "<{element} id=\"o{rank}\" {what}</{element}>");
        self.known.insert(what.to_string(), rank);
        rank
    }

    /// Lines through places: closed ones are filled too.
    pub fn polygons(&mut self, each: &[Vec<Point>], closed: bool) {
        let mut path = String::new();
        for points in each.iter().filter(|points| points.len() > 1) {
            self.line(&mut path, points, false, closed);
        }
        self.put(&path, closed);
    }

    /// A curve from its first place.
    pub fn bezier(&mut self, points: &[Point]) {
        let mut path = String::new();
        self.line(&mut path, points.get(..1).unwrap_or_default(), false, false);
        self.curves(&mut path, points.get(1..).unwrap_or_default());
        self.put(&path, false);
    }

    /// Lines, or curves, from where the last one ended.
    pub fn go_on(&mut self, points: &[Point], curved: bool) {
        let Some(last) = points.last() else { return };
        let mut path = String::new();
        // In a path being made, the lines hold together: the place is its own already, unless it is new.
        if self.path.as_ref().is_none_or(|made| made.is_empty() || made.ends_with('Z')) {
            self.line(&mut path, &[self.state.at], false, false);
        }
        if curved {
            self.curves(&mut path, points);
        } else {
            self.line(&mut path, points, true, false);
        }
        self.state.at = *last;
        self.put(&path, false);
    }

    /// Moves without drawing.
    pub fn go(&mut self, to: Point) {
        self.state.at = to;
        if self.path.is_some() {
            let mut path = String::new();
            self.line(&mut path, &[to], false, false);
            self.put(&path, false);
        }
    }

    /// A rectangle from two corners, its own corners round by a width and a height.
    pub fn rectangle(&mut self, [left, top, right, bottom]: [f64; 4], (wide, high): Point) {
        let mut path = String::new();
        let (left, right) = (left.min(right), left.max(right));
        let (top, bottom) = (top.min(bottom), top.max(bottom));
        let (rx, ry) = ((wide.abs() / 2.0).min((right - left) / 2.0), (high.abs() / 2.0).min((bottom - top) / 2.0));
        if rx <= 0.0 || ry <= 0.0 {
            self.line(&mut path, &[(left, top), (right, top), (right, bottom), (left, bottom)], false, true);
        } else {
            let (hx, hy) = (rx * (1.0 - ROUND), ry * (1.0 - ROUND));
            self.line(&mut path, &[(left + rx, top), (right - rx, top)], false, false);
            self.curves(&mut path, &[(right - hx, top), (right, top + hy), (right, top + ry)]);
            self.line(&mut path, &[(right, bottom - ry)], true, false);
            self.curves(&mut path, &[(right, bottom - hy), (right - hx, bottom), (right - rx, bottom)]);
            self.line(&mut path, &[(left + rx, bottom)], true, false);
            self.curves(&mut path, &[(left + hx, bottom), (left, bottom - hy), (left, bottom - ry)]);
            self.line(&mut path, &[(left, top + ry)], true, false);
            self.curves(&mut path, &[(left, top + hy), (left + hx, top), (left + rx, top)]);
            path.push('Z');
        }
        self.put(&path, true);
    }

    /// The whole ellipse in a rectangle.
    pub fn ellipse(&mut self, frame: [f64; 4]) {
        let (start, curves) = arc(frame, 0.0, std::f64::consts::TAU);
        let mut path = String::new();
        self.line(&mut path, &[start], false, false);
        self.curves(&mut path, &curves);
        path.push('Z');
        self.put(&path, true);
    }

    /// A part of the ellipse in a rectangle, between two places seen from its center.
    pub fn arc(&mut self, frame: [f64; 4], from: Point, to: Point, kind: Arc) {
        let [left, top, right, bottom] = frame;
        let (cx, cy) = (f64::midpoint(left, right), f64::midpoint(top, bottom));
        let (rx, ry) = ((right - left).abs() / 2.0, (bottom - top).abs() / 2.0);
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let angle = |(x, y): Point| ((y - cy) / ry).atan2((x - cx) / rx);
        let start = angle(from);
        // The way round is that of the screen: a picture whose heights go up has it the other way.
        let with_the_clock = self.state.clockwise == (self.turn().surface() > 0.0);
        let round = std::f64::consts::TAU;
        let sweep = (angle(to) - start).rem_euclid(round);
        let sweep = match (with_the_clock, sweep < 1e-9) {
            (true, true) => round,
            (false, true) => -round,
            (true, false) => sweep,
            (false, false) => sweep - round,
        };
        self.swept(frame, start, sweep, kind);
    }

    /// A part of the ellipse in a rectangle, from an angle and by another.
    pub fn swept(&mut self, frame: [f64; 4], start: f64, sweep: f64, kind: Arc) {
        let (first, curves) = arc(frame, start, sweep);
        let mut path = String::new();
        match kind {
            Arc::GoesOn => {
                self.go_on(&[first], false);
                self.go_on(&curves, true);
                return;
            }
            Arc::Pie => {
                let [left, top, right, bottom] = frame;
                let center = (f64::midpoint(left, right), f64::midpoint(top, bottom));
                self.line(&mut path, &[center, first], false, false);
            }
            Arc::Open | Arc::Chord => self.line(&mut path, &[first], false, false),
        }
        self.curves(&mut path, &curves);
        if kind != Arc::Open {
            path.push('Z');
        }
        self.put(&path, kind != Arc::Open);
    }

    /// Fills a rectangle with a color.
    pub fn block(&mut self, [left, top, right, bottom]: [f64; 4], color: [u8; 3]) {
        let mut path = String::new();
        self.line(&mut path, &[(left, top), (right, top), (right, bottom), (left, bottom)], false, true);
        let brush = std::mem::replace(&mut self.state.brush, Brush::Color(color));
        self.draw(&path, true, false);
        self.state.brush = brush;
    }

    /// Fills rectangles with the brush in hand.
    pub fn blocks(&mut self, each: &[[f64; 4]]) {
        let mut path = String::new();
        for [left, top, right, bottom] in each {
            self.line(&mut path, &[(*left, *top), (*right, *top), (*right, *bottom), (*left, *bottom)], false, true);
        }
        self.draw(&path, true, false);
    }

    /// Fills a rectangle from a color to another, across or down.
    pub fn gradient(&mut self, frame: [f64; 4], [from, to]: [[u8; 3]; 2], down: bool) {
        let end = if down { "x2=\"0\" y2=\"1\"" } else { "x2=\"1\" y2=\"0\"" };
        let rank = self.share(
            &format!(
                "x1=\"0\" y1=\"0\" {end}><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/>",
                hex(from),
                hex(to)
            ),
            "linearGradient",
        );
        self.let_go();
        let mut path = String::new();
        let [left, top, right, bottom] = frame;
        self.line(&mut path, &[(left, top), (right, top), (right, bottom), (left, bottom)], false, true);
        let _ = write!(self.body, "<path d=\"{path}\" fill=\"url(#o{rank})\"");
        self.cut();
        self.body.push_str("/>\n");
    }

    /// Starts a path.
    pub fn begin(&mut self) {
        self.path = Some(String::new());
    }

    /// Ends the path being made.
    pub fn end(&mut self) {
        self.made = self.path.take().unwrap_or_default();
    }

    /// Closes the line of the path being made.
    pub fn close(&mut self) {
        if let Some(path) = &mut self.path {
            if !path.is_empty() && !path.ends_with('Z') {
                path.push('Z');
            }
        }
    }

    /// Draws the path made, which is then gone.
    pub fn draw_made(&mut self, filled: bool, lined: bool) {
        let path = std::mem::take(&mut self.made);
        self.draw(&path, filled, lined);
    }

    /// Cuts what follows to the path made.
    pub fn clip_to_made(&mut self, how: Clip) {
        let path = std::mem::take(&mut self.made);
        self.clip(&path, how);
    }

    /// Cuts what follows to rectangles, in units of the picture, or of the SVG when `ready`.
    pub fn clip_to(&mut self, each: &[[f64; 4]], how: Clip, ready: bool) {
        let mut path = String::new();
        let turn = if ready { Turn::NONE } else { self.turn() };
        for [left, top, right, bottom] in each {
            for (rank, corner) in
                [(*left, *top), (*right, *top), (*right, *bottom), (*left, *bottom)].iter().enumerate()
            {
                let (x, y) = turn.of(*corner);
                let _ = write!(path, "{}{} {}", if rank == 0 { 'M' } else { 'L' }, number(x), number(y));
            }
            path.push('Z');
        }
        self.clip(&path, how);
    }

    /// Nothing that follows is cut.
    pub fn unclip(&mut self) {
        self.state.clip = None;
    }

    /// Cuts what follows to a path.
    fn clip(&mut self, path: &str, how: Clip) {
        let inside = if how == Clip::Instead { None } else { self.state.clip };
        let holes = how == Clip::Without || self.state.holes;
        // All but an outline: a frame around the picture, with the outline as a hole.
        let around = if how == Clip::Without {
            let [left, top, width, height] = self.frame;
            let (x, y) = (left - width, top - height);
            format!(
                "M{} {}h{}v{}h{}Z",
                number(x),
                number(y),
                number(3.0 * width),
                number(3.0 * height),
                number(-3.0 * width)
            )
        } else {
            String::new()
        };
        let cut = inside.map(|clip| format!("clip-path=\"url(#o{clip})\"")).unwrap_or_default();
        let rule = if holes { " clip-rule=\"evenodd\"" } else { "" };
        let path = if path.is_empty() && around.is_empty() { "M0 0" } else { path };
        self.state.clip = Some(self.share(&format!("{cut}><path d=\"{around}{path}\"{rule}/>"), "clipPath"));
    }

    /// Writes words at a place. `steps` are the widths of their letters, in units of the picture; without them the
    /// font says.
    pub fn words(&mut self, at: Point, text: &str, steps: &[f64]) {
        const FROM_LAST: u32 = 1;
        let State { font, align, ink, draws, .. } = self.state.clone();
        let at = if align & FROM_LAST != 0 { self.state.at } else { at };
        let text = symbol_fonts::shown(&font.name, text);
        if !draws || text.trim().is_empty() {
            return;
        }
        if self.path.is_some() {
            self.incomplete = true;
            return;
        }
        self.let_go();
        let size = match font.height {
            height if height < 0.0 => -height,
            0.0 => 12.0,
            height => height / (ASCENT + DESCENT),
        };
        let long: f64 = steps.iter().sum();
        let side = align & 6;
        let left = match side {
            2 => -long,
            6 => -long / 2.0,
            _ => 0.0,
        };
        let down = match align & 24 {
            24 => 0.0,
            8 => -DESCENT * size,
            _ => ASCENT * size,
        };
        let turn = self.turn_of_words(at, font.angle).0.map(number).join(" ");
        let family = escaped(&font.name).replace(['\'', ','], "");
        let other = decker_typeset::stand_in(&font.name).map(|other| format!(", '{other}'")).unwrap_or_default();
        // What an outline cuts is said in the units around the words, not in theirs.
        self.body.push_str("<g");
        self.cut();
        let _ = write!(
            self.body,
            "><text transform=\"matrix({turn})\" font-family=\"'{family}'{other}, sans-serif\" font-size=\"{}\" fill=\"{}\" \
             xml:space=\"preserve\"",
            number(size),
            hex(ink)
        );
        self.along(&text, steps, left, side);
        self.attribute("y", &number(down));
        self.look(&font);
        let _ = writeln!(self.body, ">{}</text></g>", escaped(&text));
        if align & FROM_LAST != 0 {
            self.state.at.0 += long;
        }
    }

    /// How words at a place are turned: with the picture, and with their font. They are not mirrored with it.
    fn turn_of_words(&self, at: Point, angle: f64) -> Turn {
        let [mut a, mut b, mut c, mut d, ..] = self.turn().0;
        if a * d - b * c < 0.0 {
            if a < 0.0 && d > 0.0 {
                (a, b) = (-a, -b);
            } else {
                (c, d) = (-c, -d);
            }
        }
        let (x, y) = self.turn().of(at);
        let (sin, cos) = (-angle / 10.0).to_radians().sin_cos();
        Turn([cos, sin, -sin, cos, 0.0, 0.0]).then(Turn([a, b, c, d, x, y]))
    }

    /// Writes where letters are along their line, from `left`: each at its place, so that another font keeps the
    /// width; not those that join. Without `steps` the font says, for a `side` too.
    fn along(&mut self, text: &str, steps: &[f64], left: f64, side: u32) {
        let joined = text.chars().any(|letter| matches!(u32::from(letter), 0x300..=0x36F | 0x590..=0x1CFF));
        if steps.len() == text.chars().count() && !joined {
            let mut place = left;
            let mut places = Vec::new();
            for step in steps {
                places.push(number(place));
                place += step;
            }
            self.attribute("x", &places.join(" "));
        } else if steps.is_empty() && matches!(side, 2 | 6) {
            self.attribute("text-anchor", if side == 2 { "end" } else { "middle" });
        } else {
            self.attribute("x", &number(left));
        }
    }

    /// Writes the look of a font.
    fn look(&mut self, font: &Font) {
        if font.weight > 0 && font.weight != 400 {
            self.attribute("font-weight", &font.weight.min(900).to_string());
        }
        if font.slanted {
            self.attribute("font-style", "italic");
        }
        let lines = [(font.underlined, "underline"), (font.struck, "line-through")];
        let lines: Vec<&str> = lines.into_iter().filter_map(|(is, name)| is.then_some(name)).collect();
        if !lines.is_empty() {
            self.attribute("text-decoration", &lines.join(" "));
        }
    }

    /// Draws a bitmap in a rectangle (left, top, width, height), mixed with what is below as `mix` says.
    pub fn bitmap(&mut self, bitmap: Bitmap, [left, top, width, height]: [f64; 4], mix: u32) {
        self.bitmap_on(bitmap, Turn([width, 0.0, 0.0, height, left, top]), mix);
    }

    /// Draws a bitmap on the square of side 1 as `place` leads it.
    pub fn bitmap_on(&mut self, mut bitmap: Bitmap, place: Turn, mix: u32) {
        const AND: u32 = 0x0088_00C6;
        const OR: u32 = 0x00EE_0086;
        const XOR: u32 = 0x0066_0046;
        const KEEP: u32 = 0x00AA_0029;
        self.painted += bitmap.width * bitmap.height;
        if !self.state.draws || mix == KEEP {
            return;
        }
        if self.painted > MOST_PIXELS {
            self.incomplete = true;
            return;
        }
        let place = place.then(self.turn());
        let held = self.held.take_if(|held| held.place == place);
        match (mix, held) {
            (AND, _) => self.held = Some(Held { place, bitmap, is_mask: true }),
            (OR | XOR, Some(held)) if held.is_mask => {
                bitmap.cut_out(&held.bitmap);
                self.image(&bitmap, place);
            }
            (XOR, _) => self.held = Some(Held { place, bitmap, is_mask: false }),
            _ => {
                self.let_go();
                self.image(&bitmap, place);
            }
        }
    }

    /// Draws the bitmap that waits: the call it waited for did not come.
    fn let_go(&mut self) {
        if let Some(Held { place, mut bitmap, is_mask }) = self.held.take() {
            if is_mask {
                bitmap.without_white();
            }
            self.image(&bitmap, place);
        }
    }

    /// Writes a bitmap.
    fn image(&mut self, bitmap: &Bitmap, place: Turn) {
        let Some(png) = bitmap.png() else {
            self.incomplete = true;
            return;
        };
        let (width, height) = (bitmap.width, bitmap.height);
        #[allow(clippy::cast_precision_loss)] // A few thousand pixels.
        let turn = Turn([1.0 / width as f64, 0.0, 0.0, 1.0 / height as f64, 0.0, 0.0]).then(place);
        // Six digits after the point: a pixel can be a small part of a unit.
        let turn = turn.0.map(|part| format!("{part:.6}")).join(" ");
        let data = super::encoded(&png);
        let _ = write!(self.body, "<g");
        self.cut();
        let _ = writeln!(
            self.body,
            "><image transform=\"matrix({turn})\" width=\"{width}\" height=\"{height}\" preserveAspectRatio=\"none\" \
             xlink:href=\"data:image/png;base64,{data}\"/></g>"
        );
    }
}

/// What a part of an ellipse is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Arc {
    /// A line.
    Open,
    /// A line from where the last one ended.
    GoesOn,
    /// A surface closed by a straight line.
    Chord,
    /// A surface closed through the center.
    Pie,
}

/// How an outline changes the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clip {
    /// What is in both.
    Both,
    /// What is in the first and not in the second.
    Without,
    /// The second alone.
    Instead,
}

/// The first place of a part of an ellipse, and the curves that follow it.
fn arc([left, top, right, bottom]: [f64; 4], start: f64, sweep: f64) -> (Point, Vec<Point>) {
    let (cx, cy) = (f64::midpoint(left, right), f64::midpoint(top, bottom));
    let (rx, ry) = ((right - left).abs() / 2.0, (bottom - top).abs() / 2.0);
    let on = |x: f64, y: f64| (cx + rx * x, cy + ry * y);
    let quarters = (sweep.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil().clamp(1.0, 4.0);
    let step = sweep / quarters;
    let handle = 4.0 / 3.0 * (step / 4.0).tan();
    let mut out = Vec::new();
    let mut angle = start;
    let mut left = quarters;
    while left > 0.5 {
        let ((sin, cos), (next_sin, next_cos)) = (angle.sin_cos(), (angle + step).sin_cos());
        out.push(on(cos - handle * sin, sin + handle * cos));
        out.push(on(next_cos + handle * next_sin, next_sin - handle * next_cos));
        out.push(on(next_cos, next_sin));
        angle += step;
        left -= 1.0;
    }
    (on(start.cos(), start.sin()), out)
}
