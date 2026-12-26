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
    Changes, ElementAttrs, ElementKind, Formula, Group, Operation, PathNode, Placeholder, PlaceholderStyle, Point,
    Rect, Shape, ShapeKind, Step, Stroke, TextBody, TextBox, TypstBox, VerticalAlign,
};
use decker_text::Paint;
use roxmltree::Node;

use super::master::{aligned, kind_of, placeholder_of, Spot};
use super::xml::{child, children, descendant, is, number, on, A, P};
use super::{presets, Reader, Sheet};

/// The words decker's export writes in the placeholder of a Typst element.
const TYPST_WORDS: &str = "Typst drawing";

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
        super::text::dress(&mut paragraph.text, Some(color), false);
    }
}

impl Reader<'_> {
    /// The elements of the shapes `nodes`, measured in `space`.
    pub(super) fn shapes(&mut self, sheet: &Sheet, nodes: &[Node<'_, '_>], space: &Space) -> Vec<Read> {
        let mut out = Vec::new();
        for node in nodes {
            let read = match node.tag_name().name() {
                "sp" => self.sp(sheet, *node, space),
                "cxnSp" => self.connector(sheet, *node, space),
                "pic" => self.picture(sheet, *node, space),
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

    /// A `p:sp`: a text box, a placeholder, a formula, a Typst element's placeholder, a
    /// drawn shape, or a shape filled with a picture (read as the picture).
    fn sp(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let filled = child(node, P, "spPr").and_then(|properties| child(properties, A, "blipFill"));
        if filled.is_some_and(|fill| descendant(fill, A, "blip").is_some()) {
            return self.picture(sheet, node, space);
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
            if xfrm.is_none() {
                attrs.rect = spot.as_ref().and_then(|spot| spot.rect).unwrap_or_default();
            }
            let inherit = spot.as_ref().map(|spot| spot.style.clone()).unwrap_or_default();
            self.in_number = spot.as_ref().is_some_and(|spot| spot.kind == "sldNum");
            let mut body = body.map(|body| self.body(sheet, body, &inherit)).unwrap_or_default();
            colored(&mut body, sheet, node, inherit.color);
            self.in_number = false;
            let placeholder = spot.map(|spot| spot.name);
            let (fill, stroke) = (self.fill(sheet, node), self.stroke(sheet, node));
            let kind = ElementKind::Text(TextBox { placeholder, body, fill, stroke });
            return Some(Read { id, attrs, kind });
        }
        if text_box {
            if let Some(formula) = body.and_then(|body| self.lone_formula(sheet, body)) {
                return Some(Read { id, attrs, kind: ElementKind::Formula(formula) });
            }
            let mut body = body.map(|body| self.free_body(sheet, body)).unwrap_or_default();
            colored(&mut body, sheet, node, None);
            let (fill, stroke) = (self.fill(sheet, node), self.stroke(sheet, node));
            let kind = ElementKind::Text(TextBox { placeholder: None, body, fill, stroke });
            return Some(Read { id, attrs, kind });
        }
        let mut body = body.map(|body| self.free_body(sheet, body)).unwrap_or_default();
        colored(&mut body, sheet, node, None);
        // What decker's own export draws for a Typst element: its source is the description.
        let dashed = properties.and_then(|properties| descendant(properties, A, "prstDash")).is_some();
        if dashed && !description.is_empty() && body.to_plain() == TYPST_WORDS {
            return Some(Read { id, attrs, kind: ElementKind::Typst(TypstBox { source: description }) });
        }
        let mut shape = self.drawn(sheet, node, orientation);
        shape.body = in_a_shape(body);
        Some(Read { id, attrs, kind: ElementKind::Shape(shape) })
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
        let source = self.formula_source(sheet, display);
        let run = descendant(display, A, "rPr");
        let size = run.and_then(|run| number(run, "sz")).map(|size| size / 100.0);
        let color = run.and_then(|run| child(run, A, "solidFill")).and_then(|fill| sheet.scheme.paint_in(fill));
        let color = sheet.chosen(color);
        Some(Formula { source, size, color, ..Formula::default() })
    }

    /// A drawn shape, from its geometry, fill and outline (its text is read apart).
    fn drawn(&mut self, sheet: &Sheet, node: Node<'_, '_>, orientation: Orientation) -> Shape {
        let properties = child(node, P, "spPr");
        let preset = properties.and_then(|properties| child(properties, A, "prstGeom"));
        let preset = preset.and_then(|preset| preset.attribute("prst")).unwrap_or("rect");
        let custom = properties.and_then(|properties| child(properties, A, "custGeom"));
        let mut shape = Shape { fill: self.fill(sheet, node), stroke: self.stroke(sheet, node), ..Shape::default() };
        if let Some(custom) = custom {
            self.path(sheet, custom, &mut shape);
            return shape;
        }
        shape.kind = match preset {
            "rect" => ShapeKind::Rectangle,
            "ellipse" => ShapeKind::Ellipse,
            "line" | "straightConnector1" | "bentConnector2" | "bentConnector3" | "curvedConnector3" => ShapeKind::Line,
            other => {
                let drawn = properties.and_then(|properties| {
                    let (width, height) = presets::frame_size(properties);
                    presets::outline(properties, width, height)
                });
                if let Some(path) = drawn {
                    shape.path = path;
                    shape.closed = true;
                    shape.kind = ShapeKind::Path;
                    return shape;
                }
                let message = format!("An unsupported shape ({other}) was converted to a rectangle.");
                self.warn(&sheet.place, "pptx.geometry", &message);
                ShapeKind::Rectangle
            }
        };
        if shape.kind == ShapeKind::Line {
            line_ends(node, orientation, &mut shape);
        }
        shape
    }

    /// A connector (`p:cxnSp`): a line, or an arrow when it has a head.
    fn connector(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, _) = identity(node);
        let xfrm = child(node, P, "spPr").and_then(|properties| child(properties, A, "xfrm"));
        let (rect, orientation) = xfrm.map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        attrs.rotation = orientation.rotation;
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
        // A group that does not say its own space has the space of its frame.
        let unit = |own: Option<f64>, outer: f64| own.filter(|own| *own > 0.0).unwrap_or(outer).max(1.0);
        let inner = Space {
            offset: (value("chOff", "x").unwrap_or(0.0), value("chOff", "y").unwrap_or(0.0)),
            unit: (unit(value("chExt", "cx"), extent.0), unit(value("chExt", "cy"), extent.1)),
        };
        let nodes = super::xml::elements(node);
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
            if uri.ends_with("/chart") {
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
        self.body(sheet, body, &style)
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
                return Some(Stroke { color: sheet.drawn(color), width });
            }
        }
        sheet.scheme.softened(reference?).map(|color| Stroke { color: sheet.drawn(color), width })
    }

    /// The width of the line of the theme part a reference means (`a:lnStyleLst`, counted from 1).
    fn line_of_theme(&self, sheet: &Sheet, reference: Node<'_, '_>) -> Option<f64> {
        let rank = (number(reference, "idx")? as usize).checked_sub(1)?;
        let text = self.package.text(&sheet.theme_part)?;
        let tree = roxmltree::Document::parse(&text).ok()?;
        let line = descendant(tree.root_element(), A, "lnStyleLst")?.children().filter(Node::is_element).nth(rank)?;
        number(line, "w")
    }

    /// A shape's own geometry (`a:custGeom`) as a path, in fractions of its rectangle:
    /// its first path, the others reported.
    fn path(&mut self, sheet: &Sheet, custom: Node<'_, '_>, shape: &mut Shape) {
        shape.kind = ShapeKind::Path;
        let mut paths = custom.descendants().filter(|node| is(*node, A, "path"));
        let Some(path) = paths.next() else { return };
        if paths.next().is_some() {
            self.warn(&sheet.place, "pptx.path", "Only the first path of a shape with several paths was kept.");
        }
        let (nodes, closed, arcs) = path_nodes(path);
        if arcs {
            self.warn(&sheet.place, "pptx.path", "Arcs in a path were converted to straight lines.");
        }
        shape.path = nodes;
        shape.closed = closed;
        if !closed || path.attribute("fill") == Some("none") {
            shape.fill = None;
        }
    }
}

/// The placeholder a slide's placeholder takes from: by its index, else by its kind.
pub(super) fn find_spot<'s>(spots: &'s [Spot], kind: &str, index: u32) -> Option<&'s Spot> {
    let by_index = (index > 0).then(|| spots.iter().find(|spot| spot.index == index)).flatten();
    by_index.or_else(|| spots.iter().find(|spot| spot.kind == kind))
}

/// The direction and heads of a line: decker's line runs from the top-left corner to the
/// bottom-right one, or the other diagonal when flipped; its head is at its end, or at
/// its start when reversed. PowerPoint flips the line instead, and puts heads at its
/// tail (the end) or its head (the start).
fn line_ends(node: Node<'_, '_>, orientation: Orientation, shape: &mut Shape) {
    let line = child(node, P, "spPr").and_then(|properties| child(properties, A, "ln"));
    let has_head = |tag: &str| {
        line.and_then(|line| child(line, A, tag))
            .and_then(|end| end.attribute("type"))
            .is_some_and(|kind| kind != "none")
    };
    let (at_end, at_start) = (has_head("tailEnd"), has_head("headEnd"));
    if at_end || at_start {
        shape.kind = ShapeKind::Arrow;
    }
    shape.flip = orientation.flip_horizontal != orientation.flip_vertical;
    // Flipped left to right, the line's start and end change sides.
    shape.reverse = (at_start && !at_end) != orientation.flip_horizontal;
    shape.fill = None;
}

/// The nodes of a path of `a:custGeom`, in fractions of its own size, whether it is
/// closed, and whether it had arcs (read as straight lines).
fn path_nodes(path: Node<'_, '_>) -> (Vec<PathNode>, bool, bool) {
    let width = number(path, "w").filter(|width| *width > 0.0).unwrap_or(1.0);
    let height = number(path, "h").filter(|height| *height > 0.0).unwrap_or(1.0);
    // Fractions are kept to five decimals, as decker's export writes them.
    let point = |node: Node<'_, '_>| Point {
        x: fraction(number(node, "x").unwrap_or(0.0) / width),
        y: fraction(number(node, "y").unwrap_or(0.0) / height),
    };
    let mut nodes: Vec<PathNode> = Vec::new();
    let (mut closed, mut arcs) = (false, false);
    for command in path.children().filter(Node::is_element) {
        let points: Vec<Point> = children(command, A, "pt").map(point).collect();
        match (command.tag_name().name(), points.as_slice()) {
            ("moveTo" | "lnTo", [to]) => nodes.push(PathNode { point: *to, before: None, after: None }),
            ("cubicBezTo", [out, into, to]) => curve(&mut nodes, *out, *into, *to),
            ("quadBezTo", [control, to]) => {
                // A quadratic curve is the cubic whose handles are two thirds of the way
                // to its control point.
                let from = nodes.last().map(|last| last.point).unwrap_or_default();
                let toward = |start: Point| Point {
                    x: start.x + (control.x - start.x) * 2.0 / 3.0,
                    y: start.y + (control.y - start.y) * 2.0 / 3.0,
                };
                curve(&mut nodes, toward(from), toward(*to), *to);
            }
            ("arcTo", _) => arcs = true,
            ("close", _) => closed = true,
            _ => {}
        }
    }
    // A curved way back to the start ends on the first node: the two are one.
    if closed && nodes.len() > 2 {
        if let (Some(first), Some(last)) = (nodes.first().copied(), nodes.last().copied()) {
            if first.point == last.point {
                nodes.pop();
                if let Some(first) = nodes.first_mut() {
                    first.before = last.before;
                }
            }
        }
    }
    (nodes, closed, arcs)
}

/// A cubic curve from the last node to `to`, its handles `out` and `into` as points:
/// they become offsets from their nodes, none when at the node.
fn curve(nodes: &mut Vec<PathNode>, out: Point, into: Point, to: Point) {
    let offset = |handle: Point, from: Point| {
        let offset = Point { x: fraction(handle.x - from.x), y: fraction(handle.y - from.y) };
        (offset != Point::default()).then_some(offset)
    };
    if let Some(last) = nodes.last_mut() {
        last.after = offset(out, last.point);
    }
    nodes.push(PathNode { point: to, before: offset(into, to), after: None });
}

/// A fraction kept to five decimals.
fn fraction(value: f64) -> f64 {
    (value * 100_000.0).round() / 100_000.0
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
