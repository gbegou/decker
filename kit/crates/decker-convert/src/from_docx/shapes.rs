//! Shapes drawn by hand in Word: lines, arrows, forms, their groups and the sheets they are drawn on.
//!
//! Word draws them as PowerPoint does (DrawingML), around words of its own format. Their XML is written again as that
//! of a slide (`p:sp`, `p:grpSp`), their words as those of a slide, and the PowerPoint importer reads the whole: the
//! drawing then opens in the canvas of decker Stage, like a diagram.
//!
//! Shapes that float beside one paragraph, placed from the same edges, are one drawing, with the pictures they are drawn
//! over: that is how a sketch is made without a group. Text boxes alone, or grouped with pictures, are not drawings:
//! their paragraphs are text of the document, which a caption most often is (`graphics.rs`). So are, in a drawing, a
//! caption, a table and a picture in a box.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use roxmltree::Node;

use super::floats::Drawing;
use super::graphics::is_boxed;
use super::package::{attr, child, is, on, value, A, PIC, R, WP};
use super::styles::Role;
use super::Importer;
use crate::from_pptx::smartart::{shapes_as_drawing, Piece};
use crate::symbol_fonts;

/// A shape of Word (`wps:`).
const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
/// A group of shapes of Word (`wpg:`).
const WPG: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";
/// A sheet shapes are drawn on (`wpc:`).
const WPC: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas";
/// PresentationML (`p:`), which the shapes are written in for the PowerPoint importer.
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// Points in an English Metric Unit.
const POINTS_PER_EMU: f64 = 1.0 / 12_700.0;

/// How many letters a rectangle holds at most as a shape: one with more is a text box, whatever it was drawn with.
const FEW_LETTERS: usize = 200;

/// The size of the words of a file that says none, in half-points.
const USUAL_SIZE: f64 = 20.0;

/// What a drawing holds: a shape, a group, a sheet; `None` for a picture or a graphic.
fn root<'a, 'input>(drawing: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let data = drawing.descendants().find(|node| node.has_tag_name((A, "graphicData")))?;
    let own = |node: &Node<'_, '_>| {
        node.has_tag_name((WPS, "wsp")) || node.has_tag_name((WPG, "wgp")) || node.has_tag_name((WPC, "wpc"))
    };
    data.children().find(own)
}

/// The words of a shape, in Word's paragraphs.
fn content<'a, 'input>(shape: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let holder = shape.children().find(|node| node.has_tag_name((WPS, "txbx")))?;
    child(holder, "txbxContent")
}

/// The plain letters of a node.
fn letters(node: Node<'_, '_>) -> String {
    node.descendants().filter(|inner| is(*inner, "t")).filter_map(|inner| inner.text()).collect()
}

/// The form a shape is drawn with: `rect` for one that says none.
fn form<'a>(shape: Node<'a, '_>) -> &'a str {
    let properties = shape.children().find(|node| node.has_tag_name((WPS, "spPr")));
    let mut forms = properties.into_iter().flat_map(|properties| properties.children());
    match forms.find(|node| node.has_tag_name((A, "prstGeom")) || node.has_tag_name((A, "custGeom"))) {
        Some(own) if own.has_tag_name((A, "custGeom")) => "free",
        own => own.and_then(|own| own.attribute("prst")).unwrap_or("rect"),
    }
}

/// Whether a shape is there for its words: a text box, or a rectangle with many of them.
fn is_a_text_box(shape: Node<'_, '_>) -> bool {
    let named = shape.children().find(|node| node.has_tag_name((WPS, "cNvSpPr")));
    let says = named.and_then(|own| own.attribute("txBox")).is_some_and(|own| own == "1" || own == "true");
    says || (form(shape) == "rect" && content(shape).is_some_and(|words| letters(words).chars().count() > FEW_LETTERS))
}

/// Whether a drawing is one of shapes: not a picture, a graphic, nor text boxes with or without pictures.
pub(super) fn is_drawn(drawing: Node<'_, '_>) -> bool {
    let Some(root) = root(drawing) else { return false };
    let shapes = root.descendants().filter(|node| node.has_tag_name((WPS, "wsp")) && !is_boxed(*node, drawing));
    // A picture that fills the only shape is a picture.
    let filled = root.has_tag_name((WPS, "wsp")) && root.descendants().any(|node| node.has_tag_name((A, "blip")));
    !filled && shapes.into_iter().any(|shape| !is_a_text_box(shape))
}

/// Where a floating drawing is: what its places are measured from, and its corner and size, in points.
fn anchor<'a>(drawing: Node<'a, '_>) -> Option<([&'a str; 2], [f64; 4])> {
    let anchor = drawing.children().find(|node| node.has_tag_name((WP, "anchor")))?;
    let part = |name: &str| anchor.children().find(|node| node.has_tag_name((WP, name)));
    let place = |name: &str| {
        let own = part(name)?;
        let offset = own.children().find(|node| node.has_tag_name((WP, "posOffset")))?;
        Some((own.attribute("relativeFrom")?, offset.text()?.trim().parse::<f64>().ok()? * POINTS_PER_EMU))
    };
    let ((across, x), (down, y)) = (place("positionH")?, place("positionV")?);
    let side = |name: &str| Some(part("extent")?.attribute(name)?.parse::<f64>().ok()? * POINTS_PER_EMU);
    Some(([across, down], [x, y, side("cx")?, side("cy")?]))
}

/// Whether two rectangles (corner and size) meet.
fn meet(one: [f64; 4], other: [f64; 4]) -> bool {
    let along = |at: usize| one[at] < other[at] + other[at + 2] && other[at] < one[at] + one[at + 2];
    along(0) && along(1)
}

/// Text as XML has it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The drawings made of the shapes of a paragraph, each once.
#[derive(Debug, Default)]
pub(super) struct Drawn(BTreeSet<usize>);

/// What becomes of a drawing.
pub(super) enum Shapes {
    /// It is not one of shapes.
    Others,
    /// It is part of a drawing made before.
    Done,
    /// It is a drawing.
    Made(Drawing),
}

impl Importer<'_> {
    /// The drawing of the shapes a node of the text begins.
    pub(super) fn shapes(&mut self, node: Node<'_, '_>) -> Shapes {
        if self.drawn.0.contains(&node.range().start) {
            return Shapes::Done;
        }
        let together = beside(node);
        if together.is_empty() {
            return Shapes::Others;
        }
        self.drawn.0.extend(together.iter().map(|one| one.range().start));
        let corner = together.iter().filter_map(|one| anchor(*one)).map(|(_, [x, y, ..])| (x, y));
        let corner = corner.reduce(|one, other| (one.0.min(other.0), one.1.min(other.1))).unwrap_or((0.0, 0.0));
        let sizes = Sizes::read(self.package.text("word/styles.xml").as_deref());
        let mut pieces = Vec::new();
        for one in &together {
            let place = anchor(*one).filter(|_| together.len() > 1).map_or((0.0, 0.0), |(_, [x, y, ..])| (x, y));
            let at = if together.len() > 1 { (place.0 - corner.0, place.1 - corner.1) } else { (0.0, 0.0) };
            let Some(shapes) = root(*one).or_else(|| one.descendants().find(|node| node.has_tag_name((PIC, "pic"))))
            else {
                continue;
            };
            let mut inside = String::new();
            // A sheet has its own places, from its corner; any other drawing is one shape, at its corner.
            let sheet = shapes.has_tag_name((WPC, "wpc"));
            if sheet {
                for inner in shapes.children().filter(Node::is_element) {
                    self.written(inner, &sizes, &mut inside);
                }
            } else {
                self.written(shapes, &sizes, &mut inside);
            }
            pieces.push(Piece { xml: slide(shapes, &inside), at, whole: sheet });
        }
        let Some((drawn, size)) = shapes_as_drawing(self.around(), &pieces) else { return Shapes::Others };
        self.once("docx.shapes", "Shapes were converted to drawings: they are changed with \"Edit drawing\".");
        Shapes::Made(self.drawing_made(node, "shapes", drawn, size))
    }

    /// Whether the words of a box are text of the document rather than of the drawing it is in: a caption, or what a
    /// drawing does not hold.
    pub(super) fn is_apart(&self, words: Node<'_, '_>) -> bool {
        words.descendants().any(|node| {
            is(node, "tbl")
                || is(node, "drawing")
                || is(node, "pict")
                || (is(node, "instrText") && node.text().is_some_and(|text| text.trim_start().starts_with("SEQ")))
                || (is(node, "fldSimple")
                    && attr(node, "instr").is_some_and(|text| text.trim_start().starts_with("SEQ")))
                || (is(node, "p") && self.styles.role(value(child(node, "pPr"), "pStyle"), None) == Role::Caption)
        })
    }

    /// Writes a shape, a group or a picture as a slide has them.
    fn written(&self, node: Node<'_, '_>, sizes: &Sizes, out: &mut String) {
        let source = node.document().input_text();
        let part = |name: &str| node.children().find(|inner| inner.is_element() && inner.tag_name().name() == name);
        let slice = |name: &str| part(name).map(|inner| &source[inner.range()]).unwrap_or_default();
        let named = part("cNvPr").and_then(|own| own.attribute("name")).unwrap_or_default();
        let named = format!("<p:cNvPr id=\"0\" name=\"{}\"/>", escaped(named));
        match node.tag_name().name() {
            "wsp" => {
                let words = content(node).filter(|words| !self.is_apart(*words));
                if words.is_none() && content(node).is_some() && is_a_text_box(node) {
                    return;
                }
                let box_or_not = if is_a_text_box(node) { " txBox=\"1\"" } else { "" };
                let _ = write!(
                    out,
                    "<p:sp><p:nvSpPr>{named}<p:cNvSpPr{box_or_not}/></p:nvSpPr>{}{}",
                    slice("spPr"),
                    slice("style")
                );
                if let Some(words) = words {
                    out.push_str("<p:txBody><a:bodyPr");
                    for one in part("bodyPr").into_iter().flat_map(|own| own.attributes()) {
                        if one.namespace().is_none() {
                            let _ = write!(out, " {}=\"{}\"", one.name(), escaped(one.value()));
                        }
                    }
                    out.push_str("/>");
                    paragraphs(words, sizes, out);
                    out.push_str("</p:txBody>");
                }
                out.push_str("</p:sp>");
            }
            "wgp" | "grpSp" => {
                let _ = write!(out, "<p:grpSp><p:nvGrpSpPr>{named}</p:nvGrpSpPr>{}", slice("grpSpPr"));
                for inner in node.children().filter(Node::is_element) {
                    self.written(inner, sizes, out);
                }
                out.push_str("</p:grpSp>");
            }
            "pic" | "graphicFrame" => out.push_str(&source[node.range()]),
            // What a program that knows more reads: the first choice, as elsewhere.
            "AlternateContent" => {
                let choice = node.children().find(|inner| inner.tag_name().name() == "Choice");
                for inner in choice.into_iter().flat_map(|choice| choice.children()).filter(Node::is_element) {
                    self.written(inner, sizes, out);
                }
            }
            _ => {}
        }
    }
}

/// Writes the paragraphs of a box as a slide has them: their words, with their size, color and form.
fn paragraphs(words: Node<'_, '_>, sizes: &Sizes, out: &mut String) {
    let inside = |node: &Node<'_, '_>, name: &str| {
        node.ancestors().skip(1).take_while(|above| *above != words).any(|above| is(above, name))
    };
    for paragraph in words.descendants().filter(|node| is(*node, "p")) {
        let properties = child(paragraph, "pPr");
        let align = match value(properties, "jc") {
            Some("center") => "ctr",
            Some("right" | "end") => "r",
            Some("both" | "distribute") => "just",
            _ => "l",
        };
        let _ = write!(out, "<a:p><a:pPr algn=\"{align}\"/>");
        let usual = sizes.of(value(properties, "pStyle"));
        for run in paragraph.descendants().filter(|node| is(*node, "r") && !inside(node, "del")) {
            let mut text = String::new();
            for inner in run.children().filter(Node::is_element) {
                match inner.tag_name().name() {
                    "t" => text.push_str(inner.text().unwrap_or_default()),
                    "tab" => text.push(' '),
                    "noBreakHyphen" => text.push('\u{2011}'),
                    "sym" => {
                        let code = attr(inner, "char").and_then(|code| u32::from_str_radix(code, 16).ok());
                        let sign = code.and_then(char::from_u32).map(String::from).unwrap_or_default();
                        text.push_str(&symbol_fonts::shown(attr(inner, "font").unwrap_or_default(), &sign));
                    }
                    "br" | "cr" => {
                        words_of(run, &std::mem::take(&mut text), usual, out);
                        out.push_str("<a:br/>");
                    }
                    _ => {}
                }
            }
            words_of(run, &text, usual, out);
        }
        // A formula is kept as its letters.
        for formula in paragraph.descendants().filter(|node| node.tag_name().name() == "oMath") {
            let text: String = formula
                .descendants()
                .filter(|inner| inner.tag_name().name() == "t")
                .filter_map(|inner| inner.text())
                .collect();
            words_of(formula, &text, usual, out);
        }
        out.push_str("</a:p>");
    }
}
/// Writes words with the form of a run.
fn words_of(run: Node<'_, '_>, text: &str, usual: f64, out: &mut String) {
    if text.is_empty() {
        return;
    }
    let properties = child(run, "rPr");
    let size = value(properties, "sz").and_then(|size| size.parse::<f64>().ok()).unwrap_or(usual);
    let _ = write!(out, "<a:r><a:rPr sz=\"{:.0}\"", size * 50.0);
    for (name, form) in [("b", " b=\"1\""), ("i", " i=\"1\""), ("strike", " strike=\"sngStrike\"")] {
        if on(properties, name) {
            out.push_str(form);
        }
    }
    if value(properties, "u").is_some_and(|line| line != "none") {
        out.push_str(" u=\"sng\"");
    }
    match value(properties, "vertAlign") {
        Some("superscript") => out.push_str(" baseline=\"30000\""),
        Some("subscript") => out.push_str(" baseline=\"-25000\""),
        _ => {}
    }
    out.push('>');
    let color = value(properties, "color").filter(|color| color.len() == 6 && color.is_ascii());
    if let Some(color) = color.filter(|color| u32::from_str_radix(color, 16).is_ok()) {
        let _ = write!(out, "<a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill>");
    }
    let _ = write!(out, "</a:rPr><a:t>{}</a:t></a:r>", escaped(text));
}
/// The drawings a node of the text begins a drawing with: itself, and those that float beside the same paragraph from
/// the same edges. None when no shape is among them.
fn beside<'a, 'input>(node: Node<'a, 'input>) -> Vec<Node<'a, 'input>> {
    let alone = || if is_drawn(node) { vec![node] } else { Vec::new() };
    let Some((edges, own)) = anchor(node) else { return alone() };
    let Some(paragraph) = node.ancestors().find(|above| is(*above, "p")) else { return alone() };
    let old = |one: &Node<'_, '_>| one.ancestors().any(|above| above.tag_name().name() == "Fallback");
    let like = paragraph.descendants().filter(|one| is(*one, "drawing") && !old(one) && !is_boxed(*one, paragraph));
    let like: Vec<_> = like
        .filter_map(|one| anchor(one).filter(|(from, _)| *from == edges).map(|(_, frame)| (one, frame, is_drawn(one))))
        .collect();
    let shapes: Vec<[f64; 4]> = like.iter().filter(|(.., drawn)| *drawn).map(|(_, frame, _)| *frame).collect();
    let is_pictured =
        |one: Node<'_, '_>| one.descendants().any(|inner| inner.has_tag_name((PIC, "pic"))) && root(one).is_none();
    let is_in = |one: Node<'_, '_>, frame: [f64; 4], drawn: bool| {
        drawn || (is_pictured(one) && shapes.iter().any(|shape| meet(*shape, frame)))
    };
    if !is_in(node, own, is_drawn(node)) {
        return Vec::new();
    }
    like.into_iter().filter(|(one, frame, drawn)| is_in(*one, *frame, *drawn)).map(|(one, ..)| one).collect()
}

/// Shapes in the tree of a slide, with the names of namespaces of the node they are from. Those of Word's shapes and
/// pictures become that of slides, whose parts have the same names.
fn slide(node: Node<'_, '_>, shapes: &str) -> String {
    let mut spaces = format!("xmlns:p=\"{P}\" xmlns:a=\"{A}\" xmlns:r=\"{R}\"");
    let mut known = BTreeSet::from(["p", "a", "r"]);
    // Those of a node and of all inside it: a prefix may be given where it is used.
    for space in node.namespaces() {
        if let Some(name) = space.name().filter(|name| *name != "xml" && known.insert(name)) {
            let _ = write!(spaces, " xmlns:{name}=\"{}\"", escaped(space.uri()));
        }
    }
    let mut out = format!("<p:spTree {spaces}>{shapes}</p:spTree>");
    for old in [WPS, WPG, WPC, PIC] {
        out = out.replace(old, P);
    }
    out
}

/// The sizes of the words of the styles of paragraphs, in half-points.
#[derive(Debug, Default)]
struct Sizes {
    /// That of a paragraph whose style says none.
    usual: Option<f64>,
    /// The usual style.
    normal: Option<String>,
    /// The size a style says, and the style it is made from.
    styles: std::collections::HashMap<String, (Option<f64>, Option<String>)>,
}

impl Sizes {
    /// The sizes of `word/styles.xml`.
    fn read(styles: Option<&str>) -> Sizes {
        let mut out = Sizes::default();
        let Some(tree) = styles.and_then(|text| roxmltree::Document::parse(text).ok()) else { return out };
        let size = |node: Node<'_, '_>| value(child(node, "rPr"), "sz").and_then(|size| size.parse().ok());
        out.usual = tree.descendants().find(|node| is(*node, "rPrDefault")).and_then(size);
        for style in tree.descendants().filter(|node| is(*node, "style")) {
            let Some(id) = attr(style, "styleId") else { continue };
            if attr(style, "type") == Some("paragraph") && attr(style, "default") == Some("1") {
                out.normal = Some(id.to_string());
            }
            let from = value(Some(style), "basedOn").map(str::to_string);
            out.styles.insert(id.to_string(), (size(style), from));
        }
        out
    }

    /// The size of the words of a paragraph of a style.
    fn of(&self, style: Option<&str>) -> f64 {
        let mut style = style.or(self.normal.as_deref());
        // A damaged file may have a style made from itself.
        for _ in 0..20 {
            let Some((size, from)) = style.and_then(|style| self.styles.get(style)) else { break };
            if let Some(size) = size {
                return *size;
            }
            style = from.as_deref();
        }
        self.usual.unwrap_or(USUAL_SIZE)
    }
}
