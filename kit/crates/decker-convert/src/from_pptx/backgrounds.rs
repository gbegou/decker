//! What is behind a slide: a color, a gradient or a picture, its own or that of its layout or its master.
//!
//! PowerPoint has one background: that of the slide, else that of its layout, else that of its master. decker has a
//! color or a gradient there, and a picture is an element of the theme or the layout, drawn first. A slide (or a
//! layout) with a background of its own would then have the picture of its master over it: it gets a layout
//! without that picture, made once for all the slides that need the same one. A slide that hides what its master
//! draws ("Hide background graphics") gets one in the same way.

use decker_doc::Picture;
use decker_slides::{Element, ElementAttrs, ElementKind, Layout, PictureBox, Rect, Size};
use decker_text::{Blend, Color, Paint, Stop, Way};
use roxmltree::Node;

use super::pictures::{crop, seen};
use super::xml::{child, children, descendant, number, relation, A, P};
use super::{Reader, Sheet};
use crate::docx::pictures::size;

/// A gradient (`a:gradFill`): its colors, along its line or around its point, those that tell the most when it has
/// more than decker keeps. One whose colors are all the same is that color, and one of which nothing is seen is none.
pub(super) fn gradient(fill: Node<'_, '_>, sheet: &Sheet) -> Option<Paint> {
    let stop = |node: Node<'_, '_>| {
        // Between 0 and 100, it fits.
        let at = (number(node, "pos").unwrap_or(0.0) / 1000.0).clamp(0.0, 100.0).round() as u8;
        Some(Stop::of(sheet.scheme.softened(node)?, at))
    };
    let list = descendant(fill, A, "gsLst")?;
    let mut stops: Vec<Stop> = children(list, A, "gs").filter_map(stop).collect();
    stops.sort_by_key(|stop| stop.at);
    let first = *stops.first()?;
    if stops.iter().all(|stop| stop.seen == 0) {
        return None;
    }
    if stops.iter().all(|stop| stop.paint() == first.paint()) {
        return Some(first.paint());
    }
    let color = |stop: &Stop| sheet.color_of(stop.shade.into());
    while stops.len() > Blend::MOST {
        let told = |rank: &usize| match stops.get(rank - 1..rank + 2) {
            Some([before, own, after]) => added(own, [before, after], color),
            _ => 0.0,
        };
        let least = (1..stops.len() - 1).min_by(|one, other| told(one).total_cmp(&told(other)))?;
        stops.remove(least);
    }
    let way = match child(fill, A, "path") {
        Some(path) => {
            let far = descendant(path, A, "fillToRect");
            let side = |name: &str| far.and_then(|far| number(far, name)).unwrap_or(0.0) / 1000.0;
            // The middle of the rectangle, whose sides are said from those of the shape; as far as decker goes.
            let (lowest, highest) = Way::FARTHEST;
            let middle = |low: f64, high: f64| {
                f64::midpoint(low, 100.0 - high).round().clamp(f64::from(lowest), f64::from(highest)) as i16
            };
            Way::Around(middle(side("l"), side("r")), middle(side("t"), side("b")))
        }
        None => {
            // In sixty-thousandths of a degree; the remainder is below 360, which fits.
            let angle = child(fill, A, "lin").and_then(|line| number(line, "ang")).unwrap_or(0.0) / 60_000.0;
            Way::Line(angle.rem_euclid(360.0).round() as u16 % 360)
        }
    };
    Blend::new(&stops, way).map(Paint::Blend)
}

/// How far a stop of a gradient is from what its neighbors would give in its place, on the channel where it is the
/// farthest, from 0 to 255.
fn added(own: &Stop, [before, after]: [&Stop; 2], color: impl Fn(&Stop) -> Color) -> f64 {
    let way = f64::from(after.at) - f64::from(before.at);
    let share = if way > 0.0 { (f64::from(own.at) - f64::from(before.at)) / way } else { 0.0 };
    let parts = |stop: &Stop| {
        let Color { red, green, blue } = color(stop);
        [f64::from(red), f64::from(green), f64::from(blue), f64::from(stop.seen) * 2.55]
    };
    let ends = parts(before).into_iter().zip(parts(after)).map(|(one, other)| one + (other - one) * share);
    parts(own).into_iter().zip(ends).map(|(own, between)| (own - between).abs()).fold(0.0, f64::max)
}

/// Whether a gradient has more than decker keeps of it: too many colors, or a form that is neither a line nor a
/// circle.
fn is_simplified(fill: Node<'_, '_>) -> bool {
    let stops = descendant(fill, A, "gsLst").map_or(0, |list| children(list, A, "gs").count());
    let path = child(fill, A, "path").and_then(|path| path.attribute("path"));
    stops > Blend::MOST || path.is_some_and(|path| path != "circle")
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
            let message = "Gradients keep six colors, and go along a line or in circles: the others were made simpler.";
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
        self.of_theme(sheet, reference, plain).unwrap_or(Some(plain))
    }

    /// The fill of the theme part a reference means, with the color of the reference in it: one of those of its shapes
    /// (`a:fillStyleLst`, counted from 1) or of its backgrounds (`a:bgFillStyleLst`, from 1001). `None` when it names
    /// none, or a picture.
    pub(super) fn of_theme(&self, sheet: &Sheet, reference: Node<'_, '_>, plain: Paint) -> Option<Option<Paint>> {
        let index = number(reference, "idx").filter(|index| *index >= 1.0)? as usize;
        let (list, rank) = if index > 1000 { ("bgFillStyleLst", index - 1000) } else { ("fillStyleLst", index) };
        let text = self.package.text(&sheet.theme_part)?;
        let tree = roxmltree::Document::parse(&text).ok()?;
        let fills = descendant(tree.root_element(), A, list)?;
        let fill = fills.children().filter(Node::is_element).nth(rank.checked_sub(1)?)?;
        let mut scheme = sheet.scheme.clone();
        scheme.stand_for(plain, sheet.color_of(plain));
        match fill.tag_name().name() {
            "gradFill" => Some(gradient(fill, &Sheet { scheme, ..Sheet::default() })),
            "solidFill" => Some(scheme.softened(fill)),
            _ => None,
        }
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
        let attrs = ElementAttrs { rect, ..ElementAttrs::default() };
        let natural = self.package.bytes(&part).and_then(size).map(|size| size.points());
        let crop = child(fill, A, "srcRect").and_then(|cut| crop(cut, natural));
        let picture = Picture { source, crop, ..Picture::default() };
        let kind = ElementKind::Picture(PictureBox {
            picture,
            plate: Some(false),
            opacity: seen(blip),
            ..PictureBox::default()
        });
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
