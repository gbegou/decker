//! The shapes of a slide, a layout or a master, as elements.
//!
//! A shape tree (`p:spTree`) lists, from the back: `p:sp` (a text box, a placeholder or
//! a drawn shape, with its text), `p:cxnSp` (a connector, read as a line or an arrow),
//! `p:pic` (a picture or a video, `pictures.rs`), `p:graphicFrame` (a table, `tables.rs`;
//! a chart or a SmartArt diagram, `charts/` and `smartart.rs`; an embedded object, reported)
//! and `p:grpSp` (a group and its own tree).
//!
//! Each has a frame (`a:xfrm`) in English Metric Units: on a slide they become points;
//! inside a group they are in the group's own space (`a:chOff`, `a:chExt`) and become
//! fractions of the group, as decker places the elements of a group.

use decker_doc::Align;
use decker_slides::{
    Arrowheads, Changes, Dash, ElementAttrs, ElementKind, Formula, Group, Operation, PathNode, Placeholder,
    PlaceholderStyle, Point, Rect, Shape, ShapeKind, Step, Stroke, TextBody, TextBox, TypstBox, VerticalAlign,
};
use decker_text::Paint;
use roxmltree::Node;

use super::guides::{text_area, Guides};
use super::insets::Insets;
use super::master::{aligned, kind_of, placeholder_of, written_from_the_right, Spot};
use super::pen::{fraction, Pen, Piece};
use super::text::math_color;
use super::xml::{child, children, descendant, is, number, on, A, P};
use super::{presets, Reader, Sheet};
use crate::math::from_omml;

/// The space the frames of a shape tree are measured in: a length `v` is
/// `(v - offset) / unit` there. On a slide the unit is the point; in a group it is the
/// group's own size, so that its elements are placed in fractions of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Space {
    /// Where the space starts, across and down, in the file's units.
    pub offset: (f64, f64),
    /// What one unit of the space is, across and down, in the file's units.
    pub unit: (f64, f64),
}

impl Space {
    /// The space of a slide: points.
    pub const SLIDE: Space = Space { offset: (0.0, 0.0), unit: (12_700.0, 12_700.0) };
}

/// How a shape is rotated and flipped.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Orientation {
    /// Clockwise, in degrees.
    pub rotation: f64,
    /// Flipped left to right.
    pub flip_horizontal: bool,
    /// Flipped top to bottom.
    pub flip_vertical: bool,
}

/// An element read, with the id of its shape in the part (which builds name).
#[derive(Debug, Clone)]
pub(super) struct Read {
    /// The id of the shape (`p:cNvPr id`).
    pub id: u32,
    /// What any element has.
    pub attrs: ElementAttrs,
    /// What it is.
    pub kind: ElementKind,
}

/// The frame of a shape (`a:xfrm`, or `p:xfrm` for a table): its rectangle in `space`,
/// and its orientation.
pub(super) fn frame(xfrm: Node<'_, '_>, space: &Space) -> (Rect, Orientation) {
    let offset = child(xfrm, A, "off");
    let extent = child(xfrm, A, "ext");
    let value = |node: Option<Node<'_, '_>>, name: &str| node.and_then(|node| number(node, name)).unwrap_or(0.0);
    let rect = Rect::new(
        (value(offset, "x") - space.offset.0) / space.unit.0,
        (value(offset, "y") - space.offset.1) / space.unit.1,
        value(extent, "cx") / space.unit.0,
        value(extent, "cy") / space.unit.1,
    );
    let orientation = Orientation {
        rotation: number(xfrm, "rot").unwrap_or(0.0) / 60_000.0,
        flip_horizontal: on(xfrm, "flipH").unwrap_or(false),
        flip_vertical: on(xfrm, "flipV").unwrap_or(false),
    };
    (rect, orientation)
}

/// The name an element keeps: none when it is the name PowerPoint (or decker's export)
/// makes up, a word or two and a number (`TextBox 3`, `Picture 2`).
fn own_name(name: &str) -> String {
    let made_up = name.rsplit_once(' ').is_some_and(|(words, number)| {
        !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
            && words.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
    });
    if made_up {
        String::new()
    } else {
        name.to_string()
    }
}

/// The non-visual properties of a shape (`p:cNvPr` in its `p:nv…Pr`): its id, the
/// attributes of its element (its name, hidden for good when it is), and its
/// description.
pub(super) fn identity(node: Node<'_, '_>) -> (u32, ElementAttrs, String) {
    let names =
        node.children().find(|candidate| candidate.is_element() && candidate.tag_name().name().starts_with("nv"));
    let Some(own) = names.and_then(|names| child(names, P, "cNvPr")) else {
        return (0, ElementAttrs::default(), String::new());
    };
    let id = own.attribute("id").and_then(|id| id.parse().ok()).unwrap_or(0);
    let mut attrs =
        ElementAttrs { name: own_name(own.attribute("name").unwrap_or_default()), ..ElementAttrs::default() };
    if on(own, "hidden") == Some(true) {
        attrs.steps.push(Step { changes: Changes { opacity: Some(0.0), ..Changes::default() }, ..Step::default() });
    }
    (id, attrs, own.attribute("descr").unwrap_or_default().to_string())
}

/// The smallest rectangle around others; `None` without one.
fn around(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        let (right, bottom) = ((a.x + a.width).max(b.x + b.width), (a.y + a.height).max(b.y + b.height));
        Rect::new(x, y, right - x, bottom - y)
    })
}

/// The text of a shape, whose places are said: decker centers what says none, and PowerPoint puts it at the top left.
fn in_a_shape(mut body: TextBody) -> TextBody {
    if body.paragraphs.is_empty() {
        return body;
    }
    body.align = body.align.or(Some(VerticalAlign::Top));
    for paragraph in &mut body.paragraphs {
        paragraph.align = paragraph.align.or(Some(Align::Left));
    }
    body
}

/// The title of a shape, which PowerPoint keeps beside its description.
pub(super) fn title<'n>(node: Node<'n, '_>) -> &'n str {
    let names = node.children().find(|inner| inner.is_element() && inner.tag_name().name().starts_with("nv"));
    names.and_then(|names| child(names, P, "cNvPr")).and_then(|own| own.attribute("title")).unwrap_or_default().trim()
}

/// Gives the words of a shape that say no color the one of the style of the shape (`a:fontRef`): white on the
/// accents of the theme, most often. `usual` is the color of its placeholder, which this one goes before.
fn colored(body: &mut TextBody, sheet: &Sheet, node: Node<'_, '_>, usual: Option<Paint>) {
    let font = child(node, P, "style").and_then(|style| child(style, A, "fontRef"));
    let color = font.and_then(|font| sheet.scheme.paint_in(font)).and_then(|color| match usual {
        Some(usual) => Some(color).filter(|color| sheet.color_of(*color) != sheet.color_of(usual)),
        None => sheet.text_color(color),
    });
    let Some(color) = color else { return };
    for paragraph in &mut body.paragraphs {
        super::text::dress(sheet, &mut paragraph.text, Some(color), false);
    }
}

impl Reader<'_> {
    /// The elements of the shapes `nodes`, measured in `space`.
    pub(super) fn shapes(&mut self, sheet: &Sheet, nodes: &[Node<'_, '_>], space: &Space) -> Vec<Read> {
        let mut out = Vec::new();
        for node in nodes {
            let read = match node.tag_name().name() {
                "sp" => {
                    out.extend(self.behind_a_placeholder(sheet, *node, space));
                    self.sp(sheet, *node, space)
                }
                "cxnSp" => self.connector(sheet, *node, space),
                "pic" => self.filled_with_a_picture(sheet, *node, space),
                "graphicFrame" => self.graphic_frame(sheet, *node, space),
                "grpSp" => self.group(sheet, *node, space),
                // The tree's own properties, and extensions.
                "nvGrpSpPr" | "grpSpPr" | "extLst" => None,
                "contentPart" => {
                    self.warn(&sheet.place, "pptx.ink", "Ink on the slide was left out.");
                    None
                }
                other => {
                    self.warn(&sheet.place, "pptx.shape", &format!("An unsupported shape ({other}) was left out."));
                    None
                }
            };
            out.extend(read);
        }
        out
    }

    /// A `p:sp` that is a text box, or a formula when it holds nothing else.
    fn text_box(
        &mut self,
        sheet: &Sheet,
        node: Node<'_, '_>,
        space: &Space,
        (id, mut attrs): (u32, ElementAttrs),
    ) -> Read {
        let body = child(node, P, "txBody");
        let (fill, stroke) = (self.fill(sheet, node), self.stroke(sheet, node));
        // Of a formula with a frame, the frame is the box.
        let bare = body.filter(|_| fill.is_none() && stroke.is_none());
        if let Some(formula) = bare.and_then(|body| self.lone_formula(sheet, body)) {
            return Read { id, attrs, kind: ElementKind::Formula(formula) };
        }
        if let Some(bare) = bare {
            attrs.rect = Insets::of(bare).outside(attrs.rect, space);
        }
        let mut body = body.map(|body| self.free_body(sheet, body)).unwrap_or_default();
        colored(&mut body, sheet, node, None);
        let kind = ElementKind::Text(TextBox { placeholder: None, body, fill, stroke });
        Read { id, attrs, kind }
    }

    /// A `p:sp`: a text box, a placeholder, a formula, a Typst element's placeholder, a
    /// drawn shape, or a shape filled with a picture (read as the picture).
    fn sp(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let filled = child(node, P, "spPr").and_then(|properties| child(properties, A, "blipFill"));
        if filled.is_some_and(|fill| descendant(fill, A, "blip").is_some()) && !is_a_written_placeholder(node) {
            return self.filled_with_a_picture(sheet, node, space);
        }
        let (id, mut attrs, description) = identity(node);
        let properties = child(node, P, "spPr");
        let xfrm = properties.and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
        let body = child(node, P, "txBody");
        let spot = placeholder_of(node).map(|ph| {
            let (kind, index) = kind_of(ph);
            find_spot(&sheet.placeholders, &kind, index).cloned().or_else(|| self.adopted(sheet, &kind, index))
        });
        let text_box = child(node, P, "nvSpPr")
            .and_then(|names| child(names, P, "cNvSpPr"))
            .is_some_and(|own| on(own, "txBox") == Some(true));
        // A placeholder. What it does not say (place, style) is the layout's.
        if let Some(spot) = spot {
            let framed = self.fill(sheet, node).is_some() || self.stroke(sheet, node).is_some();
            if xfrm.is_none() {
                attrs.rect = spot.as_ref().and_then(|spot| spot.rect).unwrap_or_default();
            } else if let Some(own) = body.filter(|_| !framed) {
                let of_spot = spot.as_ref().map(|spot| spot.insets).unwrap_or_default();
                attrs.rect = Insets::of(own).over(of_spot).outside(attrs.rect, space);
            }
            let inherit = spot.as_ref().map(|spot| spot.style.clone()).unwrap_or_default();
            let rtl = spot.as_ref().and_then(|spot| spot.rtl);
            self.spaces = spot.as_ref().map(|spot| spot.spaces).unwrap_or_default();
            self.shrinks = spot.as_ref().is_some_and(|spot| spot.shrinks == Some(true));
            self.in_number = spot.as_ref().is_some_and(|spot| spot.kind == "sldNum");
            let mut body = body.map(|body| self.body(sheet, body, &inherit, rtl)).unwrap_or_default();
            colored(&mut body, sheet, node, inherit.color);
            (self.in_number, self.shrinks) = (false, false);
            let placeholder = spot.map(|spot| spot.name);
            let (fill, stroke) = (self.fill(sheet, node), self.stroke(sheet, node));
            let kind = ElementKind::Text(TextBox { placeholder, body, fill, stroke });
            return Some(Read { id, attrs, kind });
        }
        if text_box {
            return Some(self.text_box(sheet, node, space, (id, attrs)));
        }
        let mut body = body.map(|body| self.free_body(sheet, body)).unwrap_or_default();
        colored(&mut body, sheet, node, None);
        // What decker's own export draws for a Typst element Typst refused: its source is the description.
        let dashed = properties.and_then(|properties| descendant(properties, A, "prstDash")).is_some();
        if dashed && !description.is_empty() && body.to_plain() == crate::pptx::TYPST_TITLE {
            return Some(Read { id, attrs, kind: ElementKind::Typst(TypstBox { source: description }) });
        }
        let mut shapes = self.drawn(sheet, node, orientation);
        // The words are over all the paths of a shape: with the last.
        if let Some(last) = shapes.last_mut() {
            last.body = in_a_shape(body);
            last.area = area_of(node, orientation);
        }
        let kind = self.in_one(shapes)?;
        Some(Read { id, attrs, kind })
    }

    /// The picture a placeholder with words is filled with, an element of its own behind it.
    fn behind_a_placeholder(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let properties = child(node, P, "spPr")?;
        descendant(child(properties, A, "blipFill")?, A, "blip")?;
        if !is_a_written_placeholder(node) {
            return None;
        }
        let mut usual = None;
        if child(properties, A, "xfrm").is_none() {
            let (kind, index) = kind_of(placeholder_of(node)?);
            usual = Some(find_spot(&sheet.placeholders, &kind, index).and_then(|spot| spot.rect)?);
        }
        let mut read = self.picture_at(sheet, node, space, usual)?;
        // The builds of the slide are about the placeholder.
        read.id = 0;
        read.attrs.name.clear();
        Some(read)
    }

    /// A picture with a line around it, or a shape filled with one: the picture cut to its outline, with the line and
    /// the words of the shape over it when it has some.
    fn filled_with_a_picture(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let mut read = self.picture(sheet, node, space)?;
        if !matches!(read.kind, ElementKind::Picture(_)) {
            return Some(read);
        }
        let mut body = child(node, P, "txBody").map(|body| self.free_body(sheet, body)).unwrap_or_default();
        colored(&mut body, sheet, node, None);
        if body.to_plain().trim().is_empty() {
            body = TextBody::default();
        }
        let stroke = self.stroke(sheet, node);
        if body.paragraphs.is_empty() && stroke.is_none() {
            return Some(read);
        }
        let xfrm = child(node, P, "spPr").and_then(|properties| child(properties, A, "xfrm"));
        let orientation = xfrm.map(|xfrm| frame(xfrm, space).1).unwrap_or_default();
        let mut shapes = self.drawn(sheet, node, orientation);
        if let Some(last) = shapes.last_mut() {
            last.body = in_a_shape(body);
            last.area = area_of(node, orientation);
        }
        // What is behind a picture is not over it.
        shapes.iter_mut().for_each(|shape| shape.fill = None);
        shapes.retain(|shape| shape.stroke.is_some() || !shape.body.paragraphs.is_empty());
        let whole = ElementAttrs { rect: Rect::new(0.0, 0.0, 1.0, 1.0), ..ElementAttrs::default() };
        let kinds = std::iter::once(read.kind).chain(shapes.into_iter().map(ElementKind::Shape));
        let elements = kinds.map(|kind| self.presentation.new_element(whole.clone(), kind)).collect();
        read.kind = ElementKind::Group(Group { elements });
        Some(read)
    }

    /// Shapes on one frame as one element: the only one, or their group.
    fn in_one(&mut self, shapes: Vec<Shape>) -> Option<ElementKind> {
        let mut kinds = shapes.into_iter().map(ElementKind::Shape);
        if kinds.len() == 1 {
            return kinds.next();
        }
        let whole = ElementAttrs { rect: Rect::new(0.0, 0.0, 1.0, 1.0), ..ElementAttrs::default() };
        let elements = kinds.map(|kind| self.presentation.new_element(whole.clone(), kind)).collect();
        Some(ElementKind::Group(Group { elements }))
    }

    /// The master's placeholder a slide's placeholder fills when its layout has none of
    /// its kind, as in LibreOffice's files: the slide's layout takes it in, standing where
    /// the master's does.
    fn adopted(&mut self, sheet: &Sheet, kind: &str, index: u32) -> Option<Spot> {
        let spot = find_spot(&sheet.fallback, kind, index)?.clone();
        let name = sheet.layout.as_deref()?;
        let mut layout = self.presentation.layout(name)?.clone();
        if layout.placeholder(&spot.name).is_none() {
            layout.placeholders.push(Placeholder { name: spot.name.clone(), ..Placeholder::default() });
            let operation = Operation::SetLayout { name: name.to_string(), layout };
            // The layout is there: setting it cannot fail.
            let _ = self.presentation.apply(operation);
        }
        Some(spot)
    }

    /// A text box of one formula of Office math, displayed alone, as decker's export
    /// writes a formula: the formula, with the size and color of its characters.
    fn lone_formula(&mut self, sheet: &Sheet, body: Node<'_, '_>) -> Option<Formula> {
        let mut paragraphs = children(body, A, "p");
        let paragraph = paragraphs.next()?;
        if paragraphs.next().is_some() {
            return None;
        }
        let content: Vec<Node<'_, '_>> = super::xml::elements(paragraph)
            .into_iter()
            .filter(|node| !matches!(node.tag_name().name(), "pPr" | "endParaRPr"))
            .collect();
        let [math] = content.as_slice() else { return None };
        let display = math.children().find(|node| node.tag_name().name() == "oMathPara")?;
        // One color is the color of the element; several are in its source.
        let one = from_omml::one_color(display, &|run| math_color(sheet, run).map(|paint| sheet.color_of(paint)));
        let source = self.formula_source(sheet, display, one);
        let run = descendant(display, A, "rPr");
        let size = run.and_then(|run| number(run, "sz")).map(|size| size / 100.0);
        let color = one.and_then(|_| display.descendants().find_map(|run| math_color(sheet, run)));
        Some(Formula { source, size, color, ..Formula::default() })
    }

    /// A drawn shape, from its geometry, fill and outline (its text is read apart): one, or as many as it has paths
    /// that are not filled and outlined alike.
    fn drawn(&mut self, sheet: &Sheet, node: Node<'_, '_>, orientation: Orientation) -> Vec<Shape> {
        let properties = child(node, P, "spPr");
        let preset = properties.and_then(|properties| child(properties, A, "prstGeom"));
        let preset = preset.and_then(|preset| preset.attribute("prst")).unwrap_or("rect");
        let custom = properties.and_then(|properties| child(properties, A, "custGeom"));
        let mut shape = Shape { fill: self.fill(sheet, node), stroke: self.stroke(sheet, node), ..Shape::default() };
        if let Some(custom) = custom {
            let size = properties.map(presets::frame_size).unwrap_or((1.0, 1.0));
            return in_pieces(&shape, custom_pieces(custom, size), orientation, heads_of(node));
        }
        shape.kind = match preset {
            "rect" | "flowChartProcess" | "actionButtonBlank" => ShapeKind::Rectangle,
            "ellipse" => ShapeKind::Ellipse,
            "line" | "straightConnector1" => ShapeKind::Line,
            other => {
                let drawn = properties.and_then(|properties| {
                    let (width, height) = presets::frame_size(properties);
                    presets::outline(properties, width, height)
                });
                if let Some(pieces) = drawn {
                    return in_pieces(&shape, pieces, orientation, heads_of(node));
                }
                let message = format!("An unsupported shape ({other}) was converted to a rectangle.");
                self.warn(&sheet.place, "pptx.geometry", &message);
                ShapeKind::Rectangle
            }
        };
        if shape.kind == ShapeKind::Line {
            line_ends(node, orientation, &mut shape);
        }
        vec![shape]
    }

    /// A connector (`p:cxnSp`): a line, or an arrow when it has a head.
    fn connector(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, _) = identity(node);
        let xfrm = child(node, P, "spPr").and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
        // One with a corner or a curve is a path, any other a straight line.
        let preset = descendant(node, A, "prstGeom").and_then(|preset| preset.attribute("prst")).unwrap_or_default();
        if preset.starts_with("bent") || preset.starts_with("curved") || descendant(node, A, "custGeom").is_some() {
            let shapes = self.drawn(sheet, node, orientation);
            return self.in_one(shapes).map(|kind| Read { id, attrs, kind });
        }
        let mut shape = Shape { kind: ShapeKind::Line, stroke: self.stroke(sheet, node), ..Shape::default() };
        line_ends(node, orientation, &mut shape);
        Some(Read { id, attrs, kind: ElementKind::Shape(shape) })
    }

    /// A group (`p:grpSp`): its elements in its own space, as fractions of it.
    fn group(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, _) = identity(node);
        let xfrm = child(node, P, "grpSpPr").and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
        let value =
            |tag: &str, name: &str| xfrm.and_then(|xfrm| child(xfrm, A, tag)).and_then(|node| number(node, name));
        let extent = (value("ext", "cx").unwrap_or(0.0), value("ext", "cy").unwrap_or(0.0));
        let nodes = super::xml::elements(node);
        // A group of no size has its elements where they are said to be, as if there were none.
        if extent == (0.0, 0.0) {
            let read = self.shapes(sheet, &nodes, space);
            attrs.rect = around(read.iter().map(|one| one.attrs.rect))?;
            let place = |mut one: Read| {
                one.attrs.rect = one.attrs.rect.inside(&attrs.rect);
                self.presentation.new_element(one.attrs, one.kind)
            };
            let elements = read.into_iter().map(place).collect();
            return Some(Read { id, attrs, kind: ElementKind::Group(Group { elements }) });
        }
        // A group that does not say its own space has the space of its frame.
        let unit = |own: Option<f64>, outer: f64| own.filter(|own| *own > 0.0).unwrap_or(outer).max(1.0);
        let inner = Space {
            offset: (value("chOff", "x").unwrap_or(0.0), value("chOff", "y").unwrap_or(0.0)),
            unit: (unit(value("chExt", "cx"), extent.0), unit(value("chExt", "cy"), extent.1)),
        };
        let read = self.shapes(sheet, &nodes, &inner);
        let elements = read.into_iter().map(|one| self.presentation.new_element(one.attrs, one.kind)).collect();
        Some(Read { id, attrs, kind: ElementKind::Group(Group { elements }) })
    }

    /// A graphic frame: a table, a chart, a SmartArt diagram, or what decker does not read
    /// (an embedded object), reported.
    fn graphic_frame(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let data = descendant(node, A, "graphicData");
        let uri = data.and_then(|data| data.attribute("uri")).unwrap_or_default();
        if uri.ends_with("/table") {
            return self.table(sheet, node, space);
        }
        let place = child(node, P, "xfrm");
        // Its size on the slide: that of the frame in a group is in the units of the group.
        let (own, _) = place.map(|xfrm| frame(xfrm, &Space::SLIDE)).unwrap_or_default();
        let read = data.and_then(|data| self.chart_or_diagram(sheet, data, (own.width, own.height)));
        if let Some(kind) = read {
            let (id, mut attrs, _) = identity(node);
            attrs.rect = place.map(|xfrm| frame(xfrm, space).0).unwrap_or_default();
            if uri.ends_with("/chart") || uri.ends_with("/chartex") {
                let message =
                    "Charts were converted to Typst elements: their numbers are in their source, no longer in \
                               a worksheet.";
                self.once(&sheet.place, "pptx.chart", message);
            }
            return Some(Read { id, attrs, kind });
        }
        // An object of another program (a drawing, a formula) comes with the picture PowerPoint shows of it.
        if let Some(picture) = data.and_then(|data| descendant(data, P, "pic")) {
            let read = self.picture(sheet, picture, space)?;
            self.once(&sheet.place, "pptx.object", "An object of another program was replaced with its picture.");
            return Some(Read { id: identity(node).0, ..read });
        }
        let what = if uri.contains("chart") {
            "A chart of a kind decker does not read"
        } else if uri.contains("diagram") {
            "A SmartArt diagram"
        } else if uri.contains("ole") {
            "An embedded object"
        } else {
            "An unsupported graphic"
        };
        let message = format!("{what} was left out. In PowerPoint, paste it as a picture, then import again.");
        self.warn(&sheet.place, "pptx.graphic", &message);
        None
    }

    /// The text of a box or a shape that fills no placeholder.
    fn free_body(&mut self, sheet: &Sheet, body: Node<'_, '_>) -> TextBody {
        let own = aligned(child(body, A, "lstStyle"));
        let style = PlaceholderStyle { align: own.or(self.free), ..PlaceholderStyle::default() };
        let rtl = written_from_the_right(child(body, A, "lstStyle")).or(self.free_rtl);
        self.body(sheet, body, &style, rtl)
    }

    /// The color inside a shape (`a:solidFill` in its properties, else the theme's fill
    /// its style names); `None` for none.
    pub(super) fn fill(&mut self, sheet: &Sheet, node: Node<'_, '_>) -> Option<Paint> {
        let properties = node.children().find(|candidate| is(*candidate, P, "spPr") || is(*candidate, P, "grpSpPr"));
        if let Some(properties) = properties {
            for fill in properties.children().filter(Node::is_element) {
                match fill.tag_name().name() {
                    "noFill" => return None,
                    "solidFill" | "gradFill" => return self.paint_of(sheet, fill).map(|paint| sheet.drawn(paint)),
                    "blipFill" | "pattFill" | "grpFill" => return None,
                    _ => {}
                }
            }
        }
        let reference = child(child(node, P, "style")?, A, "fillRef")?;
        let plain = sheet.scheme.softened(reference).filter(|_| number(reference, "idx").unwrap_or(0.0) > 0.0)?;
        self.of_theme(sheet, reference, plain).unwrap_or(Some(plain)).map(|paint| sheet.drawn(paint))
    }

    /// The outline of a shape (`a:ln`, else the theme's line its style names); `None`
    /// for none.
    pub(super) fn stroke(&mut self, sheet: &Sheet, node: Node<'_, '_>) -> Option<Stroke> {
        let line = child(node, P, "spPr").and_then(|properties| child(properties, A, "ln"));
        let reference = child(node, P, "style").and_then(|style| child(style, A, "lnRef"));
        let reference = reference.filter(|line| number(*line, "idx").unwrap_or(0.0) > 0.0);
        let own = line.and_then(|line| number(line, "w"));
        let width = own.or_else(|| self.line_of_theme(sheet, reference?)).map_or(0.75, super::xml::points);
        if let Some(line) = line {
            if child(line, A, "noFill").is_some() {
                return None;
            }
            // An outline that is not seen stays: decker draws a line of its own on a shape with nothing at all.
            let fill = child(line, A, "solidFill").and_then(|fill| sheet.scheme.softened(fill));
            let fill = fill.or_else(|| super::backgrounds::gradient(child(line, A, "gradFill")?, sheet));
            if let Some(color) = fill {
                return Some(Stroke { dash: dash(line), ..Stroke::new(sheet.drawn(color), width) });
            }
        }
        sheet.scheme.softened(reference?).map(|color| Stroke::new(sheet.drawn(color), width))
    }

    /// The width of the line of the theme part a reference means (`a:lnStyleLst`, counted from 1).
    fn line_of_theme(&self, sheet: &Sheet, reference: Node<'_, '_>) -> Option<f64> {
        let rank = (number(reference, "idx")? as usize).checked_sub(1)?;
        let text = self.package.text(&sheet.theme_part)?;
        let tree = roxmltree::Document::parse(&text).ok()?;
        let line = descendant(tree.root_element(), A, "lnStyleLst")?.children().filter(Node::is_element).nth(rank)?;
        number(line, "w")
    }
}

/// How a line is broken (`a:prstDash`): long dashes and short ones are dashes, and one of its own (`a:custDash`) too.
pub(super) fn dash(line: Node<'_, '_>) -> Dash {
    let named = child(line, A, "prstDash").and_then(|dash| dash.attribute("val")).unwrap_or("solid");
    match named {
        "dot" | "sysDot" => Dash::Dotted,
        "dash" | "lgDash" | "sysDash" => Dash::Dashed,
        "solid" if child(line, A, "custDash").is_some() => Dash::Dashed,
        dotted if dotted.contains("DashDot") || dotted == "dashDot" => Dash::DashDotted,
        _ => Dash::Solid,
    }
}

/// The placeholder a slide's placeholder takes from: by its index, else by its kind.
pub(super) fn find_spot<'s>(spots: &'s [Spot], kind: &str, index: u32) -> Option<&'s Spot> {
    let by_index = (index > 0).then(|| spots.iter().find(|spot| spot.index == index)).flatten();
    by_index.or_else(|| spots.iter().find(|spot| spot.kind == kind))
}

/// Whether a shape is a placeholder somebody wrote in.
fn is_a_written_placeholder(node: Node<'_, '_>) -> bool {
    let words = child(node, P, "txBody").and_then(|body| descendant(body, A, "t"));
    placeholder_of(node).is_some() && words.is_some()
}

/// Where the line of a shape has heads. PowerPoint calls the end of a line its tail.
fn heads_of(node: Node<'_, '_>) -> Arrowheads {
    let line = child(node, P, "spPr").and_then(|properties| child(properties, A, "ln"));
    let has_head = |tag: &str| {
        line.and_then(|line| child(line, A, tag))
            .and_then(|end| end.attribute("type"))
            .is_some_and(|kind| kind != "none")
    };
    match (has_head("headEnd"), has_head("tailEnd")) {
        (false, false) => Arrowheads::None,
        (false, true) => Arrowheads::End,
        (true, false) => Arrowheads::Start,
        (true, true) => Arrowheads::Both,
    }
}

/// The part of a shape its text is in, in shares of its frame, turned over as the shape is: what its geometry says, and
/// the room the text has around it when it is not the usual one. `None` for all of it, or when there is no text.
fn area_of(node: Node<'_, '_>, orientation: Orientation) -> Option<Rect> {
    let properties = child(node, P, "spPr")?;
    let body = child(node, P, "txBody")?;
    descendant(body, A, "t")?;
    let (width, height) = presets::frame_size(properties);
    let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut area = text_area(properties, (width, height)).unwrap_or(whole);
    if orientation.flip_horizontal {
        area.x = 1.0 - area.x - area.width;
    }
    if orientation.flip_vertical {
        area.y = 1.0 - area.y - area.height;
    }
    let own = child(body, A, "bodyPr");
    let more = |name: &str, usual: f64, side: f64| {
        own.and_then(|own| number(own, name)).map_or(0.0, |inset| (inset - usual) / side)
    };
    let (left, right) = (more("lIns", 91_440.0, width), more("rIns", 91_440.0, width));
    let (top, bottom) = (more("tIns", 45_720.0, height), more("bIns", 45_720.0, height));
    area = Rect::new(area.x + left, area.y + top, area.width - left - right, area.height - top - bottom);
    // Words that are not to be broken in lines have the whole width.
    if own.and_then(|own| own.attribute("wrap")) == Some("none") {
        (area.x, area.width) = (0.0, 1.0);
    }
    let area = Rect::new(fraction(area.x), fraction(area.y), fraction(area.width), fraction(area.height));
    (area != whole && area.width > 0.0 && area.height > 0.0).then_some(area)
}

/// The direction and heads of a line: decker's line runs from the top-left corner to the
/// bottom-right one, or the other diagonal when flipped; its head is at its end, or at
/// its start when reversed. PowerPoint flips the line instead, and puts heads at its
/// tail (the end) or its head (the start).
fn line_ends(node: Node<'_, '_>, orientation: Orientation, shape: &mut Shape) {
    let heads = heads_of(node);
    if heads != Arrowheads::None {
        shape.kind = ShapeKind::Arrow;
    }
    if heads == Arrowheads::Both {
        shape.heads = heads;
    }
    shape.flip = orientation.flip_horizontal != orientation.flip_vertical;
    // Flipped left to right, the line's start and end change sides.
    shape.reverse = (heads == Arrowheads::Start) != orientation.flip_horizontal;
    shape.fill = None;
}

/// The shapes that draw the paths of one: each with the fill and the outline of `whole` when it has them, turned over as
/// the shape is. A path with neither is left out, as decker draws a line of its own on a shape with nothing at all.
fn in_pieces(whole: &Shape, pieces: Vec<Piece>, orientation: Orientation, heads: Arrowheads) -> Vec<Shape> {
    let mirror = mirrored(orientation.flip_horizontal, orientation.flip_vertical);
    let mut shapes: Vec<Shape> = pieces
        .into_iter()
        .map(|piece| Shape {
            kind: ShapeKind::Path,
            path: piece.nodes.iter().map(&mirror).collect(),
            closed: piece.closed,
            fill: whole.fill.filter(|_| piece.filled),
            stroke: whole.stroke.filter(|_| piece.stroked),
            heads: if piece.stroked && !piece.closed { heads } else { Arrowheads::None },
            ..Shape::default()
        })
        .collect();
    shapes.retain(|shape| shape.fill.is_some() || shape.stroke.is_some());
    if shapes.is_empty() {
        // Its words, if any, on nothing.
        shapes.push(Shape::default());
    }
    shapes
}

/// Turns the nodes of a path over, left to right or top to bottom.
pub(super) fn mirrored(across: bool, down: bool) -> impl Fn(&PathNode) -> PathNode {
    let turned = move |offset: Point| Point {
        x: if across { -offset.x } else { offset.x },
        y: if down { -offset.y } else { offset.y },
    };
    move |node| PathNode {
        point: Point {
            x: if across { fraction(1.0 - node.point.x) } else { node.point.x },
            y: if down { fraction(1.0 - node.point.y) } else { node.point.y },
        },
        before: node.before.map(turned),
        after: node.after.map(turned),
    }
}

/// The paths of a shape's own geometry (`a:custGeom`), in fractions of its rectangle, which is of `size`.
pub(super) fn custom_pieces(custom: Node<'_, '_>, size: (f64, f64)) -> Vec<Piece> {
    let guides = Guides::of_custom(custom, size);
    let paths = custom.descendants().filter(|node| is(*node, A, "path"));
    paths.flat_map(|path| path_pieces(path, &guides, size)).collect()
}

/// A path of `a:custGeom`. One that starts again, such as a ring and its hole, is filled as one, by a path that comes
/// back to its start after each part, and outlined part by part.
fn path_pieces(path: Node<'_, '_>, guides: &Guides<'_>, size: (f64, f64)) -> Vec<Piece> {
    // A path that does not say its own space is in that of the shape.
    let side = |name: &str, usual: f64| number(path, name).filter(|side| *side > 0.0).unwrap_or(usual);
    let mut pen = Pen::new((side("w", size.0), side("h", size.1)));
    let (filled, stroked) = (path.attribute("fill") != Some("none"), on(path, "stroke") != Some(false));
    let of = |node: Node<'_, '_>, name: &str| node.attribute(name).map_or(0.0, |word| guides.value(word));
    let place = |node: Node<'_, '_>| (of(node, "x"), of(node, "y"));
    for command in path.children().filter(Node::is_element) {
        let places: Vec<(f64, f64)> = children(command, A, "pt").map(place).collect();
        match (command.tag_name().name(), places.as_slice()) {
            ("moveTo", [(x, y)]) => {
                pen.piece(*x, *y, filled, stroked);
            }
            ("lnTo", [(x, y)]) => {
                pen.line(*x, *y);
            }
            ("cubicBezTo", [out, into, to]) => {
                pen.curve(*out, *into, *to);
            }
            ("quadBezTo", [control, to]) => {
                pen.quadratic(*control, *to);
            }
            ("arcTo", _) => {
                let of = |name: &str| of(command, name);
                pen.arc(of("wR"), of("hR"), of("stAng") / 60_000.0, of("swAng") / 60_000.0);
            }
            ("close", _) => {
                pen.close();
            }
            _ => {}
        }
    }
    let mut pieces = pen.pieces;
    let filled: Vec<Piece> = pieces.iter().filter(|piece| piece.has_inside()).cloned().collect();
    // One path that is closed is filled and outlined as it is; Office fills the others too, up to a straight way back.
    match filled.as_slice() {
        [] => {
            for piece in &mut pieces {
                piece.filled = false;
            }
            return pieces;
        }
        [only] if only.closed => return pieces,
        _ => {}
    }
    let around = joined(&filled);
    for piece in &mut pieces {
        piece.filled = false;
    }
    pieces.insert(0, Piece { nodes: around, closed: true, filled: true, stroked: false });
    pieces
}

/// Several paths as one, which comes back to its start after each.
pub(super) fn joined(pieces: &[Piece]) -> Vec<PathNode> {
    let mut around: Vec<PathNode> = Vec::new();
    let mut start = None;
    for piece in pieces {
        let Some(first) = piece.nodes.first().copied() else { continue };
        // A curved way back needs its handle, which is that of the first node.
        around.push(PathNode { before: None, ..first });
        around.extend(piece.nodes.iter().skip(1));
        around.push(PathNode { after: None, ..first });
        let start = *start.get_or_insert(first.point);
        around.push(PathNode { point: start, before: None, after: None });
    }
    around
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_powerpoint_makes_up_are_not_kept() {
        assert_eq!(own_name("TextBox 3"), "");
        assert_eq!(own_name("Straight Arrow Connector 12"), "");
        assert_eq!(own_name("Logo"), "Logo");
        assert_eq!(own_name("Step 2b"), "Step 2b");
    }
}
