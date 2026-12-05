//! Renders a slide to SVG. The same SVG serves the editor canvas, the
//! presentation window and the PDF export.
//!
//! Text layout is left to the SVG viewer: each paragraph becomes one
//! `<text>` line, wrapped by a naive word-wrap on an estimated glyph width.
//! A real layout engine comes with the editor.

use std::fmt::Write;

use crate::model::*;

/// Default font size in points when a run sets none.
pub const DEFAULT_FONT_SIZE: f64 = 18.0;
pub const DEFAULT_FONT: &str = "sans-serif";
/// Average glyph width as a fraction of the font size, for word wrapping.
const GLYPH_WIDTH: f64 = 0.55;
const LINE_HEIGHT: f64 = 1.2;
/// Inset of text inside its box, in points.
pub const PADDING: f64 = 4.0;

/// A rendered formula: the children of an SVG root (glyph outlines), and
/// its natural size in points.
#[derive(Debug, Clone, PartialEq)]
pub struct MathImage {
    pub content: String,
    pub width: f64,
    pub height: f64,
}

/// Typesets formulas and text. `deck-typst` implements it; without one,
/// formulas are drawn as their source and text is wrapped by an estimate.
pub trait MathRenderer {
    /// Renders Typst math `source` with the deck's `preamble` in scope.
    fn render_math(&self, preamble: &str, source: &str, size: f64, color: Color) -> Option<MathImage>;

    /// Typesets a figure's Typst source on a page `width` wide, height
    /// following the content; `None` draws a placeholder.
    fn render_figure(
        &self,
        _preamble: &str,
        _source: &str,
        _width: f64,
        _defaults: &TextDefaults,
    ) -> Option<MathImage> {
        None
    }

    /// A formula as a PNG picture with its natural size in points, for
    /// formats that cannot hold it otherwise (PowerPoint).
    fn math_png(&self, _preamble: &str, _source: &str, _size: f64, _color: Color) -> Option<(Vec<u8>, f64, f64)> {
        None
    }

    /// A figure as a PNG picture with its size in points.
    fn figure_png(
        &self,
        _preamble: &str,
        _source: &str,
        _width: f64,
        _defaults: &TextDefaults,
    ) -> Option<(Vec<u8>, f64, f64)> {
        None
    }

    /// Why a figure does not render, when it does not.
    fn figure_error(&self, _preamble: &str, _source: &str, _width: f64, _defaults: &TextDefaults) -> Option<String> {
        None
    }

    /// Typesets paragraphs in a column `width` points wide, `defaults`
    /// giving the font, size and color of runs that set none. The result's
    /// height is the text's natural height; `None` falls back to the
    /// estimate.
    fn render_text(
        &self,
        _preamble: &str,
        _paragraphs: &[Paragraph],
        _width: f64,
        _defaults: &TextDefaults,
    ) -> Option<MathImage> {
        None
    }
}

/// The renderer that draws formulas as their source text.
pub struct NoMath;

impl MathRenderer for NoMath {
    fn render_math(&self, _: &str, _: &str, _: f64, _: Color) -> Option<MathImage> {
        None
    }
}

/// Renders one slide at its final build step, as a standalone SVG document.
pub fn render_slide(deck: &Deck, slide: &Slide) -> String {
    render_step(deck, slide, slide.last_step())
}

/// Renders one slide at build step `step`, formulas as their source.
pub fn render_step(deck: &Deck, slide: &Slide, step: u32) -> String {
    render_step_with(deck, slide, step, &NoMath)
}

/// Renders one slide at build step `step`. Every element is wrapped in a
/// `<g id="e{index}">` carrying its opacity and rotation, so that a
/// presentation window can transition each element in place between steps.
pub fn render_step_with(deck: &Deck, slide: &Slide, step: u32, math: &dyn MathRenderer) -> String {
    render_step_mode(deck, slide, step, math, true)
}

/// [`render_step_with`] with videos and GIFs drawn as their poster (or a
/// dark box with a play glyph): for thumbnails, PDF and anything that is
/// not a web view.
pub fn render_step_still(deck: &Deck, slide: &Slide, step: u32, math: &dyn MathRenderer) -> String {
    render_step_mode(deck, slide, step, math, false)
}

/// [`render_step_with`] for a stand-in of the slide at `index` (an edited
/// copy, not in the deck): the variables are those of slide `index`.
pub fn render_copy_with(deck: &Deck, index: usize, slide: &Slide, step: u32, math: &dyn MathRenderer) -> String {
    render_at(deck, Some(index), slide, step, math, true)
}

fn render_step_mode(deck: &Deck, slide: &Slide, step: u32, math: &dyn MathRenderer, live: bool) -> String {
    let slide_index = deck.slides.iter().position(|s| std::ptr::eq(s, slide));
    render_at(deck, slide_index, slide, step, math, live)
}

fn render_at(
    deck: &Deck,
    slide_index: Option<usize>,
    slide: &Slide,
    step: u32,
    math: &dyn MathRenderer,
    live: bool,
) -> String {
    let timing = if live && step > 0 { slide.click_order(step) } else { vec![] };
    let ctx = Ctx {
        deck,
        math,
        slide_index,
        defaults: deck.theme_of(slide).defaults(),
        live,
        timing,
        preamble: deck.typst_preamble_for(slide_index),
    };
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{font}">"#,
        w = fmt(deck.width),
        h = fmt(deck.height),
        font = DEFAULT_FONT
    );
    let layout = deck.layout_of(slide);
    let bg = slide.background.or(layout.as_ref().and_then(|l| l.background)).unwrap_or(Color::WHITE);
    let _ = write!(out, r#"<rect width="100%" height="100%" fill="{}"/>"#, bg.to_hex());
    if let Some(layout) = &layout {
        // The layout's static elements, under the slide, at their final
        // step, with the variables of this slide substituted.
        let vars = slide_index.map(|i| crate::vars::Vars::for_slide(deck, i));
        out.push_str(r#"<g id="layout">"#);
        for element in &layout.elements {
            let substituted = vars.as_ref().map(|v| v.element(element));
            let element = substituted.as_ref().unwrap_or(element);
            element_body(&mut out, &ctx, element, element.last_step(), None);
        }
        out.push_str("</g>");
    }
    for (index, element) in slide.elements.iter().enumerate() {
        element_body(&mut out, &ctx, element, step, Some(index));
    }
    out.push_str("</svg>\n");
    out
}

/// Renders a layout for its editor: background, static elements (with
/// `id="e{index}"` like slide elements), then its placeholders as dashed
/// boxes showing their names, with ids continuing the numbering.
/// A theme for its editor: background and shared elements (ids `e{index}`
/// as for a layout), on the theme's style.
/// A theme as edited: its background and elements as its own, and its
/// placeholders that have a position (the theme used as a layout).
pub fn render_theme(deck: &Deck, theme: &ThemeSet, math: &dyn MathRenderer) -> String {
    let as_layout = Layout {
        name: theme.name.clone(),
        background: theme.background,
        theme: theme.style.clone(),
        elements: theme.elements.clone(),
        placeholders: theme.slots().map(|(_, p)| p.clone()).collect(),
        ..Default::default()
    };
    render_layout(deck, &as_layout, math)
}

pub fn render_layout(deck: &Deck, layout: &Layout, math: &dyn MathRenderer) -> String {
    let ctx = Ctx {
        deck,
        math,
        slide_index: None,
        defaults: deck.theme_of_layout(layout).defaults(),
        live: true,
        timing: vec![],
        preamble: deck.typst_preamble(),
    };
    let defaults = &ctx.defaults;
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{font}">"#,
        w = fmt(deck.width),
        h = fmt(deck.height),
        font = DEFAULT_FONT
    );
    // The layout with its theme: the theme's elements are drawn but belong
    // to the theme (no element id), the layout's own keep their indices.
    let resolved = deck.resolve(layout);
    let bg = resolved.background.unwrap_or(Color::WHITE);
    let _ = write!(out, r#"<rect width="100%" height="100%" fill="{}"/>"#, bg.to_hex());
    let shared = resolved.elements.len() - layout.elements.len();
    if shared > 0 {
        out.push_str(r#"<g id="theme" opacity="0.55">"#);
        for element in &resolved.elements[..shared] {
            element_body(&mut out, &ctx, element, element.last_step(), None);
        }
        out.push_str("</g>");
    }
    for (index, element) in layout.elements.iter().enumerate() {
        element_body(&mut out, &ctx, element, element.last_step(), Some(index));
    }
    for (k, ph) in resolved.placeholders.iter().enumerate() {
        let index = layout.elements.len() + k;
        let r = &ph.rect;
        let _ = write!(
            out,
            r##"<g id="e{index}"><rect x="{}" y="{}" width="{}" height="{}" fill="#F3F6FF" stroke="#8AA4D8" stroke-width="1.5" stroke-dasharray="6 4"/>"##,
            fmt(r.x),
            fmt(r.y),
            fmt(r.w),
            fmt(r.h)
        );
        let sample = ph.sample_box();
        text_body_at(&mut out, r, &sample.paragraphs, &ctx.preamble, math, defaults, sample.valign, false);
        out.push_str("</g>");
    }
    out.push_str("</svg>\n");
    out
}

/// What every element of one render shares.
struct Ctx<'a> {
    deck: &'a Deck,
    math: &'a dyn MathRenderer,
    /// The slide's index in the deck, for the outline's highlight.
    slide_index: Option<usize>,
    defaults: TextDefaults,
    /// Whether videos and GIFs are emitted as playable HTML (for a web
    /// view) or as their poster (thumbnails, PDF).
    live: bool,
    /// The effects of the click being shown, with their start times.
    timing: Vec<Timed>,
    /// What every Typst document of the deck starts with (see
    /// [`Deck::typst_preamble`]), computed once per slide.
    preamble: String,
}

/// One element at a step: a `<g>` (with `id="e{index}"` for slide
/// elements) carrying its opacity and rotation.
fn element_body(out: &mut String, ctx: &Ctx, element: &Element, step: u32, index: Option<usize>) {
    let (deck, math, slide_index, defaults) = (ctx.deck, ctx.math, ctx.slide_index, &ctx.defaults);
    {
        let st = element.state_at(step);
        let r = &st.rect;
        match index {
            Some(i) => {
                let _ = write!(out, r#"<g id="e{i}""#);
            }
            None => out.push_str("<g"),
        }
        if st.opacity != 1.0 {
            let _ = write!(out, r#" opacity="{}""#, fmt(st.opacity));
        }
        // The timing of the step that brought the element to this state:
        // a presentation window transitions over it.
        if let Some(t) = index.and_then(|i| ctx.timing.iter().find(|t| t.element == i)) {
            let _ =
                write!(out, r#" style="transition-duration:{}s;transition-delay:{}s""#, fmt(t.duration), fmt(t.start));
        }
        if st.rotation != 0.0 {
            let _ = write!(
                out,
                r#" transform="rotate({} {} {})""#,
                fmt(st.rotation),
                fmt(r.x + r.w / 2.0),
                fmt(r.y + r.h / 2.0)
            );
        }
        out.push('>');
        // A step that changes the text color: every run takes it.
        let recolor = |paragraphs: &[Paragraph]| -> Vec<Paragraph> {
            let mut out = paragraphs.to_vec();
            if let Some(c) = st.color {
                for run in out.iter_mut().flat_map(|p| p.runs.iter_mut()) {
                    run.color = Some(c);
                }
            }
            out
        };
        match element {
            Element::Text(t) => {
                shape_body(out, r, ShapeKind::Rectangle, st.fill.or(t.fill), t.stroke);
                // A placeholder's prefix, before the slide's own text.
                let prefix =
                    t.placeholder.as_deref().and_then(|n| ctx.slide_index.and_then(|i| deck.placeholder_prefix(i, n)));
                match prefix {
                    Some(p) => text_body_at(
                        out,
                        r,
                        &recolor(&crate::text::with_prefix(&t.paragraphs, &p)),
                        &ctx.preamble,
                        math,
                        defaults,
                        t.valign,
                        t.autofit,
                    ),
                    None => text_body_at(
                        out,
                        r,
                        &recolor(&t.paragraphs),
                        &ctx.preamble,
                        math,
                        defaults,
                        t.valign,
                        t.autofit,
                    ),
                }
            }
            Element::Image(i) => image_body(out, r, i, index),
            Element::Media(m) => media_body(out, r, m, ctx.live),
            Element::Shape(s) if s.kind == ShapeKind::Path => {
                path_body(out, r, s, st.fill.or(s.fill));
                text_body_at(out, r, &recolor(&s.paragraphs), &ctx.preamble, math, defaults, s.valign, s.autofit);
            }
            Element::Shape(s) => {
                shape_body_flipped(out, r, s.kind, st.fill.or(s.fill), s.stroke, s.flip, s.reverse);
                text_body_at(out, r, &recolor(&s.paragraphs), &ctx.preamble, math, defaults, s.valign, s.autofit);
            }
            Element::Math(m) => match st.color {
                // A formula's color is its own `color`.
                Some(c) => math_body(out, r, &MathBlock { color: Some(c), ..m.clone() }, &ctx.preamble, math, defaults),
                None => math_body(out, r, m, &ctx.preamble, math, defaults),
            },
            Element::Figure(f) => figure_body(out, r, f, &ctx.preamble, math, defaults),
            Element::Table(t) => table_body(out, r, t, deck, ctx),
            Element::Group(g) => {
                // The group's movement and scaling at this step, as a transform
                // of the children drawn at their base positions.
                let (sx, sy) = (
                    if g.rect.w > 0.0 { r.w / g.rect.w } else { 1.0 },
                    if g.rect.h > 0.0 { r.h / g.rect.h } else { 1.0 },
                );
                let moved = (r.x - g.rect.x).abs() > 1e-9
                    || (r.y - g.rect.y).abs() > 1e-9
                    || (sx - 1.0).abs() > 1e-9
                    || (sy - 1.0).abs() > 1e-9;
                if moved {
                    let _ = write!(
                        out,
                        r#"<g transform="translate({} {}) scale({} {}) translate({} {})">"#,
                        fmt(r.x),
                        fmt(r.y),
                        fmt(sx),
                        fmt(sy),
                        fmt(-g.rect.x),
                        fmt(-g.rect.y)
                    );
                }
                for child in &g.children {
                    element_body(out, ctx, child, step, None);
                }
                if moved {
                    out.push_str("</g>");
                }
            }
            Element::Outline(o) => {
                let paragraphs = deck.outline_paragraphs(slide_index, o);
                if paragraphs.is_empty() {
                    let hint = Paragraph {
                        runs: vec![Run {
                            text: "Outline: no sections yet".into(),
                            color: Some(Color::rgb(0x88, 0x88, 0x88)),
                            size: o.size,
                            ..Default::default()
                        }],
                        ..Default::default()
                    };
                    text_body(out, r, &[hint], &ctx.preamble, math, defaults);
                } else {
                    text_body(out, r, &paragraphs, &ctx.preamble, math, defaults);
                }
            }
        }
        out.push_str("</g>");
    }
}

/// A video or GIF. Live: a `<foreignObject>` holding a `<video>` or an
/// `<img>` with `data-` attributes the web view drives (`src` paths are
/// deck-relative, like image hrefs), plus a play button when playback
/// waits for a click. Still: the poster, or a dark box with a play glyph.
fn media_body(out: &mut String, r: &Rect, m: &Media, live: bool) {
    let (x, y, w, h) = (fmt(r.x), fmt(r.y), fmt(r.w), fmt(r.h));
    if live {
        let play = match m.play {
            Play::OnAppear => "appear",
            Play::Button => "button",
        };
        let common = format!(
            r#"data-media="{}" data-play="{play}" data-loop="{}" data-duration="{}" data-poster="{}" data-sound="{}" style="width:100%;height:100%;object-fit:contain;display:block""#,
            escape(&m.src),
            u8::from(m.looping),
            m.duration.map(fmt).unwrap_or_default(),
            m.poster.as_deref().map(escape).unwrap_or_default(),
            u8::from(m.sound)
        );
        let _ = write!(out, r#"<foreignObject x="{x}" y="{y}" width="{w}" height="{h}">"#);
        if m.is_gif() {
            let _ = write!(out, r#"<img xmlns="http://www.w3.org/1999/xhtml" {common} alt=""/>"#);
        } else {
            let _ = write!(
                out,
                r#"<video xmlns="http://www.w3.org/1999/xhtml" {common} preload="auto" playsinline="playsinline"{}{}></video>"#,
                if m.looping { " loop=\"loop\"" } else { "" },
                if m.sound { "" } else { " muted=\"muted\"" }
            );
        }
        out.push_str("</foreignObject>");
        if m.play == Play::Button {
            play_glyph(out, r, true);
        }
    } else {
        match &m.poster {
            Some(poster) => {
                let _ = write!(
                    out,
                    r#"<image x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet" xlink:href="{}"/>"#,
                    escape(poster)
                );
            }
            None => {
                let _ = write!(out, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#202830"/>"##);
            }
        }
        play_glyph(out, r, false);
    }
}

/// A round play button centered in `r`; clickable in the web view.
fn play_glyph(out: &mut String, r: &Rect, clickable: bool) {
    let radius = (r.w.min(r.h) * 0.12).clamp(8.0, 40.0);
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let class = if clickable { r#" class="media-play" style="cursor:pointer""# } else { "" };
    let _ = write!(
        out,
        r##"<g{class}><circle cx="{}" cy="{}" r="{}" fill="#000" fill-opacity="0.55" stroke="#fff" stroke-width="2"/><path d="M{} {}L{} {}L{} {}Z" fill="#fff"/></g>"##,
        fmt(cx),
        fmt(cy),
        fmt(radius),
        fmt(cx - radius * 0.35),
        fmt(cy - radius * 0.5),
        fmt(cx - radius * 0.35),
        fmt(cy + radius * 0.5),
        fmt(cx + radius * 0.55),
        fmt(cy)
    );
}

/// An image filling its rect, cropped and clipped to its mask. The crop
/// scales the full image up so that the kept part fills the rect; the
/// mask is a `<clipPath>` with a unique id per element.
fn image_body(out: &mut String, r: &Rect, i: &Image, index: Option<usize>) {
    let c = i.crop.clamped();
    let (kw, kh) = ((1.0 - c.left - c.right).max(0.05), (1.0 - c.top - c.bottom).max(0.05));
    let full_w = r.w / kw;
    let full_h = r.h / kh;
    let x = r.x - c.left * full_w;
    let y = r.y - c.top * full_h;
    let clip_id =
        format!("clip-{}-{}", index.map(|i| i.to_string()).unwrap_or_else(|| "l".into()), (r.x * 7.0 + r.y) as i64);
    let clip = match i.mask {
        Mask::Rectangle if c.is_none() => None,
        Mask::Rectangle => {
            Some(format!(r#"<rect x="{}" y="{}" width="{}" height="{}"/>"#, fmt(r.x), fmt(r.y), fmt(r.w), fmt(r.h)))
        }
        Mask::Ellipse => Some(format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}"/>"#,
            fmt(r.x + r.w / 2.0),
            fmt(r.y + r.h / 2.0),
            fmt(r.w / 2.0),
            fmt(r.h / 2.0)
        )),
        Mask::RoundedRectangle { radius } => {
            let rad = radius.clamp(0.0, 0.5) * r.w.min(r.h);
            Some(format!(
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}"/>"#,
                fmt(r.x),
                fmt(r.y),
                fmt(r.w),
                fmt(r.h),
                fmt(rad)
            ))
        }
    };
    if let Some(shape) = &clip {
        let _ = write!(out, r#"<clipPath id="{clip_id}">{shape}</clipPath>"#);
    }
    // A mirrored image: scaled by -1 about the box's center, inside the clip.
    let mirror = if i.mirror_h || i.mirror_v {
        let (sx, sy) = (if i.mirror_h { -1.0 } else { 1.0 }, if i.mirror_v { -1.0 } else { 1.0 });
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        format!(
            r#" transform="translate({} {}) scale({sx} {sy}) translate({} {})""#,
            fmt(cx),
            fmt(cy),
            fmt(-cx),
            fmt(-cy)
        )
    } else {
        String::new()
    };
    if clip.is_some() {
        let _ = write!(out, r#"<g clip-path="url(#{clip_id})">"#);
    }
    let _ = write!(
        out,
        r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" xlink:href="{}"{mirror}/>"#,
        fmt(x),
        fmt(y),
        fmt(full_w),
        fmt(full_h),
        escape(&i.src),
    );
    if clip.is_some() {
        out.push_str("</g>");
    }
}

/// A formula, centered in its box: rendered glyphs when a math renderer
/// succeeds, scaled down to fit when larger than the box; otherwise its
/// source in a monospace font, tagged with `data-math`.
fn math_body(
    out: &mut String,
    r: &Rect,
    m: &MathBlock,
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
) {
    let size = m.size.or(defaults.size).unwrap_or(DEFAULT_FONT_SIZE);
    let color_value = m.color.or(defaults.color).unwrap_or(Color::BLACK);
    if let Some(img) = math.render_math(preamble, &m.source, size, color_value) {
        if img.width > 0.0 && img.height > 0.0 {
            let scale = (r.w / img.width).min(r.h / img.height).min(1.0);
            let (w, h) = (img.width * scale, img.height * scale);
            let _ = write!(
                out,
                r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="0 0 {} {}" data-math="rendered">{}</svg>"#,
                fmt(r.x + (r.w - w) / 2.0),
                fmt(r.y + (r.h - h) / 2.0),
                fmt(w),
                fmt(h),
                fmt(img.width),
                fmt(img.height),
                img.content
            );
            return;
        }
    }
    let color = color_value.to_hex();
    let _ = write!(
        out,
        r#"<text x="{}" y="{}" font-size="{}" font-family="monospace" fill="{color}" text-anchor="middle" dominant-baseline="middle" data-math="source">{}</text>"#,
        fmt(r.x + r.w / 2.0),
        fmt(r.y + r.h / 2.0),
        fmt(size),
        escape(&m.source)
    );
}

/// A table: cell fills (the header on the theme's accent), the cells'
/// texts typeset in their boxes, then the grid lines over them.
fn table_body(out: &mut String, r: &Rect, t: &Table, deck: &Deck, ctx: &Ctx) {
    let columns = t.column_count();
    if t.rows.is_empty() || columns == 0 {
        return;
    }
    let theme = ctx.slide_index.and_then(|i| deck.slides.get(i)).map(|s| deck.theme_of(s)).unwrap_or_default();
    let accent = theme.accent.unwrap_or(Color::rgb(0x3F, 0x74, 0xE0));
    let mut defaults = ctx.defaults.clone();
    defaults.size = t.size.or(defaults.size);
    for (i, row) in t.rows.iter().enumerate() {
        let header = t.header && i == 0;
        for (j, cell) in row.iter().enumerate() {
            if t.covered(i, j) {
                continue;
            }
            let c = t.span_rect(r, i, j);
            if let Some(fill) = cell.fill.or(header.then_some(accent)) {
                let _ = write!(
                    out,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
                    fmt(c.x),
                    fmt(c.y),
                    fmt(c.w),
                    fmt(c.h),
                    fill.to_hex()
                );
            }
            text_body(out, &c, &t.display_paragraphs(i, j), &ctx.preamble, ctx.math, &defaults);
        }
    }
    if let Some(s) = t.stroke {
        // Each drawn cell's outline, so that merged cells have no rule inside.
        let mut d = String::new();
        for (i, row) in t.rows.iter().enumerate() {
            for j in 0..row.len() {
                if t.covered(i, j) {
                    continue;
                }
                let c = t.span_rect(r, i, j);
                let _ = write!(d, "M{} {}H{}V{}H{}Z", fmt(c.x), fmt(c.y), fmt(c.x + c.w), fmt(c.y + c.h), fmt(c.x));
            }
        }
        let _ =
            write!(out, r#"<path d="{d}" fill="none" stroke="{}" stroke-width="{}"/>"#, s.color.to_hex(), fmt(s.width));
    }
}

/// A figure: its typeset page, as wide as the box, scaled down to fit the
/// box's height; without a typesetter, or on an error, a dashed box
/// with the message.
fn figure_body(
    out: &mut String,
    r: &Rect,
    f: &Figure,
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
) {
    if let Some(img) = math.render_figure(preamble, &f.source, r.w.max(1.0), defaults) {
        if img.width > 0.0 && img.height > 0.0 {
            let scale = (r.w / img.width).min(r.h / img.height).min(1.0);
            let (w, h) = (img.width * scale, img.height * scale);
            let _ = write!(
                out,
                r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="0 0 {} {}" data-figure="rendered">{}</svg>"#,
                fmt(r.x + (r.w - w) / 2.0),
                fmt(r.y + (r.h - h) / 2.0),
                fmt(w),
                fmt(h),
                fmt(img.width),
                fmt(img.height),
                img.content
            );
            return;
        }
    }
    let message = math
        .figure_error(preamble, &f.source, r.w.max(1.0), defaults)
        .unwrap_or_else(|| "figure (needs the Typst engine)".to_string());
    let _ = write!(
        out,
        r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#FFF6F6" stroke="#C06060" stroke-dasharray="6 4"/><text x="{}" y="{}" font-size="12" font-family="monospace" fill="#A04040" text-anchor="middle" dominant-baseline="middle" data-figure="error">{}</text>"##,
        fmt(r.x),
        fmt(r.y),
        fmt(r.w),
        fmt(r.h),
        fmt(r.x + r.w / 2.0),
        fmt(r.y + r.h / 2.0),
        escape(message.lines().next().unwrap_or("").chars().take(80).collect::<String>().as_str())
    );
}

fn shape_body(out: &mut String, r: &Rect, kind: ShapeKind, fill: Option<Color>, stroke: Option<Stroke>) {
    shape_body_flipped(out, r, kind, fill, stroke, false, false)
}

/// A shape; `flip` turns a line or arrow to run bottom-left to top-right,
/// `reverse` puts an arrow's head at its start.
fn shape_body_flipped(
    out: &mut String,
    r: &Rect,
    kind: ShapeKind,
    fill: Option<Color>,
    stroke: Option<Stroke>,
    flip: bool,
    reverse: bool,
) {
    if fill.is_none() && stroke.is_none() {
        return;
    }
    if matches!(kind, ShapeKind::Line | ShapeKind::Arrow) {
        let s = stroke.unwrap_or(Stroke { color: fill.unwrap_or(Color::BLACK), width: 1.0 });
        let (x1, y1, x2, y2) = if flip { (r.x, r.y + r.h, r.x + r.w, r.y) } else { (r.x, r.y, r.x + r.w, r.y + r.h) };
        let (x1, y1, x2, y2) = if reverse { (x2, y2, x1, y1) } else { (x1, y1, x2, y2) };
        let color = s.color.to_hex();
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        // The arrowhead: a triangle 4 strokes long and 3 wide (at least
        // 8 by 6 points); the line stops at its base.
        let head = if kind == ShapeKind::Arrow { (s.width * 4.0).max(8.0).min(len) } else { 0.0 };
        let (ux, uy) = (dx / len, dy / len);
        let (bx, by) = (x2 - ux * head, y2 - uy * head);
        let _ = write!(
            out,
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}" stroke-width="{}"/>"#,
            fmt(x1),
            fmt(y1),
            fmt(bx),
            fmt(by),
            fmt(s.width)
        );
        if head > 0.0 {
            let half = head * 0.375;
            let _ = write!(
                out,
                r#"<path d="M{} {}L{} {}L{} {}Z" fill="{color}"/>"#,
                fmt(x2),
                fmt(y2),
                fmt(bx - uy * half),
                fmt(by + ux * half),
                fmt(bx + uy * half),
                fmt(by - ux * half)
            );
        }
        return;
    }
    let fill = fill.map(Color::to_hex).unwrap_or_else(|| "none".into());
    let (sc, sw) = stroke.map(|s| (s.color.to_hex(), s.width)).unwrap_or_else(|| ("none".into(), 0.0));
    let style = format!(r#"fill="{fill}" stroke="{sc}" stroke-width="{}""#, fmt(sw));
    let _ = match kind {
        ShapeKind::Rectangle => write!(
            out,
            r#"<rect x="{}" y="{}" width="{}" height="{}" {style}/>"#,
            fmt(r.x),
            fmt(r.y),
            fmt(r.w),
            fmt(r.h)
        ),
        ShapeKind::Ellipse => write!(
            out,
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {style}/>"#,
            fmt(r.x + r.w / 2.0),
            fmt(r.y + r.h / 2.0),
            fmt(r.w / 2.0),
            fmt(r.h / 2.0)
        ),
        ShapeKind::Line | ShapeKind::Arrow | ShapeKind::Path => Ok(()),
    };
}

/// The SVG path data of a path shape in box `r`: lines between corners,
/// cubic Béziers where a node has a handle, `Z` when closed.
pub fn path_data(shape: &Shape, r: &Rect) -> String {
    let pts = shape.path_points(r);
    let Some(first) = pts.first() else { return String::new() };
    let mut d = format!("M{} {}", fmt(first.x), fmt(first.y));
    let segment = |d: &mut String, a: &PathNode, b: &PathNode| {
        if a.handle_out.is_none() && b.handle_in.is_none() {
            let _ = write!(d, "L{} {}", fmt(b.x), fmt(b.y));
        } else {
            let (ox, oy) = a.handle_out.unwrap_or((0.0, 0.0));
            let (ix, iy) = b.handle_in.unwrap_or((0.0, 0.0));
            let _ = write!(
                d,
                "C{} {} {} {} {} {}",
                fmt(a.x + ox),
                fmt(a.y + oy),
                fmt(b.x + ix),
                fmt(b.y + iy),
                fmt(b.x),
                fmt(b.y)
            );
        }
    };
    for w in pts.windows(2) {
        segment(&mut d, &w[0], &w[1]);
    }
    if shape.closed && pts.len() > 1 {
        segment(&mut d, &pts[pts.len() - 1], &pts[0]);
        d.push('Z');
    }
    d
}

/// A path shape: filled only when closed.
fn path_body(out: &mut String, r: &Rect, shape: &Shape, fill: Option<Color>) {
    let fill = fill.filter(|_| shape.closed).map(Color::to_hex).unwrap_or_else(|| "none".into());
    let (sc, sw) = match shape.stroke {
        Some(s) => (s.color.to_hex(), s.width),
        // A path without a stroke or a fill would be invisible: a thin line.
        None if fill == "none" => ("#000000".to_string(), 1.0),
        None => ("none".to_string(), 0.0),
    };
    let _ = write!(
        out,
        r#"<path d="{}" fill="{fill}" stroke="{sc}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round"/>"#,
        path_data(shape, r),
        fmt(sw)
    );
}

/// Text in a box, from its top: see [`text_body_at`].
fn text_body(
    out: &mut String,
    r: &Rect,
    paragraphs: &[Paragraph],
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
) {
    text_body_at(out, r, paragraphs, preamble, math, defaults, VAlign::Top, false)
}

/// The height text takes in a column `width` wide: typeset, else estimated.
fn text_height(
    paragraphs: &[Paragraph],
    width: f64,
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
) -> f64 {
    if let Some(img) = math.render_text(preamble, paragraphs, width, defaults) {
        if img.height > 0.0 {
            return img.height;
        }
    }
    let r = Rect::new(0.0, 0.0, width + 2.0 * PADDING, 0.0);
    text_estimate(&mut String::new(), &r, paragraphs, defaults)
}

/// Paragraphs and defaults with every text size times `s`.
pub fn scaled_text(paragraphs: &[Paragraph], defaults: &TextDefaults, s: f64) -> (Vec<Paragraph>, TextDefaults) {
    let base = defaults.size.unwrap_or(DEFAULT_FONT_SIZE);
    let mut out = paragraphs.to_vec();
    for run in out.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        run.size = Some(run.size.unwrap_or(base) * s);
    }
    (out, TextDefaults { size: Some(base * s), ..defaults.clone() })
}

/// The scale (at most 1) at which text fits box `r` (PowerPoint's "shrink
/// text on overflow"): 1 when it fits as it is, else the largest of a few
/// tries that fits, down to a quarter.
pub fn fit_scale(
    r: &Rect,
    paragraphs: &[Paragraph],
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
) -> f64 {
    if paragraphs.iter().all(|p| p.text().is_empty()) {
        return 1.0;
    }
    let width = (r.w - 2.0 * PADDING).max(1.0);
    let room = (r.h - 2.0 * PADDING).max(1.0);
    let height = |s: f64| {
        let (p, d) = scaled_text(paragraphs, defaults, s);
        text_height(&p, width, preamble, math, &d)
    };
    let full = height(1.0);
    if full <= room {
        return 1.0;
    }
    // Wrapped text shrinks about with the square of the scale: start there,
    // then halve the interval between a fitting and a too large scale.
    let (mut lo, mut hi) = (0.25, 1.0);
    let guess = (room / full).sqrt().clamp(lo, hi);
    if height(guess) <= room {
        lo = guess
    } else {
        hi = guess
    }
    for _ in 0..4 {
        let mid = (lo + hi) / 2.0;
        if height(mid) <= room {
            lo = mid
        } else {
            hi = mid
        }
    }
    // Whole percents, as PowerPoint stores them.
    (lo * 100.0).floor() / 100.0
}

/// How far below the box's top inset text `height` tall starts, for
/// `valign`: a share of the free height (negative when the text overflows
/// a middle or bottom aligned box, which then overflows both ways or up,
/// as in PowerPoint).
pub fn valign_offset(r: &Rect, height: f64, valign: VAlign) -> f64 {
    (r.h - 2.0 * PADDING - height) * valign.fraction()
}

/// Text in a box: typeset by the renderer when it can, nested as an inner
/// `<svg>` at the box's left inset and at the height `valign` gives; else
/// the estimate below.
#[allow(clippy::too_many_arguments)]
fn text_body_at(
    out: &mut String,
    r: &Rect,
    paragraphs: &[Paragraph],
    preamble: &str,
    math: &dyn MathRenderer,
    defaults: &TextDefaults,
    valign: VAlign,
    autofit: bool,
) {
    if paragraphs.iter().all(|p| p.text().is_empty()) {
        return;
    }
    // Shrunk to fit, when the box asks for it and the text overflows.
    let shrunk;
    let (paragraphs, defaults) = match autofit.then(|| fit_scale(r, paragraphs, preamble, math, defaults)) {
        Some(s) if s < 1.0 => {
            shrunk = scaled_text(paragraphs, defaults, s);
            (&shrunk.0[..], &shrunk.1)
        }
        _ => (paragraphs, defaults),
    };
    let width = (r.w - 2.0 * PADDING).max(1.0);
    if let Some(img) = math.render_text(preamble, paragraphs, width, defaults) {
        if img.width > 0.0 && img.height > 0.0 {
            let _ = write!(
                out,
                r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="0 0 {} {}" overflow="visible" data-text="typeset">{}</svg>"#,
                fmt(r.x + PADDING),
                fmt(r.y + PADDING + valign_offset(r, img.height, valign)),
                fmt(img.width),
                fmt(img.height),
                fmt(img.width),
                fmt(img.height),
                img.content
            );
            return;
        }
    }
    if valign == VAlign::Top {
        text_estimate(out, r, paragraphs, defaults);
        return;
    }
    let mut body = String::new();
    let height = text_estimate(&mut body, r, paragraphs, defaults);
    let _ = write!(out, r#"<g transform="translate(0 {})">{body}</g>"#, fmt(valign_offset(r, height, valign)));
}

/// One `<text>` per line, wrapped on an estimated glyph width; returns the
/// height used.
fn text_estimate(out: &mut String, r: &Rect, paragraphs: &[Paragraph], defaults: &TextDefaults) -> f64 {
    let mut y = r.y + PADDING;
    let width = (r.w - 2.0 * PADDING).max(1.0);
    for p in paragraphs {
        let size = p.runs.iter().filter_map(|r| r.size).fold(0.0, f64::max);
        let size = if size > 0.0 { size } else { defaults.size.unwrap_or(DEFAULT_FONT_SIZE) };
        let indent = p.bullet.map(|level| (level as f64 + 1.0) * size).unwrap_or(0.0);
        let (anchor, x) = match p.align {
            Align::Left | Align::Justify => ("start", r.x + PADDING + indent),
            Align::Center => ("middle", r.x + r.w / 2.0),
            Align::Right => ("end", r.x + r.w - PADDING),
        };
        let lines = wrap(&p.runs, (width - indent) / (size * GLYPH_WIDTH));
        for (i, line) in lines.iter().enumerate() {
            y += size;
            let _ =
                write!(out, r#"<text x="{}" y="{}" font-size="{}" text-anchor="{anchor}">"#, fmt(x), fmt(y), fmt(size));
            if i == 0 {
                if let Some(level) = p.bullet {
                    let bx = r.x + PADDING + level as f64 * size;
                    let _ = write!(out, r#"<tspan x="{}">•</tspan><tspan x="{}">"#, fmt(bx), fmt(x));
                } else {
                    out.push_str("<tspan>");
                }
            } else {
                out.push_str("<tspan>");
            }
            for (run, text) in line {
                let mut attrs = String::new();
                if run.bold {
                    attrs.push_str(r#" font-weight="bold""#);
                }
                if run.italic {
                    attrs.push_str(r#" font-style="italic""#);
                }
                if let Some(s) = run.size {
                    let _ = write!(attrs, r#" font-size="{}""#, fmt(s));
                }
                if let Some(c) = run.color.or(defaults.color) {
                    let _ = write!(attrs, r#" fill="{}""#, c.to_hex());
                }
                if let Some(f) = run.font.as_ref().or(defaults.font.as_ref()) {
                    let _ = write!(attrs, r#" font-family="{}""#, escape(f));
                }
                if run.math {
                    attrs.push_str(r#" font-family="monospace" data-math="source""#);
                }
                let _ = write!(out, r#"<tspan xml:space="preserve"{attrs}>{}</tspan>"#, escape(text));
            }
            out.push_str("</tspan></text>");
            y += size * (LINE_HEIGHT - 1.0);
        }
        if lines.is_empty() {
            y += size * LINE_HEIGHT;
        }
    }
    y - r.y - PADDING
}

/// Splits runs into lines of at most `max_chars` characters, breaking at
/// spaces. Each line is a list of (run, text slice).
fn wrap(runs: &[Run], max_chars: f64) -> Vec<Vec<(&Run, String)>> {
    let max = max_chars.floor().max(1.0) as usize;
    let mut lines: Vec<Vec<(&Run, String)>> = vec![];
    let mut line: Vec<(&Run, String)> = vec![];
    let mut len = 0usize;
    for run in runs {
        for (i, word) in run.text.split(' ').enumerate() {
            let sep = if i > 0 && len > 0 { 1 } else { 0 };
            let wlen = word.chars().count();
            if len > 0 && len + sep + wlen > max {
                lines.push(std::mem::take(&mut line));
                len = 0;
            }
            if word.is_empty() && len > 0 && i > 0 {
                push(&mut line, run, " ");
                len += 1;
                continue;
            }
            let piece = if len > 0 && i > 0 { format!(" {word}") } else { word.to_string() };
            len += piece.chars().count();
            push(&mut line, run, &piece);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn push<'a>(line: &mut Vec<(&'a Run, String)>, run: &'a Run, text: &str) {
    if let Some((last, s)) = line.last_mut() {
        if std::ptr::eq(*last, run) {
            s.push_str(text);
            return;
        }
    }
    line.push((run, text.to_string()));
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Formats a number without trailing zeros.
fn fmt(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e12 {
        format!("{}", v as i64)
    } else {
        format!("{:.2}", v).trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn placeholder_prefixes_come_before_the_text() {
        let mut deck = Deck::new("t");
        deck.layouts.push(Layout {
            name: "L".into(),
            placeholders: vec![Placeholder {
                name: "title".into(),
                prefix: "Part {{slide}}: ".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut title = TextBox::plain(Rect::new(0.0, 0.0, 400.0, 50.0), "Waves");
        title.placeholder = Some("title".into());
        deck.slides.push(Slide {
            layout: Some("L".into()),
            elements: vec![Element::Text(title)],
            ..Default::default()
        });
        let svg = render_slide(&deck, &deck.slides[0]);
        assert!(svg.contains("Part 1: ") && svg.contains("Waves"), "{svg}");
        let baked = deck.with_prefixes();
        let Element::Text(t) = &baked.slides[0].elements[0] else { unreachable!() };
        assert_eq!(t.text(), "Part 1: Waves", "the exports get the text as drawn");
        let Element::Text(own) = &deck.slides[0].elements[0] else { unreachable!() };
        assert_eq!(own.text(), "Waves", "the slide keeps only its own text");
    }

    #[test]
    fn steps_of_a_click_start_with_or_after_the_previous() {
        let el = |steps: Vec<Step>| Element::Text(TextBox { steps, ..Default::default() });
        let step = |trigger, seq, duration, delay| Step { trigger, seq, duration, delay, ..Step::appear(1) };
        let slide = Slide {
            elements: vec![
                el(vec![step(Trigger::After, 2, 1.0, 0.5)]),
                el(vec![step(Trigger::With, 0, 2.0, 0.0)]),
                el(vec![step(Trigger::With, 1, 0.5, 0.25)]),
            ],
            ..Default::default()
        };
        let order = slide.click_order(1);
        assert_eq!(order.iter().map(|t| t.element).collect::<Vec<_>>(), [1, 2, 0], "by seq");
        assert_eq!(
            order.iter().map(|t| t.start).collect::<Vec<_>>(),
            [0.0, 0.25, 2.5],
            "with, with + delay, after the longest + delay"
        );
        let mut deck = Deck::new("t");
        deck.slides.push(slide);
        let still = render_step_still(&deck, &deck.slides[0], 1, &NoMath);
        assert!(!still.contains("transition-delay"), "stills carry no timing");
        let live = render_step_with(&deck, &deck.slides[0], 1, &NoMath);
        assert!(live.contains(r#"<g id="e0" style="transition-duration:1s;transition-delay:2.5s""#), "{live}");
    }

    #[test]
    fn paths_draw_lines_and_curves_and_close() {
        let nodes = [
            PathNode { x: 100.0, y: 100.0, ..Default::default() },
            PathNode { x: 300.0, y: 100.0, handle_out: Some((0.0, 100.0)), ..Default::default() },
            PathNode { x: 300.0, y: 300.0, handle_in: Some((0.0, -50.0)), ..Default::default() },
        ];
        let mut shape = Shape::path_from_points(&nodes, false);
        assert_eq!(shape.rect, Rect::new(100.0, 100.0, 200.0, 200.0), "the box of nodes and handles");
        assert_eq!(path_data(&shape, &shape.rect), "M100 100L300 100C300 200 300 250 300 300");
        assert_eq!(shape.path_points(&shape.rect), nodes, "back to points");
        shape.closed = true;
        assert!(path_data(&shape, &shape.rect).ends_with("L100 100Z"));
        let moved = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert!(path_data(&shape, &moved).starts_with("M0 0L100 0C100 50"), "it follows its box");
        let mut e = Element::Shape(shape);
        e.mirror(true);
        let Element::Shape(m) = &e else { unreachable!() };
        assert_eq!((m.path[0].x, m.path[1].x), (1.0, 0.0));
    }

    use super::*;

    #[test]
    fn renders_text_image_and_shapes() {
        let mut deck = Deck::new("t");
        let mut slide = Slide { background: Some(Color::rgb(0, 0, 0)), ..Default::default() };
        let mut tb = TextBox::plain(Rect::new(10.0, 10.0, 500.0, 100.0), "Hello <world>");
        tb.paragraphs[0].runs[0].bold = true;
        slide.elements.push(Element::Text(tb));
        slide.elements.push(Element::Image(Image {
            rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            src: "assets/a.png".into(),
            ..Default::default()
        }));
        slide.elements.push(Element::Shape(Shape {
            rect: Rect::new(1.0, 2.0, 3.0, 4.0),
            kind: ShapeKind::Ellipse,
            fill: Some(Color::WHITE),
            ..Default::default()
        }));
        deck.slides.push(slide);
        let svg = render_slide(&deck, &deck.slides[0]);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains(r##"fill="#000000""##));
        assert!(svg.contains("Hello &lt;world&gt;"));
        assert!(svg.contains(r#"font-weight="bold""#));
        assert!(svg.contains(r#"xlink:href="assets/a.png""#));
        assert!(svg.contains(r#"<ellipse cx="2.5" cy="4" rx="1.5" ry="2""#));
    }

    #[test]
    fn layout_is_drawn_under_the_slide() {
        let mut deck = Deck::new("t");
        deck.layouts.push(Layout {
            name: "L".into(),
            background: Some(Color::rgb(1, 2, 3)),
            elements: vec![Element::Shape(Shape {
                rect: Rect::new(0.0, 500.0, 960.0, 40.0),
                fill: Some(Color::BLACK),
                ..Default::default()
            })],
            ..Default::default()
        });
        deck.slides.push(Slide {
            layout: Some("L".into()),
            elements: vec![Element::Text(TextBox::plain(Rect::new(0.0, 0.0, 10.0, 10.0), "x"))],
            ..Default::default()
        });
        deck.slides.push(Slide { layout: Some("missing".into()), ..Default::default() });
        let svg = render_slide(&deck, &deck.slides[0]);
        let layout_at = svg.find(r#"<g id="layout">"#).expect("layout group");
        let slide_at = svg.find(r#"<g id="e0">"#).expect("slide group");
        assert!(layout_at < slide_at);
        assert!(svg.contains(r##"fill="#010203""##), "layout background");
        let svg = render_slide(&deck, &deck.slides[1]);
        assert!(!svg.contains("layout"), "unknown layout is ignored");
        assert!(svg.contains(r##"fill="#FFFFFF""##));
    }

    #[test]
    fn layout_variables_follow_the_slide() {
        let mut deck = Deck::new("t");
        deck.layouts.push(Layout {
            name: "L".into(),
            elements: vec![Element::Text(TextBox::plain(
                Rect::new(0.0, 500.0, 400.0, 30.0),
                "{{section}} {{slide}}/{{slides}}",
            ))],
            ..Default::default()
        });
        deck.slides.push(Slide { layout: Some("L".into()), section: Some("Intro".into()), ..Default::default() });
        deck.slides.push(Slide { layout: Some("L".into()), ..Default::default() });
        let first = render_slide(&deck, &deck.slides[0]);
        let second = render_slide(&deck, &deck.slides[1]);
        assert!(first.contains("Intro 1/2"), "{first}");
        assert!(second.contains("Intro 2/2"), "{second}");
        let copy = deck.slides[1].clone();
        let stand_in = render_copy_with(&deck, 1, &copy, 0, &NoMath);
        assert!(stand_in.contains("Intro 2/2"), "a copy takes the variables of its slide: {stand_in}");
        let editor = render_layout(&deck, &deck.layouts[0], &NoMath);
        assert!(editor.contains("{{section}}"), "the layout editor shows the variables themselves");
    }

    #[test]
    fn groups_render_their_children_under_one_state() {
        let mut deck = Deck::new("t");
        let mut g = Group::of(vec![
            Element::Shape(Shape {
                rect: Rect::new(10.0, 10.0, 20.0, 20.0),
                fill: Some(Color::BLACK),
                ..Default::default()
            }),
            Element::Shape(Shape {
                rect: Rect::new(50.0, 10.0, 20.0, 20.0),
                fill: Some(Color::WHITE),
                ..Default::default()
            }),
        ]);
        g.steps = vec![
            Step::disappear(0),
            Step::appear(1),
            Step { at: 2, set: Overrides { x: Some(110.0), ..Default::default() }, ..Default::default() },
        ];
        deck.slides.push(Slide { elements: vec![Element::Group(g)], ..Default::default() });
        let s0 = render_step(&deck, &deck.slides[0], 0);
        assert!(s0.contains(r#"<g id="e0" opacity="0">"#), "the whole group fades: {s0}");
        assert_eq!(s0.matches("<rect ").count(), 3, "background + two children");
        let s2 = render_step(&deck, &deck.slides[0], 2);
        assert!(s2.contains(r#"transform="translate(110 10) scale(1 1) translate(-10 -10)""#), "moved as one: {s2}");
    }

    #[test]
    fn renders_steps_and_math() {
        let mut deck = Deck::new("t");
        let mut shape = Shape { rect: Rect::new(0.0, 0.0, 10.0, 10.0), fill: Some(Color::BLACK), ..Default::default() };
        shape.steps.push(Step::disappear(0));
        shape.steps.push(Step::appear(1));
        shape.steps.push(Step {
            at: 2,
            set: Overrides { rotation: Some(45.0), ..Default::default() },
            ..Default::default()
        });
        let math = MathBlock { rect: Rect::new(0.0, 0.0, 100.0, 50.0), source: "a < b".into(), ..Default::default() };
        deck.slides.push(Slide { elements: vec![Element::Shape(shape), Element::Math(math)], ..Default::default() });
        let slide = &deck.slides[0];
        let s0 = render_step(&deck, slide, 0);
        assert!(s0.contains(r#"<g id="e0" opacity="0">"#), "{s0}");
        let s1 = render_step(&deck, slide, 1);
        assert!(s1.contains(r#"<g id="e0""#));
        let s2 = render_slide(&deck, slide);
        assert!(s2.contains(r#"transform="rotate(45 5 5)""#), "{s2}");
        assert!(s2.contains(r#"data-math="source">a &lt; b</text>"#));
    }

    struct FakeMath;
    impl MathRenderer for FakeMath {
        fn render_math(&self, preamble: &str, source: &str, size: f64, _: Color) -> Option<MathImage> {
            Some(MathImage { content: format!("<path d=\"{preamble}{source}\"/>"), width: size * 10.0, height: size })
        }
        fn render_text(&self, _: &str, paragraphs: &[Paragraph], width: f64, _: &TextDefaults) -> Option<MathImage> {
            Some(MathImage { content: format!("<path d=\"{}\"/>", paragraphs[0].text()), width, height: 30.0 })
        }
    }

    #[test]
    fn typeset_text_is_nested_at_the_box_inset() {
        let mut deck = Deck::new("t");
        deck.slides.push(Slide {
            elements: vec![Element::Text(TextBox::plain(Rect::new(100.0, 50.0, 400.0, 200.0), "Hello"))],
            ..Default::default()
        });
        let svg = render_step_with(&deck, &deck.slides[0], 0, &FakeMath);
        assert!(svg.contains(r#"<svg x="104" y="54" width="392" height="30" viewBox="0 0 392 30" overflow="visible" data-text="typeset"><path d="Hello"/></svg>"#), "{svg}");
        let plain = render_step(&deck, &deck.slides[0], 0);
        assert!(plain.contains("<text "), "fallback without a typesetter");
    }

    /// Text 10 times as tall as its first run's size, as wide as asked.
    struct TallMath;
    impl MathRenderer for TallMath {
        fn render_math(&self, _: &str, _: &str, _: f64, _: Color) -> Option<MathImage> {
            None
        }
        fn render_text(&self, _: &str, paragraphs: &[Paragraph], width: f64, d: &TextDefaults) -> Option<MathImage> {
            let size = paragraphs[0].runs[0].size.or(d.size).unwrap_or(18.0);
            Some(MathImage { content: format!("<path d=\"{size}\"/>"), width, height: size * 10.0 })
        }
    }

    #[test]
    fn a_step_changes_the_text_color() {
        let mut deck = Deck::new("t");
        let red = Color::rgb(0xFF, 0, 0);
        let mut tb = TextBox::plain(Rect::new(0.0, 0.0, 400.0, 100.0), "Look");
        tb.paragraphs[0].runs[0].color = Some(Color::rgb(0, 0, 0xFF));
        tb.steps.push(Step { at: 1, set: Overrides { color: Some(red), ..Default::default() }, ..Default::default() });
        deck.slides.push(Slide { elements: vec![Element::Text(tb)], ..Default::default() });
        let s0 = render_step(&deck, &deck.slides[0], 0);
        let s1 = render_step(&deck, &deck.slides[0], 1);
        assert!(s0.contains(r##"fill="#0000FF""##) && !s0.contains(r##"fill="#FF0000""##), "{s0}");
        assert!(s1.contains(r##"fill="#FF0000""##) && !s1.contains(r##"fill="#0000FF""##), "every run takes it: {s1}");
        let Element::Text(kept) = &deck.slides[0].elements[0] else { panic!() };
        assert_eq!(kept.paragraphs[0].runs[0].color, Some(Color::rgb(0, 0, 0xFF)), "the text itself is unchanged");
    }

    #[test]
    fn overflowing_text_shrinks_to_fit_when_asked() {
        let mut deck = Deck::new("t");
        let mut tb = TextBox::plain(Rect::new(0.0, 0.0, 400.0, 200.0), "Hello");
        tb.paragraphs[0].runs[0].size = Some(24.0);
        deck.slides.push(Slide { elements: vec![Element::Text(tb.clone())], ..Default::default() });
        let svg = render_step_with(&deck, &deck.slides[0], 0, &TallMath);
        assert!(svg.contains(r#"height="240""#), "without autofit, it overflows: {svg}");
        tb.autofit = true;
        deck.slides[0].elements[0] = Element::Text(tb.clone());
        let svg = render_step_with(&deck, &deck.slides[0], 0, &TallMath);
        // 192 of room: 24 × s × 10 ≤ 192, so s ≤ 0.8.
        let s = fit_scale(&tb.rect, &tb.paragraphs, "", &TallMath, &TextDefaults::default());
        assert!(s <= 0.8 && s > 0.75, "{s}");
        assert!(svg.contains(&format!(r#"<path d="{}"/>"#, 24.0 * s)), "drawn at the fitting size: {svg}");
        let Element::Text(kept) = &deck.slides[0].elements[0] else { panic!() };
        assert_eq!(kept.paragraphs[0].runs[0].size, Some(24.0), "its own size unchanged");
        tb.rect.h = 400.0;
        assert_eq!(
            fit_scale(&tb.rect, &tb.paragraphs, "", &TallMath, &TextDefaults::default()),
            1.0,
            "text that fits stays"
        );
    }

    #[test]
    fn text_sits_where_its_vertical_alignment_puts_it() {
        let mut deck = Deck::new("t");
        let mut middle = TextBox::plain(Rect::new(100.0, 50.0, 400.0, 200.0), "Hello");
        middle.valign = VAlign::Middle;
        let mut bottom = middle.clone();
        bottom.valign = VAlign::Bottom;
        deck.slides.push(Slide { elements: vec![Element::Text(middle), Element::Text(bottom)], ..Default::default() });
        let svg = render_step_with(&deck, &deck.slides[0], 0, &FakeMath);
        // 200 high, insets of 4, 30 of text: 162 free.
        assert!(svg.contains(r#"<svg x="104" y="135" width="392" height="30""#), "half the free height above: {svg}");
        assert!(svg.contains(r#"<svg x="104" y="216" width="392" height="30""#), "all of it: {svg}");
        let plain = render_step(&deck, &deck.slides[0], 0);
        assert!(plain.contains(r#"<g transform="translate(0 "#), "the estimate moves too");
    }

    #[test]
    fn rendered_math_is_nested_and_fitted() {
        let mut deck = Deck::new("t");
        let math = MathBlock {
            rect: Rect::new(100.0, 100.0, 100.0, 50.0),
            source: "M".into(),
            size: Some(20.0),
            ..Default::default()
        };
        deck.slides.push(Slide { elements: vec![Element::Math(math)], ..Default::default() });
        let svg = render_step_with(&deck, &deck.slides[0], 0, &FakeMath);
        // natural 200 x 20 scaled by 0.5 to fit the 100 wide box, centered vertically
        assert!(svg.contains(r#"<svg x="100" y="120" width="100" height="10" viewBox="0 0 200 20" data-math="rendered"><path d="M"/></svg>"#), "{svg}");
    }

    #[test]
    fn cropped_and_masked_images() {
        let mut deck = Deck::new("t");
        let cropped = Image {
            rect: Rect::new(100.0, 100.0, 200.0, 100.0),
            src: "assets/a.png".into(),
            crop: Crop { left: 0.25, top: 0.0, right: 0.25, bottom: 0.5 },
            ..Default::default()
        };
        let oval = Image {
            rect: Rect::new(0.0, 0.0, 40.0, 20.0),
            src: "assets/b.png".into(),
            mask: Mask::Ellipse,
            ..Default::default()
        };
        deck.slides.push(Slide { elements: vec![Element::Image(cropped), Element::Image(oval)], ..Default::default() });
        let svg = render_slide(&deck, &deck.slides[0]);
        // Keeping the middle half horizontally and the top half vertically: the full image is 400 x 200 at (0, 100).
        assert!(svg.contains(r#"<g clip-path="url(#clip-0-"#), "the clip wraps the image: {svg}");
        assert!(
            svg.contains(r#"<image x="0" y="100" width="400" height="200" preserveAspectRatio="none" xlink:href="assets/a.png"/></g>"#),
            "{svg}"
        );
        assert!(
            svg.contains(r#"<clipPath id="clip-0-"#)
                && svg.contains(r#"<rect x="100" y="100" width="200" height="100"/></clipPath>"#)
        );
        assert!(svg.contains(r#"<ellipse cx="20" cy="10" rx="20" ry="10"/></clipPath>"#), "{svg}");
        // Mirrored: scaled by -1 about the box's center, inside the clip.
        let Element::Image(i) = &mut deck.slides[0].elements[1] else { unreachable!() };
        i.mirror_h = true;
        let svg = render_slide(&deck, &deck.slides[0]);
        assert!(
            svg.contains(
                r#"xlink:href="assets/b.png" transform="translate(20 10) scale(-1 1) translate(-20 -10)"/></g>"#
            ),
            "{svg}"
        );
    }

    #[test]
    fn wraps_long_paragraphs() {
        let runs = vec![Run::plain("one two three four five")];
        let lines = wrap(&runs, 9.0);
        let texts: Vec<String> = lines.iter().map(|l| l.iter().map(|(_, s)| s.as_str()).collect()).collect();
        assert_eq!(texts, vec!["one two", "three", "four five"]);
    }

    #[test]
    fn wrap_keeps_run_boundaries() {
        let runs = vec![Run::plain("ab "), Run { text: "cd".into(), bold: true, ..Default::default() }];
        let lines = wrap(&runs, 100.0);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 2);
        assert_eq!(lines[0][1].1, "cd");
    }

    #[test]
    fn arrows_end_in_a_head_and_lines_flip() {
        let mut deck = Deck::new("t");
        let stroke = Some(Stroke { color: Color::BLACK, width: 2.0 });
        let arrow =
            Shape { rect: Rect::new(0.0, 0.0, 100.0, 0.0), kind: ShapeKind::Arrow, stroke, ..Default::default() };
        let flipped = Shape {
            rect: Rect::new(0.0, 0.0, 30.0, 40.0),
            kind: ShapeKind::Line,
            stroke,
            flip: true,
            ..Default::default()
        };
        deck.slides
            .push(Slide { elements: vec![Element::Shape(arrow), Element::Shape(flipped)], ..Default::default() });
        let svg = render_slide(&deck, &deck.slides[0]);
        assert!(svg.contains(r#"<line x1="0" y1="0" x2="92" y2="0""#), "the line stops at the head's base: {svg}");
        assert!(svg.contains(r#"<path d="M100 0L92 3L92 -3Z""#), "{svg}");
        assert!(svg.contains(r#"<line x1="0" y1="40" x2="30" y2="0""#), "{svg}");
        let json = serde_json::to_string(&deck).unwrap();
        assert!(json.contains("\"arrow\"") && json.contains("\"flip\":true"));
        assert_eq!(serde_json::from_str::<Deck>(&json).unwrap(), deck);
    }

    #[test]
    fn tables_draw_header_cells_and_rules() {
        let mut deck = Deck::new("t");
        let mut t = Table::new(Rect::new(0.0, 0.0, 200.0, 60.0), 2, 2);
        t.rows[0][0] = Cell::plain("Name");
        t.rows[1][1] = Cell::plain("42");
        t.rows[1][0].fill = Some(Color::rgb(1, 2, 3));
        deck.slides.push(Slide { elements: vec![Element::Table(t)], ..Default::default() });
        let svg = render_slide(&deck, &deck.slides[0]);
        assert!(
            svg.contains(r##"<rect x="0" y="0" width="100" height="30" fill="#3F74E0"/>"##),
            "the header on the accent: {svg}"
        );
        assert!(svg.contains(r##"<rect x="0" y="30" width="100" height="30" fill="#010203"/>"##));
        assert!(svg.contains("Name") && svg.contains("42"));
        assert!(
            svg.contains(r#"<path d="M0 0H100V30H0ZM100 0H200V30H100ZM0 30H100V60H0ZM100 30H200V60H100Z""#),
            "{svg}"
        );
    }
}
