//! A deck as a Typst project: `main.typ`, one page per slide, each element
//! placed where the slide draws it at its last click, as ordinary Typst
//! (text blocks, shapes, images, tables, formulas, figures), so that the
//! result can be edited and compiled with Typst itself. The deck's
//! notations and bibliography (its `typst/` files) sit next to it, its
//! images under `assets/`, and the fonts under `fonts/`:
//!
//! ```text
//! typst compile --font-path fonts main.typ
//! ```

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use deck_core::{
    cite, svg, vars::Vars, Color, Crop, Deck, Element, Mask, Paragraph, Rect, ShapeKind, Slide, Stroke, TextDefaults,
    VAlign,
};

use super::{
    cite_keys, font_list, link_citations, paragraphs_markup, showing_references, text_setup, typst_markup, Engine,
    Error, DEFAULT_SIZE, DEJAVU_SANS, FONTS_DIR, TYPST_DIR,
};

/// What the export wrote, and what it could not render as on the slides.
#[derive(Debug, Default)]
pub struct TypstExport {
    /// Files written, relative to the output folder.
    pub files: Vec<String>,
    pub warnings: Vec<String>,
}

fn pt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{r}pt")
}

fn rgb(c: Color) -> String {
    format!("rgb(\"{}\")", c.to_hex())
}

fn stroke(s: Option<Stroke>) -> String {
    match s {
        Some(s) => format!("{} + {}", pt(s.width), rgb(s.color)),
        None => "none".into(),
    }
}

/// A Typst string literal.
fn string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Engine {
    /// Writes `deck` (whose folder is `deck_dir`, for its images and
    /// `typst/` files) as a Typst project in `out_dir`: see the module
    /// documentation. The written `main.typ` is compiled once to check it;
    /// a failure is reported as a warning, the files staying for editing.
    pub fn export_typst(&self, deck: &Deck, deck_dir: &Path, out_dir: &Path) -> Result<TypstExport, Error> {
        let io = |e: std::io::Error| Error::Typst(format!("writing {}: {e}", out_dir.display()));
        std::fs::create_dir_all(out_dir).map_err(io)?;
        let mut report = TypstExport::default();
        // The deck's notations, bibliography and data, next to main.typ, so
        // that its imports ("notation.typ", "/refs.bib") resolve unchanged.
        if let Ok(entries) = std::fs::read_dir(deck_dir.join(TYPST_DIR)) {
            for e in entries.flatten().filter(|e| e.path().is_file()) {
                let name = e.file_name().to_string_lossy().into_owned();
                std::fs::copy(e.path(), out_dir.join(&name)).map_err(io)?;
                report.files.push(name);
            }
        }
        // The deck's notations: their file, and the module generated from it.
        if let Some(module) = deck_core::native::notations_module(deck_dir) {
            for (name, bytes) in [
                (deck_core::notations::NOTATIONS_MODULE, module.into_bytes()),
                (
                    deck_core::notations::NOTATIONS_FILE,
                    std::fs::read(deck_dir.join(deck_core::notations::NOTATIONS_FILE)).unwrap_or_default(),
                ),
            ] {
                std::fs::write(out_dir.join(name), bytes).map_err(io)?;
                report.files.push(name.to_string());
            }
        }
        // Fonts: DejaVu Sans (slides' default) and the deck's own.
        std::fs::create_dir_all(out_dir.join(FONTS_DIR)).map_err(io)?;
        for (i, data) in DEJAVU_SANS.iter().enumerate() {
            let name = format!("{FONTS_DIR}/DejaVuSans-{i}.ttf");
            std::fs::write(out_dir.join(&name), data).map_err(io)?;
            report.files.push(name);
        }
        if let Ok(entries) = std::fs::read_dir(deck_dir.join(FONTS_DIR)) {
            for e in entries.flatten().filter(|e| e.path().is_file()) {
                let name = format!("{FONTS_DIR}/{}", e.file_name().to_string_lossy());
                std::fs::copy(e.path(), out_dir.join(&name)).map_err(io)?;
                report.files.push(name);
            }
        }
        let mut writer = Writer { engine: self, deck, assets: HashMap::new(), warnings: vec![] };
        let source = writer.document();
        for (src, _) in writer.assets.clone() {
            let to = out_dir.join(&src);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            match std::fs::copy(deck_dir.join(&src), &to) {
                Ok(_) => report.files.push(src),
                Err(e) => writer.warnings.push(format!("image {src} not copied: {e}")),
            }
        }
        std::fs::write(out_dir.join("main.typ"), &source).map_err(io)?;
        report.files.push("main.typ".into());
        report.warnings.append(&mut writer.warnings);
        if let Err(e) = self.compile_folder(out_dir, "main.typ") {
            report.warnings.push(format!("main.typ does not compile as written: {e}"));
        }
        report.files.sort();
        Ok(report)
    }
}

struct Writer<'a> {
    engine: &'a Engine,
    deck: &'a Deck,
    /// The deck's images the document uses, by path in the deck folder.
    assets: HashMap<String, ()>,
    warnings: Vec<String>,
}

impl Writer<'_> {
    fn document(&mut self) -> String {
        let deck = &self.deck.with_prefixes();
        // One bibliography per Typst document: a deck showing its references
        // has it there.
        let shows_references = deck
            .slides
            .iter()
            .flat_map(|s| s.elements.iter())
            .any(|e| matches!(e, Element::Figure(f) if f.source.contains("references(")));
        let mut preamble = deck.typst_preamble();
        if shows_references {
            preamble = showing_references(&preamble);
        }
        // Definitions stay at the top; content (hidden citations and
        // bibliography) goes into the first page, or it would make a page.
        let is_content = |l: &str| l.starts_with("#place(") || l.ends_with(cite::HIDDEN_BIB_MARKER);
        let definitions: Vec<&str> = preamble.lines().filter(|l| !is_content(l)).collect();
        let hidden: Vec<&str> = preamble.lines().filter(|l| is_content(l)).collect();
        let mut out = format!(
            "// {title}: written by decker, one page per slide.\n// Compile with: typst compile --font-path fonts main.typ\n\n#set page(width: {w}, height: {h}, margin: 0pt)\n#set text(font: {font}, size: {DEFAULT_SIZE}pt)\n#set heading(outlined: true)\n#show heading: none\n\n{defs}\n",
            title = deck.title.replace('\n', " "),
            w = pt(deck.width),
            h = pt(deck.height),
            font = font_list(None),
            defs = definitions.join("\n"),
        );
        for (i, slide) in deck.slides.iter().enumerate() {
            let body = self.slide(deck, i, slide, if i == 0 { &hidden } else { &[] });
            let layout_bg = deck.layout_of(slide).and_then(|l| l.background);
            let bg = slide.background.or(layout_bg).unwrap_or(Color::WHITE);
            let _ = write!(out, "\n// ----- Slide {} -----\n", i + 1);
            for line in slide.notes.lines() {
                let _ = writeln!(out, "// Notes: {line}");
            }
            let _ = write!(out, "#page(fill: {})[\n{body}]\n", rgb(bg));
        }
        out
    }

    fn slide(&mut self, deck: &Deck, index: usize, slide: &Slide, hidden: &[&str]) -> String {
        let mut out = String::new();
        for line in hidden {
            out.push_str(line);
            out.push('\n');
        }
        // Headings: the PDF's outline (sections, subsections, titles).
        if let Some(t) = &slide.section {
            let _ = writeln!(out, "#heading(level: 1)[{}]", typst_markup(t));
        }
        if let Some(t) = &slide.subsection {
            let _ = writeln!(out, "#heading(level: 2)[{}]", typst_markup(t));
        }
        let title = slide.title();
        if !title.is_empty() {
            let _ = writeln!(out, "#heading(level: 3)[{}]", typst_markup(&title));
        }
        let defaults = deck.theme_of(slide).defaults();
        let preamble = deck.typst_preamble();
        // The layout's (and theme's) elements under the slide's, their
        // variables filled for this slide.
        if let Some(layout) = deck.layout_of(slide) {
            let vars = Vars::for_slide(deck, index);
            for e in &layout.elements {
                let e = vars.element(e);
                self.element(&mut out, deck, Some(index), &e, e.last_step(), &defaults, &preamble);
            }
        }
        for e in &slide.elements {
            self.element(&mut out, deck, Some(index), e, slide.last_step(), &defaults, &preamble);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn element(
        &mut self,
        out: &mut String,
        deck: &Deck,
        slide: Option<usize>,
        e: &Element,
        step: u32,
        defaults: &TextDefaults,
        preamble: &str,
    ) {
        let st = e.state_at(step);
        if st.opacity <= 0.0 {
            return;
        }
        if let Element::Group(g) = e {
            // Children keep slide coordinates.
            for c in &g.children {
                self.element(out, deck, slide, c, step, defaults, preamble);
            }
            return;
        }
        let r = st.rect;
        let recolor = |ps: &[Paragraph]| -> Vec<Paragraph> {
            let mut ps = ps.to_vec();
            if let Some(c) = st.color {
                for run in ps.iter_mut().flat_map(|p| p.runs.iter_mut()) {
                    run.color = Some(c);
                }
            }
            ps
        };
        let body = match e {
            Element::Text(t) => {
                let frame = shape_frame(ShapeKind::Rectangle, &r, st.fill.or(t.fill), t.stroke);
                frame + &self.text(&r, &recolor(&t.paragraphs), t.valign, t.autofit, defaults, preamble)
            }
            Element::Shape(s) => {
                let fill = st.fill.or(s.fill);
                let frame = match s.kind {
                    ShapeKind::Rectangle | ShapeKind::Ellipse => shape_frame(s.kind, &r, fill, s.stroke),
                    // A line, and an arrow's head as the slide draws it: a
                    // triangle 4 strokes long and 3 wide, the line ending at its base.
                    ShapeKind::Line | ShapeKind::Arrow => {
                        let st = s.stroke.unwrap_or(Stroke { color: fill.unwrap_or(Color::BLACK), width: 1.0 });
                        let (x1, y1, x2, y2) = if s.flip { (0.0, r.h, r.w, 0.0) } else { (0.0, 0.0, r.w, r.h) };
                        let (x1, y1, x2, y2) = if s.reverse { (x2, y2, x1, y1) } else { (x1, y1, x2, y2) };
                        let (dx, dy) = (x2 - x1, y2 - y1);
                        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                        let head = if s.kind == ShapeKind::Arrow { (st.width * 4.0).max(8.0).min(len) } else { 0.0 };
                        let (ux, uy) = (dx / len, dy / len);
                        let (bx, by) = (x2 - ux * head, y2 - uy * head);
                        let mut drawn = format!(
                            "#place(line(start: ({}, {}), end: ({}, {}), stroke: {}))",
                            pt(x1),
                            pt(y1),
                            pt(bx),
                            pt(by),
                            stroke(Some(st))
                        );
                        if head > 0.0 {
                            let half = head * 0.375;
                            let _ = write!(
                                drawn,
                                "#place(polygon(fill: {}, ({}, {}), ({}, {}), ({}, {})))",
                                rgb(st.color),
                                pt(x2),
                                pt(y2),
                                pt(bx - uy * half),
                                pt(by + ux * half),
                                pt(bx + uy * half),
                                pt(by - ux * half)
                            );
                        }
                        drawn
                    }
                    // Paths: the slide's own drawing, as SVG.
                    ShapeKind::Path => {
                        let mut one =
                            deck_core::Deck { width: r.w.max(1.0), height: r.h.max(1.0), ..Default::default() };
                        let mut shape = s.clone();
                        shape.rect = Rect::new(0.0, 0.0, r.w, r.h);
                        shape.paragraphs.clear();
                        shape.steps.clear();
                        shape.fill = fill;
                        one.slides.push(Slide { elements: vec![Element::Shape(shape)], ..Default::default() });
                        let svg_text = svg::render_slide(&one, &one.slides[0]).replacen(
                            r##"<rect width="100%" height="100%" fill="#FFFFFF"/>"##,
                            "",
                            1,
                        );
                        format!(
                            "#place(image(bytes({}), format: \"svg\", width: {}, height: {}))",
                            string(&svg_text),
                            pt(r.w.max(1.0)),
                            pt(r.h.max(1.0))
                        )
                    }
                };
                frame + &self.text(&r, &recolor(&s.paragraphs), s.valign, s.autofit, defaults, preamble)
            }
            Element::Image(i) => self.image(&r, &i.src, i.crop, i.mask, i.mirror_h, i.mirror_v),
            Element::Media(m) => match &m.poster {
                Some(p) => {
                    self.warnings.push(format!("video {}: its poster only", m.src));
                    self.image(&r, p, Crop::default(), Mask::Rectangle, false, false)
                }
                None => {
                    self.warnings.push(format!("video {}: a grey box", m.src));
                    format!("#rect(width: {}, height: {}, fill: luma(80%))", pt(r.w), pt(r.h))
                }
            },
            Element::Math(m) => {
                let size = m.size.or(defaults.size).unwrap_or(DEFAULT_SIZE);
                let color = st.color.or(m.color).or(defaults.color).unwrap_or(Color::BLACK);
                format!("#align(center + horizon)[#text(size: {}, fill: {})[$ {} $]]", pt(size), rgb(color), m.source)
            }
            Element::Figure(f) => {
                // As on the slide: as wide as the box, scaled down when too
                // tall for it, centered.
                let scale = match deck_core::MathRenderer::render_figure(
                    self.engine,
                    preamble,
                    &f.source,
                    r.w.max(1.0),
                    defaults,
                ) {
                    Some(img) if img.width > 0.0 && img.height > 0.0 => {
                        (r.w / img.width).min(r.h / img.height).min(1.0)
                    }
                    Some(_) => 1.0,
                    None => {
                        self.warnings.push(format!("figure {:?} does not typeset", e.label()));
                        1.0
                    }
                };
                let setup = text_setup(defaults, &defaults.color.unwrap_or(Color::BLACK).to_hex());
                let body = format!("#block(width: {})[{setup}\n{}\n]", pt(r.w), f.source);
                let body = if scale < 1.0 {
                    format!("#scale({}%, reflow: true)[{body}]", (scale * 10000.0).round() / 100.0)
                } else {
                    body
                };
                format!("#align(center + horizon)[{body}]")
            }
            Element::Table(t) => self.table(deck, &r, t, defaults, preamble),
            Element::Outline(o) => {
                let ps = deck.outline_paragraphs(slide, o);
                self.text(&r, &ps, VAlign::Top, false, defaults, preamble)
            }
            Element::Group(_) => unreachable!(),
        };
        let name = e.name();
        if !name.is_empty() {
            let _ = writeln!(out, "// {name}");
        }
        let boxed = format!("#box(width: {}, height: {})[{body}]", pt(r.w.max(0.0)), pt(r.h.max(0.0)));
        let turned =
            if st.rotation != 0.0 { format!("#rotate({}deg, reflow: false)[{boxed}]", st.rotation) } else { boxed };
        let _ = writeln!(out, "#place(top + left, dx: {}, dy: {})[{turned}]", pt(r.x), pt(r.y));
    }

    /// Text in a box: its theme's defaults, alignment, citations, shrunk
    /// to fit as on the slide when it asks for it.
    fn text(
        &self,
        r: &Rect,
        paragraphs: &[Paragraph],
        valign: VAlign,
        autofit: bool,
        defaults: &TextDefaults,
        preamble: &str,
    ) -> String {
        if paragraphs.iter().all(|p| p.text().is_empty()) {
            return String::new();
        }
        let (paragraphs, defaults) =
            match autofit.then(|| svg::fit_scale(r, paragraphs, preamble, self.engine, defaults)) {
                Some(s) if s < 1.0 => svg::scaled_text(paragraphs, defaults, s),
                _ => (paragraphs.to_vec(), defaults.clone()),
            };
        let fill = defaults.color.unwrap_or(Color::BLACK).to_hex();
        let markup = paragraphs_markup(&paragraphs, defaults.size.unwrap_or(DEFAULT_SIZE));
        let markup = link_citations(&markup, &cite_keys(preamble));
        let v = match valign {
            VAlign::Top => "top",
            VAlign::Middle => "horizon",
            VAlign::Bottom => "bottom",
        };
        format!(
            "#place(block(width: 100%, height: 100%, inset: {})[{}#align({v})[{}]])",
            pt(svg::PADDING),
            text_setup(&defaults, &fill),
            markup.trim_end()
        )
    }

    fn image(&mut self, r: &Rect, src: &str, crop: Crop, mask: Mask, mirror_h: bool, mirror_v: bool) -> String {
        self.assets.insert(src.to_string(), ());
        // The whole picture, sized so that the uncropped part fills the box.
        let (fw, fh) = ((1.0 - crop.left - crop.right).max(0.01), (1.0 - crop.top - crop.bottom).max(0.01));
        let (w, h) = (r.w / fw, r.h / fh);
        let mut pic = format!("#image({}, width: {}, height: {}, fit: \"stretch\")", string(src), pt(w), pt(h));
        if mirror_h || mirror_v {
            pic = format!(
                "#scale(x: {}%, y: {}%)[{pic}]",
                if mirror_h { -100 } else { 100 },
                if mirror_v { -100 } else { 100 }
            );
        }
        let radius = match mask {
            Mask::Rectangle => String::new(),
            Mask::Ellipse => ", radius: 50%".into(),
            Mask::RoundedRectangle { radius } => format!(", radius: {}", pt(radius * r.w.min(r.h))),
        };
        format!(
            "#box(width: {}, height: {}, clip: true{radius})[#move(dx: {}, dy: {})[{pic}]]",
            pt(r.w),
            pt(r.h),
            pt(-crop.left * w),
            pt(-crop.top * h)
        )
    }

    fn table(&self, deck: &Deck, r: &Rect, t: &deck_core::Table, defaults: &TextDefaults, preamble: &str) -> String {
        let n = t.column_count();
        let columns: Vec<String> =
            (0..n).map(|c| format!("{}fr", t.columns.get(c).copied().filter(|w| *w > 0.0).unwrap_or(1.0))).collect();
        let accent = deck.first_style().over(&deck.theme).accent.unwrap_or(Color::rgb(0x44, 0x72, 0xC4));
        let size = t.size.or(defaults.size).unwrap_or(DEFAULT_SIZE);
        let keys = cite_keys(preamble);
        let mut cells = vec![];
        for (i, row) in t.rows.iter().enumerate() {
            for (j, cell) in row.iter().enumerate() {
                if t.covered(i, j) {
                    continue;
                }
                let header = t.header && i == 0;
                let mut ps = t.display_paragraphs(i, j);
                if header {
                    for run in ps.iter_mut().flat_map(|p| p.runs.iter_mut()) {
                        run.bold = true;
                        run.color = run.color.or(Some(Color::WHITE));
                    }
                }
                let markup = link_citations(&paragraphs_markup(&ps, size), &keys);
                let fill = cell.fill.or(header.then_some(accent));
                let mut args = vec![];
                if cell.colspan > 1 {
                    args.push(format!("colspan: {}", cell.colspan));
                }
                if cell.rowspan > 1 {
                    args.push(format!("rowspan: {}", cell.rowspan));
                }
                if let Some(f) = fill {
                    args.push(format!("fill: {}", rgb(f)));
                }
                cells.push(format!("table.cell({})[{}]", args.join(", "), markup.trim_end()));
            }
        }
        let rows = t.rows.len().max(1);
        let _ = r;
        format!(
            "#set text(size: {})\n#table(columns: ({}), rows: ({}), stroke: {}, inset: 4pt, {})",
            pt(size),
            columns.join(", ") + if n == 1 { "," } else { "" },
            vec!["1fr"; rows].join(", ") + if rows == 1 { "," } else { "" },
            stroke(t.stroke),
            cells.join(", ")
        )
    }
}

/// A rectangle or ellipse filling the element's box.
fn shape_frame(kind: ShapeKind, r: &Rect, fill: Option<Color>, line: Option<Stroke>) -> String {
    if fill.is_none() && line.is_none() {
        return String::new();
    }
    let f = fill.map(rgb).unwrap_or_else(|| "none".into());
    let what = if kind == ShapeKind::Ellipse { "ellipse" } else { "rect" };
    format!("#place({what}(width: {}, height: {}, fill: {f}, stroke: {}))", pt(r.w), pt(r.h), stroke(line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_core::*;

    /// A 1×1 PNG.
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF,
        0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn a_deck_becomes_a_typst_project_that_compiles() {
        let tmp = std::env::temp_dir().join(format!("decker-typst-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (dir, out) = (tmp.join("talk.deck"), tmp.join("talk-typst"));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::create_dir_all(dir.join(TYPST_DIR)).unwrap();
        std::fs::write(dir.join("assets/dot.png"), PNG).unwrap();
        std::fs::write(dir.join(TYPST_DIR).join("notation.typ"), "#let vv(x) = math.arrow(x)\n").unwrap();
        let bib = "@book{knuth, title = {The TeXbook}, author = {Knuth, Donald}, year = {1984}, publisher = {AW}}\n";
        std::fs::write(dir.join(TYPST_DIR).join("refs.bib"), bib).unwrap();

        let mut deck = Deck::new("Waves \"quoted\"");
        deck.math_preamble = "#import \"notation.typ\": *".into();
        deck.bibliography = Some(cite::Bibliography { file: "refs.bib".into(), style: "ieee".into() });
        deck.bib_keys = cite::bib_keys(bib);
        let mut theme = ThemeSet::standard("Corp", 960.0, 540.0);
        theme.background = Some(Color::rgb(0xF0, 0xF0, 0xFF));
        theme
            .elements
            .push(Element::Text(TextBox::plain(Rect::new(800.0, 500.0, 120.0, 30.0), "{{slide}} / {{slides}}")));
        deck.themes.push(theme);
        let r = |x: f64, y: f64| Rect::new(x, y, 200.0, 100.0);
        let mut text = TextBox::plain(r(10.0, 10.0), "As @knuth: $c = sqrt(g h)$ and $vv(v)$ <#> * _");
        text.paragraphs.push(Paragraph { runs: vec![Run::plain("a bullet")], bullet: Some(0), ..Default::default() });
        text.valign = VAlign::Middle;
        text.autofit = true;
        let shape = |kind: ShapeKind, x: f64| {
            Element::Shape(Shape {
                rect: r(x, 150.0),
                kind,
                fill: Some(Color::rgb(0xAA, 0, 0)),
                stroke: Some(Stroke { color: Color::BLACK, width: 2.0 }),
                paragraphs: vec![Paragraph::plain("in a shape")],
                ..Default::default()
            })
        };
        let mut path = Shape::path_from_points(
            &[
                PathNode { x: 700.0, y: 150.0, ..Default::default() },
                PathNode { x: 800.0, y: 250.0, ..Default::default() },
                PathNode { x: 650.0, y: 250.0, ..Default::default() },
            ],
            true,
        );
        path.fill = Some(Color::BLACK);
        let mut table = deck_core::Table::new(r(10.0, 300.0), 3, 3);
        table.header = true;
        table.rows[1][0] = Cell { colspan: 2, ..Cell::plain("merged @knuth") };
        let image = Image {
            rect: r(250.0, 300.0),
            src: "assets/dot.png".into(),
            crop: Crop { left: 0.1, ..Default::default() },
            mask: Mask::Ellipse,
            mirror_h: true,
            ..Default::default()
        };
        let mut turned = TextBox::plain(r(500.0, 300.0), "turned");
        turned.steps.push(Step {
            at: 0,
            set: Overrides { rotation: Some(20.0), ..Default::default() },
            ..Default::default()
        });
        let mut gone = TextBox::plain(r(500.0, 400.0), "hidden at the end");
        gone.steps.push(Step::disappear(1));
        deck.slides.push(Slide {
            layout: Some("Corp".into()),
            section: Some("Intro".into()),
            notes: "Say hello".into(),
            elements: vec![
                Element::Text(text),
                shape(ShapeKind::Rectangle, 250.0),
                shape(ShapeKind::Ellipse, 480.0),
                shape(ShapeKind::Line, 10.0),
                shape(ShapeKind::Arrow, 700.0),
                Element::Shape(path),
                Element::Table(table),
                Element::Image(image),
                Element::Text(turned),
                Element::Text(gone),
                Element::Group(Group {
                    rect: r(0.0, 0.0),
                    children: vec![Element::Math(MathBlock {
                        rect: r(700.0, 400.0),
                        source: "x^2".into(),
                        ..Default::default()
                    })],
                    ..Default::default()
                }),
            ],
            ..Default::default()
        });
        deck.slides.push(Slide {
            elements: vec![
                Element::Figure(Figure {
                    rect: r(10.0, 10.0),
                    source: "#references(title: none)".into(),
                    ..Default::default()
                }),
                Element::Outline(OutlineBox { rect: r(300.0, 10.0), ..Default::default() }),
                Element::Media(Media { rect: r(10.0, 300.0), src: "assets/clip.mp4".into(), ..Default::default() }),
            ],
            ..Default::default()
        });

        let engine = Engine::for_deck(&dir);
        let report = engine.export_typst(&deck, &dir, &out).unwrap();
        let source = std::fs::read_to_string(out.join("main.typ")).unwrap();
        assert!(report.warnings.iter().all(|w| w.contains("video")), "{:?}\n{source}", report.warnings);
        assert_eq!(engine.compile_folder(&out, "main.typ").unwrap(), 2, "one page per slide");
        for f in ["main.typ", "notation.typ", "refs.bib", "assets/dot.png"] {
            assert!(report.files.iter().any(|x| x == f), "{f} in {:?}", report.files);
        }
        assert!(source.contains("#cite(label(\"knuth\"))"), "citations");
        assert!(source.contains(r"1 \/ 2"), "the theme's footer, its variables filled");
        assert!(source.contains("// Notes: Say hello"));
        assert!(!source.contains("hidden at the end"), "elements gone at the last click are left out");
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}

#[cfg(test)]
mod look {
    /// Renders the pages of a deck's Typst export to PNGs, to look at:
    /// `DECK=path/to.deck OUT=dir cargo test -p deck-typst look -- --ignored`.
    #[test]
    #[ignore]
    fn render_export_pages() {
        use typst::layout::PagedDocument;
        let (Ok(deck_dir), Ok(out)) = (std::env::var("DECK"), std::env::var("OUT")) else { return };
        let (deck_dir, out) = (std::path::PathBuf::from(deck_dir), std::path::PathBuf::from(out));
        let deck = deck_core::native::load(&deck_dir).unwrap();
        let engine = super::Engine::for_deck(&deck_dir);
        let report = engine.export_typst(&deck, &deck_dir, &out.join("project")).unwrap();
        println!("warnings: {:?}", report.warnings);
        let dir = out.join("project");
        let mut binaries = super::super::Binaries::new();
        fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut super::super::Binaries) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, root, out);
                } else {
                    let rel = format!("/{}", p.strip_prefix(root).unwrap().to_string_lossy());
                    out.insert(
                        typst::syntax::FileId::new(None, typst::syntax::VirtualPath::new(rel)),
                        typst::foundations::Bytes::new(std::fs::read(&p).unwrap()),
                    );
                }
            }
        }
        walk(&dir, &dir, &mut binaries);
        let text = std::fs::read_to_string(dir.join("main.typ")).unwrap();
        let id = typst::syntax::FileId::new(None, typst::syntax::VirtualPath::new("/main.typ"));
        let world = super::super::Sandbox {
            shared: &engine.inner,
            main: typst::syntax::Source::new(id, text),
            binaries: &binaries,
        };
        let doc: PagedDocument = typst::compile(&world).output.unwrap();
        for (i, page) in doc.pages.iter().enumerate() {
            let png = typst_render::render(page, 1.0).encode_png().unwrap();
            std::fs::write(out.join(format!("page{}.png", i + 1)), png).unwrap();
        }
    }
}
