//! The links of a PDF from the symbols of its formulas to the list of symbols.
//!
//! They are put on the finished pages. A link written in the source would make Typst set the symbol apart
//! from what is beside it: an exponent then stands at another height, and the layout takes longer. Here
//! each letter says by itself where it comes from: Typst gives it the *span* of the piece of source that
//! made it, and those of a symbol are in its definition, in the module of the notations.
//!
//! *Written for Typst 0.14. What to check at an upgrade: that a letter has the span of the definition;
//! that `typst-pdf` wants a link inside a `LinkMarker` (`link.rs`, `parent_link`).*

use std::collections::HashMap;

use decker_doc::Document;
use typst::foundations::{Label, NativeElement};
use typst::introspection::{Introspector, Location, Tag, TagFlags};
use typst::layout::{Abs, Frame, FrameItem, PagedDocument, Point, Rect, Size};
use typst::model::{Destination, LinkMarker};
use typst::pdf::ArtifactElem;
use typst::syntax::{FileId, Source, Span, SyntaxKind, SyntaxNode, VirtualPath};
use typst::utils::PicoStr;

use crate::write::{modules, Options};

/// Where the letters of each symbol come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolLinks {
    /// The symbol by each span of its definition, by its name.
    names: HashMap<Span, String>,
}

impl SymbolLinks {
    /// The links of a document; `None` when its symbols do not link: the layout does not ask for it, or
    /// the list is not printed. `options` are those the document is typeset with.
    #[must_use]
    pub fn of(document: &Document, options: &Options) -> Option<SymbolLinks> {
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        if !crate::write::symbols::links(document, &layout, options) {
            return None;
        }
        // The definitions are under the names in one word.
        let one_word: HashMap<String, &String> =
            options.symbols.iter().map(|name| (decker_science::notations::flat_name(name), name)).collect();
        let mut names = HashMap::new();
        for (file, text) in modules(options).into_iter().filter(|(file, _)| file.starts_with("notations")) {
            // Read as the engine reads it, each piece has the span it has there.
            let source = Source::new(FileId::new(None, VirtualPath::new(file)), text.to_string());
            for binding in source.root().children().filter(|node| node.kind() == SyntaxKind::LetBinding) {
                let name = binding.children().find(|node| node.kind() == SyntaxKind::Ident);
                let name = name.and_then(|name| one_word.get(name.text().as_str()));
                if let Some(name) = name {
                    note(binding, name, &mut names);
                }
            }
        }
        Some(SymbolLinks { names })
    }

    /// Puts the links on the pages.
    pub(crate) fn put_on(&self, document: &mut PagedDocument) {
        let introspector = document.introspector.clone();
        let lines: HashMap<&str, Location> =
            self.names.values().filter_map(|name| Some((name.as_str(), line_of(&introspector, name)?))).collect();
        let mut made = 0;
        for (rank, page) in document.pages.iter_mut().enumerate() {
            let mut links = Vec::new();
            rects_of_links(&page.frame, Point::zero(), &mut links);
            // The lines of the list on this page: their own symbols do not link to where they are.
            let own = lines.iter().map(|(name, line)| (*name, introspector.position(*line)));
            let own = own.filter(|(_, place)| place.page.get() == rank + 1).map(|(name, place)| (name, place.point.y));
            let mut linker =
                Linker { names: &self.names, lines: &lines, links, own: own.collect(), running: None, made };
            if let Some(frame) = linker.frame(&page.frame, Point::zero()) {
                page.frame = frame;
            }
            made = linker.made;
        }
    }
}

/// Notes the spans of a definition.
fn note(node: &SyntaxNode, name: &str, names: &mut HashMap<Span, String>) {
    names.insert(node.span(), name.to_string());
    node.children().for_each(|child| note(child, name, names));
}

/// Where the line of a symbol is, by the label the list gives it.
fn line_of(introspector: &Introspector, name: &str) -> Option<Location> {
    let label = Label::new(PicoStr::intern(&format!("decker-symbol-{name}")))?;
    introspector.query_label(label).ok()?.location()
}

/// The places of the links that are on a page already, such as those of a table of contents.
fn rects_of_links(frame: &Frame, from: Point, found: &mut Vec<Rect>) {
    for (at, item) in frame.items() {
        match item {
            FrameItem::Link(_, size) => found.push(Rect::from_pos_size(from + *at, *size)),
            FrameItem::Group(group) => rects_of_links(&group.frame, from + *at, found),
            _ => {}
        }
    }
}

/// Puts the links on one page.
struct Linker<'a> {
    /// See [`SymbolLinks::names`].
    names: &'a HashMap<Span, String>,
    /// Where the line of each symbol is.
    lines: &'a HashMap<&'a str, Location>,
    /// The links that are on the page already.
    links: Vec<Rect>,
    /// The symbols whose line is on this page, with how far down it is.
    own: HashMap<&'a str, Abs>,
    /// The running head or foot that is being read, by its place in the document.
    running: Option<Location>,
    /// How many links were made in the document.
    made: u128,
}

impl<'a> Linker<'a> {
    /// A frame with its links; `None` when it has no symbol. `from` is where it is on the page.
    fn frame(&mut self, frame: &Frame, from: Point) -> Option<Frame> {
        let mut out: Vec<(Point, FrameItem)> = Vec::new();
        let mut has_some = false;
        let mut items = frame.items().peekable();
        while let Some((at, item)) = items.next() {
            self.enter_or_leave(item);
            let Some(name) = self.symbol(item) else {
                let mut item = item.clone();
                if let FrameItem::Group(group) = &mut item {
                    if let Some(inner) = self.frame(&group.frame, from + *at) {
                        group.frame = inner;
                        has_some = true;
                    }
                }
                out.push((*at, item));
                continue;
            };
            // A symbol with an index is several things: they are one link.
            let mut place = place_of(*at, item);
            let mut whole = vec![(*at, item.clone())];
            while let Some((at, item)) = items.next_if(|(_, next)| self.symbol(next) == Some(name)) {
                place = union(place, place_of(*at, item));
                whole.push((*at, item.clone()));
            }
            match self.lines.get(name).filter(|_| self.is_wanted(name, place, from)) {
                Some(line) => {
                    has_some = true;
                    out.extend(self.linked(*line, name, place, whole));
                }
                None => out.extend(whole),
            }
        }
        if !has_some {
            return None;
        }
        let mut linked = Frame::new(frame.size(), frame.kind());
        if frame.has_baseline() {
            linked.set_baseline(frame.baseline());
        }
        linked.push_multiple(out);
        Some(linked)
    }

    /// Notes where a running head or foot starts and ends: Typst puts a mark at each.
    fn enter_or_leave(&mut self, item: &FrameItem) {
        match item {
            FrameItem::Tag(Tag::Start(element, _)) if element.is::<ArtifactElem>() => {
                self.running = self.running.or(element.location());
            }
            FrameItem::Tag(Tag::End(place, ..)) if self.running == Some(*place) => self.running = None,
            _ => {}
        }
    }

    /// The symbol that a thing on the page is of; `None` when it is of none, or of several.
    fn symbol(&self, item: &FrameItem) -> Option<&'a str> {
        let of = |span: Span| self.names.get(&span).map(String::as_str);
        let mut symbols: Box<dyn Iterator<Item = Option<&'a str>>> = match item {
            FrameItem::Text(text) => Box::new(text.glyphs.iter().map(|glyph| of(glyph.span.0))),
            FrameItem::Shape(_, span) => Box::new(std::iter::once(of(*span))),
            FrameItem::Group(group) => Box::new(group.frame.items().map(|(_, item)| self.symbol(item))),
            _ => return None,
        };
        let first = symbols.next()??;
        symbols.all(|other| other == Some(first)).then_some(first)
    }

    /// Whether a symbol is to be a link: not on its own line in the list, nor inside another link, nor in a
    /// running head, where PDF/UA refuses links.
    fn is_wanted(&self, name: &str, place: Rect, from: Point) -> bool {
        let middle = from + (place.min + place.max) / 2.0;
        let is_own = self.own.get(name).is_some_and(|line| (*line - middle.y).abs() < Abs::pt(20.0));
        let inside = |link: &Rect| {
            link.min.x <= middle.x && middle.x <= link.max.x && link.min.y <= middle.y && middle.y <= link.max.y
        };
        self.running.is_none() && !is_own && !self.links.iter().any(inside)
    }

    /// The things of a symbol with their link, inside the marks that say so to a screen reader.
    fn linked(
        &mut self,
        line: Location,
        name: &str,
        place: Rect,
        whole: Vec<(Point, FrameItem)>,
    ) -> Vec<(Point, FrameItem)> {
        self.made += 1;
        // A place in the document that nothing else has: only the marks look at it.
        let mark = Location::new(typst::utils::hash128(&("decker-symbol", self.made)));
        let mut marker = LinkMarker::new(typst::foundations::Content::empty(), Some(name.into())).pack();
        marker.set_location(mark);
        let flags = TagFlags { introspectable: false, tagged: true };
        let start = FrameItem::Tag(Tag::Start(marker, flags));
        let end = FrameItem::Tag(Tag::End(mark, 0, flags));
        let link = FrameItem::Link(Destination::Location(line), place.size());
        let mut items = vec![(place.min, start)];
        items.extend(whole);
        items.extend([(place.min, link), (place.min, end)]);
        items
    }
}

/// How far the letters of a line go above it and below it, in their size.
const ABOVE: f64 = 0.75;
/// See [`ABOVE`].
const BELOW: f64 = 0.25;

/// Where a thing is in its frame. The place given with letters is on their line.
fn place_of(at: Point, item: &FrameItem) -> Rect {
    match item {
        FrameItem::Text(text) => {
            let top = Point::with_y(text.size * ABOVE);
            Rect::from_pos_size(at - top, Size::new(text.width(), text.size * (ABOVE + BELOW)))
        }
        FrameItem::Shape(shape, _) => Rect::from_pos_size(at, shape.geometry.bbox_size()),
        FrameItem::Group(group) => Rect::from_pos_size(at, group.frame.size()),
        _ => Rect::from_pos_size(at, Size::zero()),
    }
}

/// The least rectangle around two.
fn union(one: Rect, other: Rect) -> Rect {
    Rect { min: one.min.min(other.min), max: one.max.max(other.max) }
}
