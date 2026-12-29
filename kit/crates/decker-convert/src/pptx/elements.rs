//! Elements as shapes of a slide, a layout or the master.
//!
//! Every element is one shape of the part's list (`p:spTree`), with an id unique in the
//! part, a name (the element's, or its kind and id as PowerPoint names its own), and a
//! frame. Text boxes, shapes, formulas, Typst elements and outlines are `p:sp`, pictures
//! `p:pic` (`pictures.rs`), tables `p:graphicFrame` (`tables.rs`), groups `p:grpSp`.
//!
//! The elements of a group are placed in fractions of the group; PowerPoint places them
//! in the group's own space (`a:chOff`, `a:chExt`), which is written as the group's size
//! in points, so that a fraction is a length there.
//!
//! A shape whose text holds a formula is written twice, inside `mc:AlternateContent`:
//! with Office math for the programs that read Office 2010's extensions
//! (`Requires="a14"`), and with the formulas' sources for the others, as PowerPoint does.

use decker_slides::{
    Arrowheads, Element, ElementKind, Formula, Group, Layout, Outline, Paragraph, PathNode, PlaceholderStyle, Rect,
    Shape, ShapeKind, TextBody, TextBox, VerticalAlign,
};
use decker_text::{CharStyle, Color, Paint, Text};

use super::lists::paragraph_properties;
use super::looks::aligned;
use super::markup::{emu, fill, frame, geometry, outline, xml, Orientation};
use super::text::{with_run_properties, RunDefaults, CODE_FONT};
use super::{Part, Writer};
use crate::pptx::master::placeholder_tag;

/// The size of the space a path is drawn in: its points are fractions of the shape
/// written as 100 000ths, so that five decimals come back as they were.
const PATH_SPACE: f64 = 100_000.0;

/// The font of formulas, as PowerPoint writes it.
const MATH_FONT: &str = "Cambria Math";

/// An element about to be written: its id in the part, and where it stands.
pub(super) struct Placed<'e> {
    /// The element.
    pub element: &'e Element,
    /// Its id in the part.
    pub id: u32,
    /// Its rectangle in points, in the space of the list it is in.
    pub rect: Rect,
}

impl Placed<'_> {
    /// The non-visual properties every shape starts with (`p:cNvPr`): id, name, the
    /// description `description` gives (empty for none), and whether it is hidden until a
    /// build shows it.
    pub(super) fn identity(&self, description: &str) -> String {
        self.identity_titled(description, "")
    }

    /// [`Placed::identity`], with a title: what the element is, to those who see it too.
    pub(super) fn identity_titled(&self, description: &str, title: &str) -> String {
        let attrs = &self.element.attrs;
        let name = if attrs.name.is_empty() {
            format!("{} {}", self.element.kind.word(), self.id)
        } else {
            attrs.name.clone()
        };
        let description =
            if description.is_empty() { String::new() } else { format!(" descr=\"{}\"", xml(description)) };
        let title = if title.is_empty() { String::new() } else { format!(" title=\"{}\"", xml(title)) };
        let hidden = if super::builds::hidden(self.element) { " hidden=\"1\"" } else { "" };
        format!("<p:cNvPr id=\"{}\" name=\"{}\"{description}{title}{hidden}/>", self.id, xml(&name))
    }

    /// The frame of the shape, rotated as the element is.
    pub(super) fn frame(&self, tag: &str, orientation: Orientation) -> String {
        frame(tag, self.rect, Orientation { rotation: self.element.attrs.rotation, ..orientation })
    }
}

impl Writer<'_> {
    /// The shapes of a list of elements, the first at the back, their rectangles taken
    /// in `space` (the unit square for a slide, whose rectangles are in points; the
    /// group's size for its elements). `layout` is the layout as written, whose
    /// placeholders text boxes may fill. Gives the XML and the id of each element's shape.
    pub(super) fn shapes(
        &mut self,
        part: &mut Part,
        elements: &[Element],
        space: Rect,
        layout: Option<&Layout>,
    ) -> (String, Vec<u32>) {
        let mut out = String::new();
        let mut ids = Vec::new();
        self.held.extend(super::connectors::held(elements, space));
        for element in elements {
            let placed = Placed { element, id: part.next_id(), rect: element.attrs.rect.outside(&space) };
            ids.push(placed.id);
            out.push_str(&self.shape(part, &placed, layout));
        }
        super::connectors::attach(&mut out, elements, &ids, space);
        (out, ids)
    }

    /// The shape of one element.
    fn shape(&mut self, part: &mut Part, placed: &Placed<'_>, layout: Option<&Layout>) -> String {
        // An element's own language holds for its texts and formulas; one inside a group
        // without its own takes the group's.
        let outer = self.element_language.clone();
        if let Some(language) = &placed.element.attrs.language {
            self.element_language = Some(language.clone());
        }
        self.scale = self.scales.get(&placed.element.id).copied();
        let shape = self.shape_of(part, placed, layout);
        self.scale = None;
        self.element_language = outer;
        shape
    }

    /// The shape of one element, in the language set by [`Writer::shape`].
    fn shape_of(&mut self, part: &mut Part, placed: &Placed<'_>, layout: Option<&Layout>) -> String {
        match &placed.element.kind {
            ElementKind::Text(text_box) => {
                self.twice(part, Some(placed), |writer, part| writer.text_box(part, placed, text_box, layout))
            }
            ElementKind::Shape(shape) => {
                self.twice(part, Some(placed), |writer, part| writer.drawn(part, placed, shape))
            }
            ElementKind::Picture(picture) => self.picture(part, placed, picture),
            ElementKind::Video(video) => self.video(part, placed, video),
            ElementKind::Table(table) => {
                self.twice(part, Some(placed), |writer, part| writer.table(part, placed, table))
            }
            ElementKind::Formula(formula) => self.formula(part, placed, formula),
            ElementKind::Typst(typst) => self.typst(part, placed, typst),
            ElementKind::Outline(outline) => self.outline(part, placed, outline),
            ElementKind::References(references) => self.references(part, placed, references),
            // Written as a text and a table before: see `credits.rs`.
            ElementKind::Credits(_) | ElementKind::Symbols(_) => String::new(),
            ElementKind::Group(group) => self.group(part, placed, group),
        }
    }

    /// A shape written by `write`, twice when its text holds Office math: the second time
    /// as a picture (`placed`, on a slide), as PowerPoint does it, or with the formulas as their sources, for the
    /// programs that do not read Office math.
    ///
    /// `write` is a closure: a function written in place, which can use the variables
    /// around it (`placed`, `text_box`…). `impl Fn(…)` takes any such closure.
    pub(super) fn twice(
        &mut self,
        part: &mut Part,
        placed: Option<&Placed<'_>>,
        write: impl Fn(&mut Writer<'_>, &mut Part) -> String,
    ) -> String {
        self.wrote_math = false;
        let shape = write(self, part);
        if !self.wrote_math {
            return shape;
        }
        // The stand-in says again what the shape said: its problems are not reported twice.
        let said = self.diagnostics.len();
        let stand_in = placed.and_then(|placed| self.formula_picture(part, placed)).unwrap_or_else(|| {
            self.math_as_text = true;
            let stand_in = write(self, part);
            self.math_as_text = false;
            stand_in
        });
        self.wrote_math = false;
        self.diagnostics.truncate(said);
        format!(
            "<mc:AlternateContent><mc:Choice Requires=\"a14\">{shape}</mc:Choice>\
             <mc:Fallback>{stand_in}</mc:Fallback></mc:AlternateContent>"
        )
    }

    /// A text box: a placeholder of its layout when it fills one that is there, a text
    /// box of its own otherwise.
    fn text_box(
        &mut self,
        part: &mut Part,
        placed: &Placed<'_>,
        text_box: &TextBox,
        layout: Option<&Layout>,
    ) -> String {
        let tag =
            text_box.placeholder.as_deref().and_then(|name| layout.and_then(|layout| placeholder_tag(layout, name)));
        if let (Some(name), None) = (&text_box.placeholder, &tag) {
            let place = part.place.clone();
            let message = format!("A text box uses the placeholder “{name}”, which its layout does not have.");
            self.warn(&place, "pptx.placeholder", &message);
        }
        let kind = match &tag {
            Some(tag) => format!("<p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr>{tag}</p:nvPr>"),
            None => String::from("<p:cNvSpPr txBox=\"1\"/><p:nvPr/>"),
        };
        let name = text_box.placeholder.as_deref().unwrap_or_default();
        let style = self.placeholder_style(part, name);
        let body = aligned(&self.with_prefix(part, text_box), style.align, style.vertical);
        // A placeholder has its color from its layout.
        let own = if tag.is_some() { self.placeholder_text(part, name) } else { part.text };
        let free = std::mem::replace(&mut part.text, own);
        part.list = style;
        let text = self.body(part, "p:txBody", &body);
        part.list = PlaceholderStyle::default();
        part.text = free;
        format!(
            "<p:sp><p:nvSpPr>{}{kind}</p:nvSpPr><p:spPr>{}{}{}{}</p:spPr>{text}</p:sp>",
            placed.identity(""),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect"),
            fill(text_box.fill),
            outline(text_box.stroke, "")
        )
    }

    /// The text of a box that fills a placeholder with a prefix (`{{section}}: `), the
    /// prefix written before it: PowerPoint has nothing that adds text to a placeholder.
    fn with_prefix(&mut self, part: &Part, text_box: &TextBox) -> TextBody {
        let mut body = text_box.body.clone();
        let (Some(name), Some(rank)) = (&text_box.placeholder, part.slide) else { return body };
        let Some(slide) = self.presentation.slides().get(rank) else { return body };
        let resolved = self.presentation.layout_of(slide);
        let Some(placeholder) = resolved.as_ref().and_then(|layout| layout.placeholder(name)) else { return body };
        if placeholder.prefix.is_empty() {
            return body;
        }
        self.once("pptx.prefix", "Placeholder prefixes were written in the text of each slide.");
        let prefix = self.variables(Some(rank)).fill(&placeholder.prefix);
        match body.paragraphs.first_mut() {
            Some(first) => {
                let mut text = Text::plain(&prefix);
                text.append(std::mem::take(&mut first.text));
                first.text = text;
            }
            None => body.paragraphs.push(Paragraph::plain(&prefix)),
        }
        body
    }

    /// A drawn shape: a rectangle, an ellipse, a line, an arrow or a path, with its text.
    fn drawn(&mut self, part: &mut Part, placed: &Placed<'_>, shape: &Shape) -> String {
        if let Some((geometry, orientation)) = super::connectors::geometry_of(shape) {
            return format!(
                "<p:cxnSp><p:nvCxnSpPr>{}{}<p:nvPr/></p:nvCxnSpPr><p:spPr>{}{geometry}{}</p:spPr></p:cxnSp>",
                placed.identity(""),
                super::connectors::ends_of(placed.id),
                placed.frame("a:xfrm", orientation),
                outline(shape.stroke, line_heads(shape))
            );
        }
        let lines = matches!(shape.kind, ShapeKind::Line | ShapeKind::Arrow);
        let orientation = Orientation { flip_vertical: lines && shape.flip, ..Orientation::default() };
        let shape_geometry = match shape.kind {
            ShapeKind::Rectangle => geometry("rect"),
            ShapeKind::Ellipse => geometry("ellipse"),
            ShapeKind::Line | ShapeKind::Arrow => geometry("line"),
            ShapeKind::Path => path(&shape.path, shape.closed, shape.area),
        };
        let ends = line_heads(shape);
        // A line and an open path have no inside.
        let inside = if lines || (shape.kind == ShapeKind::Path && !shape.closed) { None } else { shape.fill };
        // The text of a shape is centered both ways unless it says otherwise.
        let centered = aligned(&shape.body, Some(decker_doc::Align::Center), Some(VerticalAlign::Middle));
        let mut text = self.body(part, "p:txBody", &centered);
        if let Some(area) = shape.area.filter(|_| shape.kind != ShapeKind::Path) {
            text = text.replacen("<a:bodyPr", &format!("<a:bodyPr{}", insets(area, shape.kind, placed.rect)), 1);
        }
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{shape_geometry}{}{}</p:spPr>{text}</p:sp>",
            placed.identity(""),
            placed.frame("a:xfrm", orientation),
            fill(inside),
            outline(shape.stroke, ends)
        )
    }

    /// A formula: a text box of one paragraph of Office math, with the source in its
    /// stand-in; a text box of its source when Office math cannot hold it.
    fn formula(&mut self, part: &mut Part, placed: &Placed<'_>, formula: &Formula) -> String {
        let defaults =
            RunDefaults { size: formula.size, font: Some(String::from(MATH_FONT)), ..RunDefaults::default() };
        let style = CharStyle { italic: true, color: formula.color, ..CharStyle::default() };
        let properties = self.properties(part, &style, &defaults);
        let colored = self.colors_here(part).in_formula(&formula.source).into_owned();
        let omml = match crate::docx::formula::omml(&self.symbols_here(), &colored) {
            Ok(omml) => omml,
            Err(why) => {
                let place = part.place.clone();
                let message = format!(
                    "Could not convert a formula to Office math: {why}. The formula source is \
                 written instead."
                );
                self.warn(&place, "pptx.formula", &message);
                return self.source_box(part, placed, formula);
            }
        };
        let paragraph = format!(
            "<a:p>{}<a14:m><m:oMathPara><m:oMathParaPr><m:jc m:val=\"centerGroup\"/></m:oMathParaPr>\
             <m:oMath>{}</m:oMath></m:oMathPara></a14:m><a:endParaRPr/></a:p>",
            paragraph_properties(Some(decker_doc::Align::Center), None, None, (0.0, 0.0), ""),
            with_run_properties(&omml, &properties)
        );
        let shape = format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/></p:spPr>\
             <p:txBody><a:bodyPr wrap=\"square\" rtlCol=\"0\" anchor=\"ctr\"/><a:lstStyle/>{paragraph}</p:txBody></p:sp>",
            placed.identity(formula.alt.trim()),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        );
        let stand_in = self.formula_picture(part, placed).unwrap_or_else(|| self.source_box(part, placed, formula));
        format!(
            "<mc:AlternateContent><mc:Choice Requires=\"a14\">{shape}</mc:Choice>\
             <mc:Fallback>{stand_in}</mc:Fallback></mc:AlternateContent>"
        )
    }

    /// A text box that shows the source of a formula as code, centered.
    fn source_box(&mut self, part: &mut Part, placed: &Placed<'_>, formula: &Formula) -> String {
        let text = Text::styled(&formula.source, CharStyle { code: true, ..CharStyle::default() });
        let paragraph =
            Paragraph { text, align: Some(decker_doc::Align::Center), size: formula.size, ..Paragraph::default() };
        let body = TextBody { paragraphs: vec![paragraph], align: Some(VerticalAlign::Middle), ..TextBody::default() };
        let text = self.body(part, "p:txBody", &body);
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/></p:spPr>{text}</p:sp>",
            placed.identity(formula.alt.trim()),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        )
    }

    /// A framed box of gray words standing in for what PowerPoint cannot draw, with a
    /// description.
    pub(super) fn framed_stand_in(
        &mut self,
        part: &mut Part,
        placed: &Placed<'_>,
        words: &str,
        description: &str,
    ) -> String {
        let grey = Paint::Fixed(Color { red: 0x80, green: 0x80, blue: 0x80 });
        let words = Text::styled(words, CharStyle { italic: true, color: Some(grey), ..CharStyle::default() });
        let paragraph = Paragraph { text: words, align: Some(decker_doc::Align::Center), ..Paragraph::default() };
        let body = TextBody { paragraphs: vec![paragraph], align: Some(VerticalAlign::Middle), ..TextBody::default() };
        let text = self.body(part, "p:txBody", &body);
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/>\
             <a:ln w=\"12700\">{}<a:prstDash val=\"dash\"/></a:ln></p:spPr>{text}</p:sp>",
            placed.identity(description),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect"),
            super::markup::solid(grey)
        )
    }

    /// An outline: the sections of the presentation as text, as they read on its slide. Before the first section none
    /// is stressed, nor gray.
    fn outline(&mut self, part: &mut Part, placed: &Placed<'_>, outline: &Outline) -> String {
        self.once("pptx.outline", "The outline was converted to text: PowerPoint does not update it.");
        let (current, _) = part.slide.map_or((None, None), |rank| self.presentation.section_of(rank));
        let grey = Paint::Fixed(Color { red: 0x80, green: 0x80, blue: 0x80 });
        let mut paragraphs = Vec::new();
        let mut in_current = false;
        for section in self.presentation.outline() {
            if section.level == 1 {
                in_current = Some(section.title.as_str()) == current;
            } else if !(in_current && outline.subsections) {
                continue;
            }
            let color = if in_current && section.level == 1 {
                outline.highlight.or(Some(self.accent(part)))
            } else {
                outline.color.or(current.map(|_| grey))
            };
            let style = CharStyle { bold: in_current && section.level == 1, color, ..CharStyle::default() };
            let bullet = (section.level == 2).then_some(1);
            let text = Text::styled(&section.title, style);
            paragraphs.push(Paragraph { text, bullet, size: outline.size, ..Paragraph::default() });
        }
        let body = TextBody { paragraphs, ..TextBody::default() };
        let text = self.body(part, "p:txBody", &body);
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/></p:spPr>{text}</p:sp>",
            placed.identity(""),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        )
    }

    /// A group: its elements in its own space, which is its size in points.
    fn group(&mut self, part: &mut Part, placed: &Placed<'_>, group: &Group) -> String {
        let rect = placed.rect;
        let space = Rect::new(0.0, 0.0, rect.width, rect.height);
        let turned = part.turned;
        part.turned |= placed.element.attrs.rotation != 0.0;
        let (children, _) = self.shapes(part, &group.elements, space, None);
        part.turned = turned;
        if group.elements.iter().any(|child| !child.attrs.steps.is_empty()) {
            let place = part.place.clone();
            self.warn(
                &place,
                "pptx.build",
                "PowerPoint builds a group as a whole: the builds inside the group were left out.",
            );
        }
        let rotation = placed.element.attrs.rotation;
        let orientation =
            if rotation == 0.0 { String::new() } else { format!(" rot=\"{}\"", super::markup::angle(rotation)) };
        format!(
            "<p:grpSp><p:nvGrpSpPr>{}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm{orientation}>\
             <a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/><a:chOff x=\"0\" y=\"0\"/>\
             <a:chExt cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm></p:grpSpPr>{children}</p:grpSp>",
            placed.identity(""),
            emu(rect.x),
            emu(rect.y),
            cx = emu(rect.width.max(0.0)),
            cy = emu(rect.height.max(0.0)),
        )
    }

    /// A framed placeholder with words in it, for what cannot be put in the file (a
    /// picture that is not there): it keeps the element's place.
    pub(super) fn stand_in(&mut self, part: &mut Part, placed: &Placed<'_>, words: &str) -> String {
        let grey = Paint::Fixed(Color { red: 0x80, green: 0x80, blue: 0x80 });
        let text = Text::styled(words, CharStyle { italic: true, color: Some(grey), ..CharStyle::default() });
        let paragraph = Paragraph {
            text,
            align: Some(decker_doc::Align::Center),
            font: Some(String::from(CODE_FONT)),
            ..Paragraph::default()
        };
        let body = TextBody { paragraphs: vec![paragraph], align: Some(VerticalAlign::Middle), ..TextBody::default() };
        let text = self.body(part, "p:txBody", &body);
        format!(
            "<p:sp><p:nvSpPr>{}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/>{}</p:spPr>{text}</p:sp>",
            placed.identity(""),
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect"),
            outline(Some(decker_slides::Stroke::new(grey, 1.0)), "")
        )
    }
}

/// The heads of an arrow or of an open path (`a:headEnd`, `a:tailEnd`).
fn line_heads(shape: &Shape) -> &'static str {
    // An arrow is a line with a head at its end, or at its start when reversed.
    let heads = match (shape.kind, shape.reverse) {
        (ShapeKind::Arrow, false) if shape.heads != Arrowheads::Both => Arrowheads::End,
        (ShapeKind::Arrow, true) if shape.heads != Arrowheads::Both => Arrowheads::Start,
        (ShapeKind::Arrow, _) => Arrowheads::Both,
        (ShapeKind::Path, _) if !shape.closed => shape.heads,
        _ => Arrowheads::None,
    };
    match heads {
        Arrowheads::None => "",
        Arrowheads::End => "<a:tailEnd type=\"triangle\"/>",
        Arrowheads::Start => "<a:headEnd type=\"triangle\"/>",
        Arrowheads::Both => "<a:headEnd type=\"triangle\"/><a:tailEnd type=\"triangle\"/>",
    }
}

/// The room around the text of a rectangle or an ellipse whose text is in an `area` of it, in shares: that of
/// PowerPoint around any text, and what is left of the part of the shape PowerPoint puts text in.
fn insets(area: Rect, kind: ShapeKind, rect: Rect) -> String {
    let inner = if kind == ShapeKind::Ellipse { (1.0 - std::f64::consts::FRAC_1_SQRT_2) / 2.0 } else { 0.0 };
    let room = |share: f64, side: f64, usual: f64| {
        let more = (share - inner) * side;
        emu(usual + if more.abs() < 0.01 { 0.0 } else { more }).max(0)
    };
    format!(
        " lIns=\"{}\" tIns=\"{}\" rIns=\"{}\" bIns=\"{}\"",
        room(area.x, rect.width, 7.2),
        room(area.y, rect.height, 3.6),
        room(1.0 - area.x - area.width, rect.width, 7.2),
        room(1.0 - area.y - area.height, rect.height, 3.6)
    )
}

/// A path as PowerPoint's own geometry (`a:custGeom`): a move to the first node, then a
/// line or a curve to each next one, and back to the first when it is closed. Its text goes in the `area` of it, in
/// shares; in all of it when it says none.
pub(super) fn path(nodes: &[PathNode], closed: bool, area: Option<Rect>) -> String {
    let point =
        |x: f64, y: f64| format!("<a:pt x=\"{}\" y=\"{}\"/>", (x * PATH_SPACE).round(), (y * PATH_SPACE).round());
    let mut out = String::new();
    if let Some(first) = nodes.first() {
        out.push_str(&format!("<a:moveTo>{}</a:moveTo>", point(first.point.x, first.point.y)));
        // `windows(2)` gives each node with the next one.
        for pair in nodes.windows(2) {
            out.push_str(&segment(&pair[0], &pair[1], &point));
        }
        if closed && nodes.len() > 1 {
            if let Some(last) = nodes.last() {
                // A straight way back needs nothing: closing the path draws it.
                if last.after.is_some() || first.before.is_some() {
                    out.push_str(&segment(last, first, &point));
                }
            }
            out.push_str("<a:close/>");
        }
    }
    let no_fill = if closed { "" } else { " fill=\"none\"" };
    // The place of the text is in the units of the shape: guides say it in shares.
    let (guides, rect) = match area {
        None => (String::from("<a:gdLst/>"), "<a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/>"),
        Some(area) => {
            let guide = |name: &str, side: &str, at: f64| {
                format!("<a:gd name=\"{name}\" fmla=\"*/ {side} {} 100000\"/>", super::markup::share(at))
            };
            let guides = [
                guide("textLeft", "w", area.x),
                guide("textTop", "h", area.y),
                guide("textRight", "w", area.x + area.width),
                guide("textBottom", "h", area.y + area.height),
            ];
            let rect = "<a:rect l=\"textLeft\" t=\"textTop\" r=\"textRight\" b=\"textBottom\"/>";
            (format!("<a:gdLst>{}</a:gdLst>", guides.concat()), rect)
        }
    };
    format!(
        "<a:custGeom><a:avLst/>{guides}<a:ahLst/><a:cxnLst/>{rect}<a:pathLst>\
         <a:path w=\"{space}\" h=\"{space}\"{no_fill}>{out}</a:path></a:pathLst></a:custGeom>",
        space = PATH_SPACE
    )
}

/// The piece of a path from one node to the next: a line, or a cubic curve when either
/// has a handle on that side.
///
/// `&dyn Fn(f64, f64) -> String` is a reference to any function or closure of that
/// shape: here the closure that writes a point.
fn segment(from: &PathNode, to: &PathNode, point: &dyn Fn(f64, f64) -> String) -> String {
    if from.after.is_none() && to.before.is_none() {
        return format!("<a:lnTo>{}</a:lnTo>", point(to.point.x, to.point.y));
    }
    let out = from.after.unwrap_or_default();
    let into = to.before.unwrap_or_default();
    format!(
        "<a:cubicBezTo>{}{}{}</a:cubicBezTo>",
        point(from.point.x + out.x, from.point.y + out.y),
        point(to.point.x + into.x, to.point.y + into.y),
        point(to.point.x, to.point.y)
    )
}
