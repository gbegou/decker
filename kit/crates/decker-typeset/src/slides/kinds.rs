//! The kinds of elements but text boxes and groups: shapes, pictures, videos, tables,
//! formulas, Typst markup and outlines. One function each, writing a call of the template.
//!
//! The function gives the *inside* of the element, for a box of the given size with its corner at
//! (0, 0): the place, the rotation and the opacity are put around it by `elements.rs`, the same way
//! for all. How the thing looks is written in `template/slides.typ`, under the name called here
//! (`slides.shape`, `slides.table`…). To add a kind: a variant of `ElementKind` in
//! `decker-slides`, a function here, a function in the template.

use decker_doc::{Align, CreditPlace};
use decker_slides::{
    Appearance, Arrowheads, ElementId, Formula, Mask, Outline, Part, PathNode, PictureBox, Point, References, RevealBy,
    Shape, ShapeKind, Size, TableBox, TypstBox, VerticalAlign, Video,
};

use decker_text::{Paint, Role};

use super::elements::Shown;
use super::page::Scene;
use super::text::{align_value, text_style, TextStyle};
use super::{color, maybe_color, stroke, Writer};
use crate::source::{Call, Content, Piece, Value};
use crate::write::{credit_line, is_sound};

/// A call as content.
fn content_of(call: Call) -> Content {
    let mut out = Content::new();
    out.value(call);
    out
}

/// A point of a box, given in fractions of it, as Typst's `(x, y)` in points.
fn point(at: Point, size: Size) -> Value {
    Value::Array(vec![Value::Pt(at.x * size.width), Value::Pt(at.y * size.height)])
}

/// The widths of the columns of a table, as shares of its width (`0.4fr`). The columns
/// without a width share equally what the others leave.
fn column_widths(table: &decker_doc::Table) -> Vec<Value> {
    let given: f64 = table.columns.iter().filter_map(|column| column.width).sum();
    let unset = table.columns.iter().filter(|column| column.width.is_none()).count();
    // `as f64` turns a count into a number with a fraction; counts of columns are small.
    let left = if unset == 0 { 0.0 } else { (1.0 - given).max(0.0) / unset as f64 };
    // Nothing left (the others take it all): an unset column still gets an equal share.
    let left = if left > 0.0 { left } else { 1.0 / table.columns.len().max(1) as f64 };
    table.columns.iter().map(|column| Value::Fr(column.width.unwrap_or(left))).collect()
}

/// A node of a path as the template wants it: its point and its two control points, in
/// points of the box. The model gives the control points as offsets from the point.
fn node(node: &PathNode, size: Size) -> Value {
    let control = |handle: Option<Point>| {
        handle
            .map_or(Value::None, |handle| point(Point { x: node.point.x + handle.x, y: node.point.y + handle.y }, size))
    };
    Value::dict([("point", point(node.point, size)), ("before", control(node.before)), ("after", control(node.after))])
}

impl Writer<'_> {
    /// Writes a shape, and its text over it.
    pub(super) fn shape(&mut self, scene: &Scene, id: ElementId, shape: &Shape, shown: &Shown, size: Size) -> Content {
        let kind = match shape.kind {
            ShapeKind::Rectangle => "rectangle",
            ShapeKind::Ellipse => "ellipse",
            ShapeKind::Line => "line",
            ShapeKind::Arrow => "arrow",
            ShapeKind::Path => "path",
        };
        let mut call = Call::new("slides.shape")
            .arg(kind)
            .named("width", Value::Pt(size.width))
            .named("height", Value::Pt(size.height))
            .named("fill", maybe_color(shown.appearance.fill.or(shape.fill)))
            .named("stroke", stroke(shape.stroke));
        call = match shape.kind {
            ShapeKind::Line | ShapeKind::Arrow => {
                let both = shape.kind == ShapeKind::Arrow && shape.heads == Arrowheads::Both;
                let call = call.named("flip", shape.flip).named("reverse", shape.reverse);
                if both {
                    call.named("heads", "both")
                } else {
                    call
                }
            }
            ShapeKind::Path => {
                let nodes = shape.path.iter().map(|one| node(one, size)).collect();
                let call = call.named("nodes", Value::Array(nodes)).named("closed", shape.closed);
                match shape.heads {
                    Arrowheads::None => call,
                    Arrowheads::End => call.named("heads", "end"),
                    Arrowheads::Start => call.named("heads", "start"),
                    Arrowheads::Both => call.named("heads", "both"),
                }
            }
            ShapeKind::Rectangle | ShapeKind::Ellipse => call,
        };
        let mut out = content_of(call);
        if !shape.body.paragraphs.is_empty() {
            // The text of a shape is centered both ways unless it says otherwise, as in
            // PowerPoint.
            let centred = TextStyle {
                align: Some(Align::Center),
                vertical: Some(VerticalAlign::Middle),
                ..text_style(scene, None)
            };
            let text = self.text_call(scene, id, &shape.body, &centred, shown);
            out.value(match shape.area {
                Some(area) => Call::new("slides.in-area")
                    .named("x", Value::Pt(area.x * size.width))
                    .named("y", Value::Pt(area.y * size.height))
                    .named("width", Value::Pt((area.width * size.width).max(0.0)))
                    .named("height", Value::Pt((area.height * size.height).max(0.0)))
                    .arg(content_of(text)),
                None => text,
            });
        }
        out
    }

    /// Writes a picture, cut and flipped, with its caption and its credit under it when they are printed there.
    ///
    /// Typst clips to a rounded box only: an ellipse or a path is one filled with the picture.
    pub(super) fn picture(&mut self, scene: &Scene, id: ElementId, picture_box: &PictureBox, size: Size) -> Content {
        let picture = &picture_box.picture;
        let shorter = size.width.min(size.height);
        let radius = match &picture_box.mask {
            Mask::Rectangle | Mask::Ellipse | Mask::Path(_) => 0.0,
            Mask::Rounded(share) => share.clamp(0.0, 0.5) * shorter,
        };
        let mut call = Call::new("slides.picture")
            .arg(picture.source.as_str())
            .named("radius", Value::Pt(radius))
            .named("flip-x", picture_box.flip_horizontal)
            .named("flip-y", picture_box.flip_vertical);
        call = match &picture_box.mask {
            Mask::Ellipse => call.named("ellipse", true),
            Mask::Path(nodes) => call.named("nodes", Value::Array(nodes.iter().map(|one| node(one, size)).collect())),
            Mask::Rectangle | Mask::Rounded(_) => call,
        };
        if picture_box.has_plate(scene.dark, scene.variables.is_some()) {
            call = call.named("plate", true);
        }
        if let Some(seen) = picture_box.opacity.filter(|seen| *seen < 1.0) {
            call = call.named("opacity", Value::Float(seen.max(0.0)));
        }
        if let Some(crop) = picture.crop {
            let cut = [("left", crop.left), ("bottom", crop.bottom), ("right", crop.right), ("top", crop.top)];
            call = call.named("crop", Value::dict(cut.map(|(side, points)| (side, Value::Pt(points)))));
        }
        if !picture.alt.is_empty() {
            call = call.named("alt", picture.alt.as_str());
        }
        let credit = self.presentation.meta.credit(&picture.source).filter(|_| picture.credit == CreditPlace::Under);
        if picture.caption.is_empty() && credit.is_none() {
            return content_of(call);
        }
        let mut whole = Call::new("slides.captioned").arg(content_of(call));
        if !picture.caption.is_empty() {
            whole = whole.named("caption", self.text(&picture.caption, id, Part::Caption));
        }
        if let Some(credit) = credit {
            whole = whole.named("credit", credit_line(credit));
        }
        if let Some(chosen) = scene.layout.style.color {
            whole = whole.named("color", color(chosen));
        }
        content_of(whole)
    }

    /// Writes a table filling its box. The rows or columns not reached yet keep their
    /// room, unseen.
    pub(super) fn table(&mut self, scene: &Scene, id: ElementId, table_box: &TableBox, shown: &Shown) -> Content {
        let table = &table_box.table;
        let mut cells = Vec::new();
        for (row, texts) in table.rows.iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                // A cell under a merged one is not printed.
                if table.is_covered(row, column) {
                    continue;
                }
                let (rows, columns) = table.merge_at(row, column).map_or((1, 1), |merge| (merge.rows, merge.columns));
                let there = shown.has_cell(table, row, column);
                let printing = self.texts.print_notes(there && scene.prints_notes);
                let body = self.cell_text(text, id, Part::Cell { row, column });
                self.texts.print_notes(printing);
                cells.push(Value::dict([
                    ("row", row.into()),
                    ("column", column.into()),
                    ("colspan", columns.into()),
                    ("rowspan", rows.into()),
                    ("fill", maybe_color(table_box.fill(row, column))),
                    ("body", Value::Content(body)),
                    ("there", there.into()),
                ]));
            }
        }
        let count = table.columns.len().max(1);
        let widths = column_widths(table);
        let aligns = table.columns.iter().map(|column| align_value(column.align));
        let mut call = Call::new("slides.table-box")
            .arg(cells)
            .named("columns", count)
            .named("rows", table.rows.len().max(1))
            .named("widths", Value::Array(widths))
            .named("aligns", Value::Array(aligns.collect()))
            .named("header", table.header_rows)
            .named("stroke", stroke(table_box.stroke))
            .named("accent", maybe_color(scene.layout.style.accent));
        let head = scene.colors.on_accent();
        if table.header_rows > 0 && head != decker_slides::WHITE {
            call = call.named("head", color(head));
        }
        if let Some(chosen) = scene.layout.style.color {
            call = call.named("color", color(chosen));
        }
        if let Some(size) = table_box.size.or(scene.layout.style.table_size()) {
            call = call.named("size", Value::Pt(size));
        }
        if table_box.heights.len() == table.rows.len() && !table_box.heights.is_empty() {
            let heights = table_box.heights.iter().map(|height| Value::Float(*height));
            call = call.named("heights", Value::Array(heights.collect()));
        }
        if table_box.rtl {
            call = call.named("rtl", true);
        }
        if !table.caption.is_empty() {
            call = call.named("caption", self.text(&table.caption, id, Part::Caption));
        }
        content_of(call)
    }

    /// Writes an outline: the sections of the presentation, the slide's own stressed, and
    /// the subsections of that one under it when the outline asks for them. A section with no slide on the pages made
    /// is not named: its title would tell of the slides left out.
    pub(super) fn outline(&mut self, scene: &Scene, outline: &Outline) -> Content {
        let sections = self.presentation.outline();
        // The section and the subsection the slide is in: the last of each that starts
        // at or before it (a subsection only if it comes after that section).
        let current = sections.iter().rposition(|section| section.level == 1 && section.slide <= scene.index);
        let current_sub = sections
            .iter()
            .enumerate()
            .rposition(|(rank, section)| section.level == 2 && section.slide <= scene.index && Some(rank) > current);
        let mut entries = Vec::new();
        let mut in_current = false;
        let slides = self.presentation.slides();
        for (rank, section) in sections.iter().enumerate() {
            let next = sections[rank + 1..].iter().find(|next| next.level <= section.level);
            let own = section.slide..next.map_or(slides.len(), |next| next.slide);
            if section.level == 1 {
                in_current = Some(rank) == current;
            } else if !(outline.subsections && in_current) {
                continue;
            }
            if !slides[own].iter().any(|slide| self.options.has(slide)) {
                continue;
            }
            let stressed = Some(rank) == current || Some(rank) == current_sub;
            entries.push(Value::dict([
                ("level", section.level.into()),
                ("title", Value::string(&section.title)),
                ("current", stressed.into()),
            ]));
        }
        let mut call = Call::new("slides.outline")
            .arg(entries)
            .named("color", maybe_color(outline.color))
            .named("highlight", maybe_color(outline.highlight))
            .named("accent", maybe_color(scene.layout.style.accent));
        if let Some(size) = outline.size.or(scene.layout.style.size) {
            call = call.named("size", Value::Pt(size));
        }
        content_of(call)
    }
}

impl Writer<'_> {
    /// Writes the list of the entries cited, at the first such element of the presentation;
    /// the others, and a presentation without a bibliography, show a line that says why
    /// the list is not there.
    ///
    /// On a page typeset only for its order (`scene.draft`), the list is left to the page
    /// that is shown.
    pub(super) fn references(&mut self, scene: &Scene, references: &References) -> Content {
        if scene.draft {
            return Content::new();
        }
        let size = Value::Pt(references.size.unwrap_or(18.0));
        let list = match self.texts.references() {
            Some(call) => Value::Call(call),
            None => Value::None,
        };
        content_of(
            Call::new("slides.references")
                .named("size", size)
                .named("color", maybe_color(scene.layout.style.color))
                .arg(list),
        )
    }
}

/// Writes a video: its still picture, or a gray box. A page cannot play it. The picture is described to a
/// screen reader by the name of the file, as the gray box is: PDF/UA wants every picture described.
pub(super) fn video(video: &Video) -> Content {
    let mut call = Call::new("slides.video").arg(video.source.as_str());
    if let Some(poster) = &video.poster {
        let picture = Call::new("slides.picture").arg(poster.as_str()).named("alt", format!("▶ {}", video.source));
        call = call.named("poster", content_of(picture));
    }
    content_of(call)
}

/// Writes a formula, centered in its box, as `printed`; one Typst cannot read is shown as its source.
pub(super) fn formula(scene: &Scene, formula: &Formula, printed: &str, appearance: &Appearance) -> Content {
    if !is_sound(&formula.source) {
        return content_of(Call::new("decker.broken-math").arg(formula.source.as_str()));
    }
    let mut math = Content::new();
    math.math(printed, true);
    let mut call = Call::new("slides.formula");
    if let Some(size) = formula.size.or(scene.layout.style.size) {
        call = call.named("size", Value::Pt(size));
    }
    if let Some(chosen) = appearance.color.or(formula.color).or(scene.layout.style.color.map(Paint::Fixed)) {
        call = call.named("color", color(chosen));
    }
    if !formula.alt.is_empty() {
        call = call.named("alt", formula.alt.as_str());
    }
    content_of(call.arg(math))
}

/// The value of `step` in a Typst element that is shown whole: past any step it may test.
const ALL_STEPS: u32 = 99;

impl Writer<'_> {
    /// Writes Typst markup as the person wrote it, in its box. When the element is
    /// revealed step by step, or its markup speaks of `step`, the variable is defined
    /// before it: how many of its steps have come (all of them on a page that plays no
    /// build). A preamble that defines a `step` of its own keeps it. So it is with `theme`, the
    /// colors of the theme by their roles: `theme.accent` follows it, as in a shape; and with
    /// `frame`, the size of the box: `frame.width`, `frame.height`.
    pub(super) fn typst(&self, scene: &Scene, typst: &TypstBox, shown: &Shown, size: Size) -> Content {
        let mut markup = Content::new();
        let speaks = typst.source.contains("step") && !self.presentation.settings.preamble.contains("let step");
        if shown.revealed_by.is_some() || speaks {
            let all = match shown.revealed_by {
                Some(RevealBy::Steps(count)) => count,
                _ => ALL_STEPS,
            };
            markup.pieces.push(Piece::Markup(format!("#let step = {}\n", shown.revealed.unwrap_or(all))));
        }
        if typst.source.contains("theme.") && !self.presentation.settings.preamble.contains("let theme") {
            let roles = Role::ALL
                .iter()
                .map(|role| format!("{}: rgb(\"{}\"), ", role.name(), scene.colors.role(*role).to_hex()));
            markup.pieces.push(Piece::Markup(format!("#let theme = ({})\n", roles.collect::<String>().trim_end())));
        }
        if typst.source.contains("frame.") && !self.presentation.settings.preamble.contains("let frame") {
            let frame = format!("#let frame = (width: {}pt, height: {}pt)\n", size.width, size.height);
            markup.pieces.push(Piece::Markup(frame));
        }
        markup.pieces.push(Piece::Own(typst.source.clone()));
        // Its words are in the font and color of the slide's text, until it says otherwise: black
        // letters would not be seen on a dark layout.
        let mut call = Call::new("slides.typst-box");
        if let Some(chosen) = scene.layout.style.color {
            call = call.named("color", color(chosen));
        }
        content_of(call.arg(markup))
    }
}
