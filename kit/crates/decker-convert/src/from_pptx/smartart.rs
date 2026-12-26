//! SmartArt: diagrams Office lays out from a list of texts.
//!
//! A diagram is several parts: its texts and how they hang together (`dgm:dataModel`), and,
//! since Office 2010, the shapes it was last drawn with (`dsp:drawing`). The shapes are read
//! as any others, so that the diagram looks as it did and each of its shapes and texts can be
//! changed. The part of the shapes is written as a tree of a slide is, in a namespace of its own.
//!
//! Without that part (an older program saved the file), the texts become the source of a Typst
//! element that draws them in boxes, in a row, in a cycle or as a tree (`outline.rs`).
//!
//! PowerPoint has a diagram in a slide, Word in its text: there it becomes a drawing of the
//! document (a presentation of one slide), as a chart does.

use std::collections::HashMap;

use decker_doc::Diagnostic;
use decker_slides::{
    format, new_drawing, Container, ElementAttrs, ElementKind, Group, Presentation, Rect, Size, TextBox, TypstBox,
};
use roxmltree::Node;

use super::shapes::{frame, Read, Space};
use super::xml::{child, relation, P};
use super::{charts, outline, scheme_of, Reader, Sheet};
use crate::from_docx::package::{Package, Relationship};
use crate::from_docx::File;

/// The namespace of the shapes a diagram was last drawn with (`dsp:`).
const DRAWN: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";

/// The size in English Metric Units of a point, the unit of the frames of shapes.
const EMU_PER_POINT: f64 = 12_700.0;

/// How far the room of the words of a shape may be from its frame, as a share of its side, for them to stay on it.
const SAME_PLACE: f64 = 0.08;

/// What a graphic of a text became: the file of its drawing and the files it names.
pub(crate) struct Drawn {
    /// The text of the drawing's `presentation.toml`.
    pub(crate) drawing: String,
    /// The files it names, beside it.
    pub(crate) files: Vec<File>,
    /// What was not understood in it.
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// The relationships of the part a graphic is in, and the theme of its colors.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    /// The parts of the file.
    pub(crate) package: &'a Package,
    /// The relationships of the part that shows the graphic.
    pub(crate) relationships: &'a HashMap<String, Relationship>,
    /// The part of the theme.
    pub(crate) theme: Option<&'a str>,
}

/// The chart or the SmartArt of a node of Word (`a:graphicData`), as a drawing of `size`
/// points; `None` for another graphic, or one that cannot be read.
pub(crate) fn as_drawing(around: Around<'_>, data: Node<'_, '_>, size: (f64, f64)) -> Option<Drawn> {
    let mut reader = Reader::new(around.package);
    reader.presentation = new_drawing(Size { width: size.0, height: size.1 });
    let slide = reader.presentation.slides().first()?.id;
    let sheet = Sheet {
        place: String::from("A SmartArt diagram"),
        relationships: around.relationships.clone(),
        scheme: scheme_of(around.package, around.theme),
        ..Sheet::default()
    };
    let kind = reader.chart_or_diagram(&sheet, data, size)?;
    // The shapes of a diagram stand on the drawing itself, ready to be moved one by one.
    match kind {
        ElementKind::Group(group) => {
            for element in group.elements {
                let mut attrs = element.attrs;
                attrs.rect = on_page(attrs.rect, size);
                reader.presentation.push_element(&Container::Slide(slide), attrs, element.kind);
            }
        }
        kind => {
            let attrs = ElementAttrs { rect: Rect::new(0.0, 0.0, size.0, size.1), ..ElementAttrs::default() };
            reader.presentation.push_element(&Container::Slide(slide), attrs, kind);
        }
    }
    let drawing = written(&reader.presentation)?;
    Some(Drawn { drawing, files: reader.files, diagnostics: reader.diagnostics })
}

/// A rectangle in shares of a size, in points.
fn on_page(rect: Rect, (width, height): (f64, f64)) -> Rect {
    let round = |value: f64| (value * 100.0).round() / 100.0;
    Rect::new(round(rect.x * width), round(rect.y * height), round(rect.width * width), round(rect.height * height))
}

/// The text of a drawing's file.
fn written(presentation: &Presentation) -> Option<String> {
    // A drawing made here has nothing the format cannot hold.
    format::write(presentation).ok()
}

impl Reader<'_> {
    /// What the chart or the SmartArt of a graphic (`a:graphicData`) of `size` points becomes:
    /// a Typst element, or the group of its shapes, in shares of its frame. `None` for another
    /// graphic, and for one that cannot be read.
    pub(super) fn chart_or_diagram(
        &mut self,
        sheet: &Sheet,
        data: Node<'_, '_>,
        size: (f64, f64),
    ) -> Option<ElementKind> {
        let uri = data.attribute("uri").unwrap_or_default();
        let target = |id: &str| sheet.relationships.get(id).filter(|found| !found.external).map(|found| &*found.target);
        let named = |name: &str| data.descendants().find(|node| node.tag_name().name() == name);
        if uri.ends_with("/chart") {
            let part = target(relation(named("chart")?, "id")?)?;
            let source = charts::typst(self.package, part, &sheet.scheme, size)?;
            return Some(ElementKind::Typst(TypstBox { source }));
        }
        if !uri.ends_with("/diagram") {
            return None;
        }
        let texts = self.package.text(target(relation(named("relIds")?, "dm")?)?)?;
        let tree = roxmltree::Document::parse(&texts).ok()?;
        // The part of the shapes is named by an extension at the end of the texts.
        let extension = tree.descendants().find(|node| node.tag_name().name() == "dataModelExt");
        let shapes = extension.and_then(|node| node.attribute("relId")).and_then(target);
        if let Some(group) = shapes.and_then(|part| self.shapes_drawn(sheet, part, size)) {
            return Some(ElementKind::Group(group));
        }
        outline::typst(tree.root_element()).map(|source| ElementKind::Typst(TypstBox { source }))
    }

    /// The shapes a diagram was last drawn with, in shares of its frame of `size` points.
    fn shapes_drawn(&mut self, sheet: &Sheet, part: &str, size: (f64, f64)) -> Option<Group> {
        let text = self.package.text(part)?.replace(DRAWN, P);
        let tree = roxmltree::Document::parse(&text).ok()?;
        let shapes = child(tree.root_element(), P, "spTree")?;
        let unit = (size.0.max(1.0) * EMU_PER_POINT, size.1.max(1.0) * EMU_PER_POINT);
        let sheet = Sheet {
            place: sheet.place.clone(),
            relationships: self.package.relationships(part),
            scheme: sheet.scheme.clone(),
            plain: sheet.plain,
            behind: sheet.behind,
            ..Sheet::default()
        };
        let mut elements = Vec::new();
        for node in super::xml::elements(shapes) {
            let space = Space { offset: (0.0, 0.0), unit };
            for mut read in self.shapes(&sheet, &[node], &space) {
                let words = words_apart(node, &space, &mut read);
                elements.push(self.presentation.new_element(read.attrs, read.kind));
                elements.extend(words.map(|(attrs, kind)| self.presentation.new_element(attrs, kind)));
            }
        }
        (!elements.is_empty()).then_some(Group { elements })
    }
}

/// The words of a shape of a diagram that stand elsewhere than on it (`dsp:txXfrm`), taken out of it, as a text box of
/// their own: beside a drop, or upright on an arrow that is not. `None` for words that stay on their shape.
fn words_apart(node: Node<'_, '_>, space: &Space, read: &mut Read) -> Option<(ElementAttrs, ElementKind)> {
    let shape = &read.attrs;
    let (rect, orientation) = frame(child(node, P, "txXfrm")?, space);
    // The room of the words says how they are turned on their shape: with their own margins, they fill it.
    let near = |own: f64, shape: f64, side: f64| (own - shape).abs() <= side * SAME_PLACE;
    let on_it = near(rect.x, shape.rect.x, shape.rect.width)
        && near(rect.y, shape.rect.y, shape.rect.height)
        && near(rect.width, shape.rect.width, 2.0 * shape.rect.width)
        && near(rect.height, shape.rect.height, 2.0 * shape.rect.height);
    if on_it && orientation.rotation == 0.0 {
        return None;
    }
    let drawn = match &mut read.kind {
        ElementKind::Shape(shape) => shape,
        ElementKind::Group(group) => match &mut group.elements.last_mut()?.kind {
            ElementKind::Shape(shape) => shape,
            _ => return None,
        },
        _ => return None,
    };
    if drawn.body.to_plain().trim().is_empty() {
        return None;
    }
    let body = std::mem::take(&mut drawn.body);
    let rotation = (read.attrs.rotation + orientation.rotation).rem_euclid(360.0);
    let attrs = ElementAttrs { rect, rotation, ..ElementAttrs::default() };
    Some((attrs, ElementKind::Text(TextBox { body, ..TextBox::default() })))
}
