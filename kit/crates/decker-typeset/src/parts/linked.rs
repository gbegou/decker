//! The pages of the parts as one document, for a PDF: its links, its outline, its tags.
//!
//! On a page each element has a *location*, a number Typst works out. A link goes to a location,
//! and the tags of an accessible PDF are put together by them. Two parts give the same number to
//! equal elements (see `table.rs`), which a page drawn on a screen does not show; in one PDF a
//! link would go to the wrong chapter. So here each element is given the name the other parts
//! know it by, everywhere on the pages: where it starts and ends, where a link goes, what a note
//! at the foot of a page belongs to. Every name is then of one element only, as in a whole run,
//! and `typst-pdf` is given what a whole run would give it: `tests/parts.rs` compares the two
//! files, byte by byte.
//!
//! *Written for Typst 0.14. What to check at an upgrade: every place that holds a location, in
//! `FrameItem`, `GroupItem::parent` and `Tag`; who calls `Location::variant`.*

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;
use typst::introspection::{Introspector, IntrospectorBuilder, Location, Tag};
use typst::layout::{Frame, FrameItem, FrameParent, GroupItem, Page, Transform};
use typst::model::Destination;

use super::table::{number, Laid};

/// The names a part has for elements, and those they have in the whole document.
struct Names<'a> {
    /// The part whose names are being read.
    part: &'a Laid,
    /// The elements of the part, by the names it gave them.
    own: HashSet<Location>,
    /// The elements of all the parts, by the names they have in the whole document.
    all: &'a HashSet<Location>,
    /// What a part calls the entry of a bibliography or the text of a note that is in another
    /// part, and the name of it in the whole document.
    aliases: &'a HashMap<Location, Location>,
}

impl Names<'_> {
    /// The name of an element in the whole document; `None` for one that is nowhere in it.
    fn of(&self, place: Location) -> Option<Location> {
        if self.own.contains(&place) {
            return Some(self.part.name(place));
        }
        self.aliases.get(&place).copied().or_else(|| self.all.contains(&place).then_some(place))
    }

    /// A frame with the names of the whole document; `None` when it has none to change. The
    /// error is a link that goes nowhere.
    fn frame(&self, frame: &Frame) -> Result<Option<Frame>, Nowhere> {
        let changed = frame.items().map(|(_, item)| self.item(item)).collect::<Result<Vec<_>, _>>()?;
        if changed.iter().all(Option::is_none) {
            return Ok(None);
        }
        let mut renamed = Frame::new(frame.size(), frame.kind());
        if frame.has_baseline() {
            renamed.set_baseline(frame.baseline());
        }
        let items = frame.items().zip(changed);
        renamed.push_multiple(items.map(|((at, old), new)| (*at, new.unwrap_or_else(|| old.clone()))));
        Ok(Some(renamed))
    }

    /// The same for one thing of a frame.
    fn item(&self, item: &FrameItem) -> Result<Option<FrameItem>, Nowhere> {
        Ok(match item {
            FrameItem::Group(group) => {
                let parent = group.parent.map(|parent| {
                    Ok(FrameParent { location: self.of(parent.location).ok_or(Nowhere)?, inherit: parent.inherit })
                });
                let parent = parent.transpose()?;
                match self.frame(&group.frame)? {
                    None if parent.is_none() => None,
                    inside => {
                        let frame = inside.unwrap_or_else(|| group.frame.clone());
                        Some(FrameItem::Group(GroupItem { frame, parent, ..group.clone() }))
                    }
                }
            }
            FrameItem::Link(Destination::Location(place), size) => {
                Some(FrameItem::Link(Destination::Location(self.of(*place).ok_or(Nowhere)?), *size))
            }
            FrameItem::Tag(Tag::Start(element, flags)) => {
                let mut element = element.clone();
                if let Some(place) = element.location() {
                    element.set_location(self.part.name(place));
                }
                Some(FrameItem::Tag(Tag::Start(element, *flags)))
            }
            FrameItem::Tag(Tag::End(place, key, flags)) => {
                Some(FrameItem::Tag(Tag::End(self.part.name(*place), *key, *flags)))
            }
            _ => None,
        })
    }
}

/// A link whose element is in no part.
struct Nowhere;

/// The elements of a frame, by the names the part gave them.
fn elements(frame: &Frame, into: &mut HashSet<Location>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => elements(&group.frame, into),
            FrameItem::Tag(Tag::Start(element, _)) => into.extend(element.location()),
            _ => {}
        }
    }
}

/// The pages of each part, with one name for each element.
/// `None` when a link goes to an element that is in no part: the document must then be typeset
/// whole.
pub(super) fn renamed(parts: &[&Laid]) -> Option<Vec<Vec<Page>>> {
    let own: Vec<HashSet<Location>> = parts
        .par_iter()
        .map(|part| {
            let mut found = HashSet::new();
            part.pages.iter().for_each(|page| elements(&page.frame, &mut found));
            found
        })
        .collect();
    let (mut all, mut aliases) = (HashSet::new(), HashMap::new());
    for (part, own) in parts.iter().zip(&own) {
        for place in own {
            let name = part.name(*place);
            all.insert(name);
            // Typst names the entries of a bibliography after it, and the text of a note after
            // its mark. Another part names them after the name it knows these by.
            for rank in 1.. {
                let derived = place.variant(rank);
                if !own.contains(&derived) {
                    break;
                }
                aliases.insert(name.variant(rank), part.name(derived));
            }
        }
    }
    let (all, aliases) = (&all, &aliases);
    let done = parts.par_iter().zip(own).map(|(part, own)| {
        let names = Names { part, own, all, aliases };
        let page = |page: &Page| {
            let frame = names.frame(&page.frame)?.unwrap_or_else(|| page.frame.clone());
            Ok(Page { frame, ..page.clone() })
        };
        part.pages.iter().map(page).collect::<Result<Vec<Page>, Nowhere>>().ok()
    });
    done.collect()
}

/// The table of the numbers and places of pages whose names are those of the whole document, as
/// Typst makes it at the end of a run.
pub(super) fn table(pages: &[Page]) -> Introspector {
    let mut builder = IntrospectorBuilder::new();
    builder.pages = pages.len();
    let mut found = Vec::new();
    for (rank, page) in pages.iter().enumerate() {
        builder.page_numberings.push(page.numbering.clone());
        builder.page_supplements.push(page.supplement.clone());
        builder.discover_in_frame(&mut found, &page.frame, number(rank), Transform::identity());
    }
    builder.finalize(found)
}
