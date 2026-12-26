//! What is behind a slide: a color, a gradient or a picture, its own or that of its layout or its master.
//!
//! PowerPoint has one background: that of the slide, else that of its layout, else that of its master. decker has a
//! color or a gradient there, and a picture is an element of the theme or the layout, drawn first. A slide (or a
//! layout) with a background of its own would then have the picture of its master over it: it gets a layout
//! without that picture, made once for all the slides that need the same one. A slide that hides what its master
//! draws ("Hide background graphics") gets one in the same way.

use decker_doc::Picture;
use decker_slides::{Changes, Element, ElementAttrs, ElementKind, Layout, PictureBox, Rect, Size, Step};
use decker_text::{Blend, Paint};
use roxmltree::Node;

use super::pictures::crop;
use super::xml::{child, children, descendant, number, relation, A, P};
use super::{Reader, Sheet};
use crate::docx::pictures::size;

/// A gradient (`a:gradFill`): its first color and its last, along its line. One that spreads from a point, or that
/// ends with the color it starts with, is its first color.
pub(super) fn gradient(fill: Node<'_, '_>, sheet: &Sheet) -> Option<Paint> {
    let mut stops: Vec<_> = descendant(fill, A, "gsLst").into_iter().flat_map(|list| children(list, A, "gs")).collect();
    stops.sort_by(|a, b| number(*a, "pos").unwrap_or(0.0).total_cmp(&number(*b, "pos").unwrap_or(0.0)));
    // An end that hardly shows is what is behind; when neither shows, there is nothing.
    let (first, last) = (*stops.first()?, *stops.last()?);
    let ends = (sheet.paint(first), sheet.paint(last));
    if ends == (None, None) {
        return None;
    }
    let from = ends.0.or_else(|| sheet.softened(first))?;
    let to = ends.1.or_else(|| sheet.softened(last)).filter(|to| *to != from);
    let Some(to) = to.filter(|_| child(fill, A, "path").is_none()) else { return Some(from) };
    // In sixty-thousandths of a degree; the remainder is below 360, which fits.
    let angle = child(fill, A, "lin").and_then(|line| number(line, "ang")).unwrap_or(0.0) / 60_000.0;
    let angle = angle.rem_euclid(360.0).round() as u16 % 360;
    Some(Paint::Blend(Blend { from: from.into(), to: to.into(), angle }))
}

/// Whether a gradient has more than decker keeps of it: colors in between, or another form than a line.
fn is_simplified(fill: Node<'_, '_>) -> bool {
    let stops = descendant(fill, A, "gsLst").map_or(0, |list| children(list, A, "gs").count());
    stops > 2 || child(fill, A, "path").is_some()
}

/// What a slide does with what its layout and its master draw.
#[derive(Debug, Default)]
pub(super) struct Apart {
    /// It has a background of its own, which takes the place of theirs.
    pub covers: bool,
    /// It hides the shapes of its master.
    pub hides: bool,
    /// The picture it has behind it, to go under what they draw.
    pub picture: Option<Element>,
}

impl Reader<'_> {
    /// A color or a gradient of a fill (`a:solidFill`, `a:gradFill`), reported where it was made simpler.
    pub(super) fn paint_of(&mut self, sheet: &Sheet, fill: Node<'_, '_>) -> Option<Paint> {
        if fill.tag_name().name() != "gradFill" {
            return sheet.paint(fill);
        }
        if is_simplified(fill) {
            let message =
                "Gradients keep two colors along a line: those in between, and the other forms, were left out.";
            self.once(&sheet.place, "pptx.gradient", message);
        }
        gradient(fill, sheet)
    }

    /// The background of a slide, a layout or a master (`p:bg` in `p:cSld`): its own (`p:bgPr`), or the one of the
    /// theme part it names (`p:bgRef`), in the color it gives. A picture is not here (see [`Reader::behind_all`]).
    pub(super) fn background(&mut self, sheet: &Sheet, tree_node: Option<Node<'_, '_>>) -> Option<Paint> {
        let node = child(tree_node?, P, "bg")?;
        if let Some(own) = child(node, P, "bgPr") {
            let fill = child(own, A, "solidFill").or_else(|| child(own, A, "gradFill"))?;
            return self.paint_of(sheet, fill);
        }
        let reference = child(node, P, "bgRef")?;
        let plain = sheet.scheme.paint_in(reference)?;
        Some(self.of_theme(sheet, reference, plain).unwrap_or(plain))
    }

    /// The gradient a reference to the backgrounds of the theme part means (`a:bgFillStyleLst`, counted from 1001),
    /// with the color of the reference in it; `None` when it is of one color.
    fn of_theme(&mut self, sheet: &Sheet, reference: Node<'_, '_>, plain: Paint) -> Option<Paint> {
        let rank = number(reference, "idx").filter(|index| *index >= 1001.0)? as usize - 1001;
        let text = self.package.text(&sheet.theme_part)?;
        let tree = roxmltree::Document::parse(&text).ok()?;
        let fills = descendant(tree.root_element(), A, "bgFillStyleLst")?;
        let fill = fills.children().filter(Node::is_element).nth(rank)?;
        if fill.tag_name().name() != "gradFill" {
            return None;
        }
        let mut scheme = sheet.scheme.clone();
        scheme.name_color("phClr", sheet.color_of(plain));
        gradient(fill, &Sheet { scheme, ..Sheet::default() })
    }

    /// The picture behind a slide, a layout or a master (`a:blipFill` of its `p:bg`), as an element: decker's
    /// backgrounds are colors. It is to go behind the others.
    pub(super) fn behind_all(&mut self, sheet: &Sheet, tree_node: Option<Node<'_, '_>>) -> Option<Element> {
        let own = child(child(tree_node?, P, "bg")?, P, "bgPr")?;
        let fill = child(own, A, "blipFill")?;
        let blip = child(fill, A, "blip")?;
        let part = relation(blip, "embed").and_then(|id| self.part_of(sheet, id))?;
        let source = self.file_of(&part)?;
        let share = |node: Option<Node<'_, '_>>, name: &str| {
            node.and_then(|node| number(node, name)).map_or(0.0, |share| share / 100_000.0)
        };
        let edges = descendant(fill, A, "fillRect");
        let (left, top) = (share(edges, "l"), share(edges, "t"));
        let (across, down) = (1.0 - left - share(edges, "r"), 1.0 - top - share(edges, "b"));
        let Size { width, height } = self.presentation.settings.size;
        let rect = Rect::new(left * width, top * height, across * width, down * height);
        let mut attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        if let Some(seen) = child(blip, A, "alphaModFix").and_then(|alpha| number(alpha, "amt")) {
            let changes = Changes { opacity: Some(seen / 100_000.0), ..Changes::default() };
            attrs.steps.push(Step { changes, ..Step::default() });
        }
        let natural = self.package.bytes(&part).and_then(size).map(|size| size.points());
        let crop = child(fill, A, "srcRect").and_then(|cut| crop(cut, natural));
        let picture = Picture { source, crop, ..Picture::default() };
        let kind = ElementKind::Picture(PictureBox { picture, plate: Some(false), ..PictureBox::default() });
        let element = self.presentation.new_element(attrs, kind);
        self.behind.insert(element.id);
        Some(element)
    }

    /// The layout a slide uses in the place of the one named, when it does not take all that this one and its master
    /// draw; `None` when it can use that one. The picture behind the slide goes to the new layout.
    pub(super) fn layout_apart(&mut self, name: &str, slide: &mut Apart) -> Option<String> {
        let resolved = self.presentation.layout_named(name)?;
        let is_kept = |element: &Element| match self.behind.contains(&element.id) {
            true => !slide.covers,
            false => !slide.hides,
        };
        let kept: Vec<Element> = resolved.elements.iter().filter(|element| is_kept(element)).cloned().collect();
        let under = slide.picture.is_some() && !kept.is_empty();
        if kept.len() == resolved.elements.len() && !under {
            return None;
        }
        let picture = slide.picture.take_if(|_| under);
        let source = picture.as_ref().and_then(|picture| match &picture.kind {
            ElementKind::Picture(own) => Some(own.picture.source.clone()),
            _ => None,
        });
        let key = (name.to_string(), slide.covers, slide.hides, source);
        if let Some(made) = self.apart.get(&key) {
            return Some(made.clone());
        }
        let base = self.presentation.layout(name).cloned();
        let base = base.or_else(|| self.presentation.theme(name).map(|theme| theme.as_layout()))?;
        let mut elements: Vec<Element> = picture.into_iter().collect();
        elements.extend(kept.into_iter().map(|element| self.copied(element)));
        let made = Layout { name: self.unique_layout(name), elements, hide_theme_elements: true, ..base };
        self.apart.insert(key, made.name.clone());
        let name = made.name.clone();
        self.presentation.push_layout(made);
        Some(name)
    }

    /// Gives a layout just read the background it has in PowerPoint when its master has a picture behind it: without
    /// that picture when it has a background of its own, with it when it hides only the shapes of the master.
    pub(super) fn settle_background(&mut self, layout: &mut Layout, has_own: bool) {
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let drawn = theme.map(|theme| theme.elements.clone()).unwrap_or_default();
        let is_picture = |element: &Element| self.behind.contains(&element.id);
        if !drawn.iter().any(is_picture) || has_own == layout.hide_theme_elements {
            return;
        }
        // One of the two is true: the picture alone is taken, or all but the picture.
        let taken: Vec<Element> = drawn.into_iter().filter(|element| is_picture(element) != has_own).collect();
        let taken: Vec<Element> = taken.into_iter().map(|element| self.copied(element)).collect();
        // The layout's own picture stays under what comes from the master.
        let own = usize::from(layout.elements.first().is_some_and(|first| self.behind.contains(&first.id)));
        layout.elements.splice(own..own, taken);
        layout.hide_theme_elements = true;
    }

    /// A copy of an element with new ids, for another layout.
    fn copied(&mut self, element: Element) -> Element {
        let kind = match element.kind {
            ElementKind::Group(mut group) => {
                group.elements = group.elements.into_iter().map(|element| self.copied(element)).collect();
                ElementKind::Group(group)
            }
            kind => kind,
        };
        let copy = self.presentation.new_element(element.attrs, kind);
        if self.behind.contains(&element.id) {
            self.behind.insert(copy.id);
        }
        copy
    }
}
