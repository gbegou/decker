//! Slides, their speaker notes and sections, and the properties of the file.
//!
//! A slide part names its layout and its notes by relationships, and holds its name
//! (`p:cSld name`), its background, its shapes, its transition and its animations. Its
//! notes are the body placeholder of its notes part. Sections are an extension of
//! PowerPoint 2010 in `ppt/presentation.xml` (`p14:sectionLst`), each naming its slides
//! by their ids; the first section of the slides before any other, which PowerPoint
//! makes and names "Default Section", is no section.

use std::collections::HashMap;

use decker_slides::{Colors, Element, ElementKind, Layout, Look, Operation, SlideAttrs, Style, Visibility};
use decker_text::Text;
use roxmltree::Node;

use super::backgrounds::Apart;
use super::master::{placeholder_of, Spot};
use super::shapes::{Read, Space};
use super::xml::{child, children, on, A, P};
use super::{Reader, Sheet};
use crate::pptx::DEFAULT_SECTION;

/// The sections of a presentation part: the name of each section, by the id of its first
/// slide.
pub(super) fn sections(root: Node<'_, '_>) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let lists = root.descendants().filter(|node| node.tag_name().name() == "sectionLst");
    for (rank, section) in
        lists.flat_map(|list| list.children().filter(|node| node.tag_name().name() == "section")).enumerate()
    {
        let name = section.attribute("name").unwrap_or_default();
        if rank == 0 && name == DEFAULT_SECTION {
            continue;
        }
        let first =
            section.descendants().find(|node| node.tag_name().name() == "sldId" && node.attribute("id").is_some());
        if let Some(id) = first.and_then(|first| first.attribute("id")) {
            found.insert(id.to_string(), name.to_string());
        }
    }
    found
}

/// Whether an element of a slide is one of its layout, written on the slide by decker because PowerPoint would
/// show the layout's in a color that is not read there: decker draws the layout's own, in the right color.
/// `number` is that of the slide, which the copy has written out.
fn is_copy(read: &Read, of_layout: &Element, number: usize) -> bool {
    let (one, other) = (read.attrs.rect, of_layout.attrs.rect);
    let near = |a: f64, b: f64| (a - b).abs() < 0.1;
    let there = near(one.x, other.x) && near(one.y, other.y);
    let sized = near(one.width, other.width) && near(one.height, other.height);
    let (kind, texts) = said(&of_layout.kind);
    let texts = texts.iter().map(|text| text.replace("{{slide}}", &number.to_string())).collect();
    there && sized && said(&read.kind) == (kind, texts)
}

/// The kind of an element and the text in it, whatever its look.
fn said(kind: &ElementKind) -> (std::mem::Discriminant<ElementKind>, Vec<String>) {
    let body = match kind {
        ElementKind::Text(text_box) => Some(&text_box.body),
        ElementKind::Shape(shape) => Some(&shape.body),
        _ => None,
    };
    let texts = body.into_iter().flat_map(|body| &body.paragraphs).map(|paragraph| paragraph.text.to_plain());
    (std::mem::discriminant(kind), texts.collect())
}

/// Where a slide is shown. PowerPoint prints a hidden one by default: the nearest is the handout.
fn visibility(slide: roxmltree::Node) -> Visibility {
    if slide.attribute("show") == Some("0") {
        Visibility::HandoutOnly
    } else {
        Visibility::Everywhere
    }
}

impl Reader<'_> {
    /// The slide of rank `rank` (from 0), from its part, starting the section `section`.
    pub(super) fn slide_part(&mut self, rank: usize, part: &str, section: Option<String>) {
        let place = format!("Slide {}", rank + 1);
        let Some(text) = self.text_of(part, &place) else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let root = tree.root_element();
        let relationships = self.package.relationships(part);
        let related = |kind| relationships.values().find(|found| found.kind == kind).map(|found| found.target.clone());
        let notes_part = related("notesSlide");
        let layout = related("slideLayout").and_then(|name| self.layouts.get(&name).cloned());
        let master = layout.as_ref().and_then(|layout| self.masters.get(&layout.master).cloned());
        let mut scheme = master.as_ref().map(|master| master.scheme.clone()).unwrap_or_default();
        let mut placeholders = layout.as_ref().map(|layout| layout.spots.clone()).unwrap_or_default();
        let theme_part = master.as_ref().map(|master| master.part.clone()).unwrap_or_default();
        let fallback = master.map(|master| master.spots).unwrap_or_default();
        let layout_name = layout.as_ref().and_then(|layout| layout.layout.clone());
        // On the blank layout a slide has no theme, and its roles other colors.
        if layout_name.is_none() {
            scheme.roles = Some(Colors::of(&Style::default(), None));
        }
        let tree_node = child(root, P, "cSld");
        let first = Sheet { place, relationships, scheme, theme_part, ..Sheet::default() };
        let background = self.background(&first, tree_node);
        let picture = self.behind_all(&first, tree_node);
        let resolved = layout_name.as_deref().and_then(|name| self.presentation.layout_named(name));
        let layout = resolved.unwrap_or_default();
        let look = self.presentation.look_on(layout.clone(), background);
        placeholders.iter_mut().for_each(|spot| uncolored(spot, &layout, &look));
        let drawn = layout.elements;
        let plain = Some(look.colors.text).filter(|text| first.scheme.named("tx1") != Some(*text));
        let behind = Some(look.behind);
        let sheet = Sheet { placeholders, fallback, layout: layout_name.clone(), plain, behind, ..first };
        let attrs = SlideAttrs {
            name: tree_node.and_then(|node| node.attribute("name")).unwrap_or_default().to_string(),
            layout: layout_name,
            section,
            background,
            transition: self.transition(&sheet, root),
            visibility: visibility(root),
            ..SlideAttrs::default()
        };
        let shapes = tree_node.and_then(|node| child(node, P, "spTree"));
        let nodes = shapes.map(super::xml::elements).unwrap_or_default();
        let mut reads = self.shapes(&sheet, &nodes, &Space::SLIDE);
        let mut apart = Apart { covers: background.is_some() || picture.is_some(), hides: false, picture };
        if on(root, "showMasterSp") == Some(false) {
            let count = reads.len();
            reads.retain(|read| !drawn.iter().any(|own| is_copy(read, own, rank + 1)));
            // decker's own export hides what it wrote on the slide itself; else the slide does without it.
            apart.hides = count == reads.len();
        }
        self.timing(&sheet, root, &mut reads);
        let mut slide = self.presentation.new_slide(attrs);
        if let Some(other) = slide.attrs.layout.as_deref().and_then(|name| self.layout_apart(name, &mut apart)) {
            slide.attrs.layout = Some(other);
        }
        slide.elements = apart.picture.into_iter().collect();
        slide.elements.extend(reads.into_iter().map(|read| self.presentation.new_element(read.attrs, read.kind)));
        if look.is_dark() {
            slide.elements.iter_mut().for_each(super::pictures::plate_said);
        }
        slide.notes = notes_part.map(|notes| self.notes(&sheet, &notes)).unwrap_or_default();
        let index = self.presentation.slides().len();
        // Inserting a new slide at the end cannot fail.
        let _ = self.presentation.apply(Operation::InsertSlide { index, slide });
    }

    /// The speaker notes of a slide: the text of the body placeholder of its notes part.
    fn notes(&mut self, sheet: &Sheet, part: &str) -> Text {
        let Some(text) = self.text_of(part, &sheet.place) else { return Text::new() };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return Text::new() };
        let shapes = tree.root_element().descendants().find(|node| super::xml::is(*node, P, "spTree"));
        let body = shapes
            .into_iter()
            .flat_map(super::xml::elements)
            .find(|node| placeholder_of(*node).is_some_and(|ph| matches!(ph.attribute("type"), None | Some("body"))));
        let notes_sheet = Sheet {
            place: sheet.place.clone(),
            relationships: self.package.relationships(part),
            scheme: sheet.scheme.clone(),
            ..Sheet::default()
        };
        let text_body = body.and_then(|body| child(body, P, "txBody"));
        text_body.map(|body| self.plain_paragraphs(&notes_sheet, body)).unwrap_or_default()
    }

    /// The language most of the text of the slides is in, by the number of characters of the
    /// runs that name one: the presentation's, for a file that does not say it (PowerPoint's
    /// own do not). Empty when no run names a language.
    pub(super) fn common_language(&self, slides: &[(String, String)]) -> String {
        let mut weights: Vec<(String, usize)> = Vec::new();
        for (_, part) in slides {
            let Some(text) = self.package.text(part) else { continue };
            let Ok(tree) = roxmltree::Document::parse(&text) else { continue };
            for run in tree.descendants().filter(|node| super::xml::is(*node, A, "r")) {
                let tag =
                    child(run, A, "rPr").and_then(|run| run.attribute("lang")).and_then(crate::languages::from_office);
                let length: usize =
                    children(run, A, "t").filter_map(|text| text.text()).map(|text| text.chars().count()).sum();
                let Some(tag) = tag else { continue };
                match weights.iter_mut().find(|(known, _)| *known == tag) {
                    Some((_, total)) => *total += length,
                    None => weights.push((tag, length)),
                }
            }
        }
        // The first of the most used wins a tie.
        let best = weights.iter().map(|(_, total)| *total).max();
        weights.into_iter().find(|(_, total)| Some(*total) == best).map(|(tag, _)| tag).unwrap_or_default()
    }

    /// The title, authors, keywords and language of `docProps/core.xml`. Authors and
    /// keywords are separated by `;` (or `,` for keywords without one).
    pub(super) fn properties(&mut self) {
        let Some(text) = self.package.text("docProps/core.xml") else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let root = tree.root_element();
        let field = |name: &str| {
            let node = root.children().find(|node| node.is_element() && node.tag_name().name() == name);
            node.and_then(|node| node.text()).map(str::trim).unwrap_or_default().to_string()
        };
        let split = |value: &str, by: char| -> Vec<String> {
            value.split(by).map(str::trim).filter(|part| !part.is_empty()).map(String::from).collect()
        };
        let meta = &mut self.presentation.meta;
        let title = field("title");
        if !title.is_empty() {
            meta.title = Text::plain(&title);
        }
        meta.authors = split(&field("creator"), ';')
            .into_iter()
            .map(|name| decker_doc::Author { name, ..decker_doc::Author::default() })
            .collect();
        let keywords = field("keywords");
        meta.keywords = split(&keywords, if keywords.contains(';') { ';' } else { ',' });
        meta.language = crate::languages::from_office(&field("language")).unwrap_or_default();
    }
}

/// Takes the color out of a placeholder whose texts decker gives another on this slide: a text of that color
/// has then none of its own, whatever the layout says.
fn uncolored(spot: &mut Spot, layout: &Layout, look: &Look) {
    let usual = layout.placeholder(&spot.name).and_then(|own| own.style.color);
    if usual.is_some_and(|usual| look.colors.color(usual) != look.text_in(&spot.name)) {
        spot.style.color = None;
    }
}
