//! A chapter typeset alone, among the numbers and places of the rest of the document.
//!
//! A chapter starts on a new page, so its pages depend on the others only by numbers. Typst
//! keeps the numbers and places of everything in one table (its *introspector*), made by
//! looking through the pages. [`Rest`] keeps the part of that table that the other chapters
//! made at the last whole build; [`Rest::with`] puts a chapter's new pages between them. A
//! chapter laid out against the table so made finds the number of a formula of another
//! chapter, the rank of a cited entry or its own page numbers by the usual way.

use std::num::NonZeroUsize;
use std::ops::Range;

use typst::foundations::{Content, Label, Selector};
use typst::introspection::{Introspector, IntrospectorBuilder, Location};
use typst::layout::{Page, PagedDocument, Position, Transform};
use typst::utils::PicoStr;

/// An element and its place.
pub type Placed = (Content, Position);

/// What the chapters around one left at the last whole build.
#[derive(Clone)]
pub struct Rest {
    /// The elements before the chapter.
    before: Vec<Placed>,
    /// Those after it.
    after: Vec<Placed>,
    /// The pages of the chapter in the whole build, from 0.
    pub pages: Range<usize>,
    /// How many pages the whole build has.
    count: usize,
}

/// The page of a label, from 0.
pub fn page_of(document: &PagedDocument, label: &str) -> Option<usize> {
    let selector = Selector::Label(Label::new(PicoStr::intern(label))?);
    let found = document.introspector.query_first(&selector)?;
    Some(document.introspector.page(found.location()?).get() - 1)
}

/// A page number of Typst, from 1, for a rank from 0.
pub fn number(rank: usize) -> NonZeroUsize {
    NonZeroUsize::MIN.saturating_add(rank)
}

/// The elements of some pages, in order, each under another name than it has: the chapter
/// typeset alone gives its elements names by the same rule as the whole document does, and two
/// equal formulas of two chapters would then be taken for one.
pub fn elements(pages: &[Page], range: Range<usize>, salt: usize) -> Vec<Placed> {
    let mut builder = IntrospectorBuilder::new();
    let mut found = Vec::new();
    for rank in range {
        builder.discover_in_frame(&mut found, &pages[rank].frame, number(rank), Transform::identity());
    }
    let table = builder.finalize(found);
    let renamed = table.all().filter_map(|element| {
        let place = element.location()?;
        let mut element = element.clone();
        element.set_location(Location::new(typst::utils::hash128(&(salt, place.hash()))));
        Some((element, table.position(place)))
    });
    renamed.collect()
}

impl Rest {
    /// What is around the chapter that has these pages.
    pub fn around(document: &PagedDocument, pages: Range<usize>) -> Rest {
        let count = document.pages.len();
        Rest {
            before: elements(&document.pages, 0..pages.start, 1),
            after: elements(&document.pages, pages.end..count, 2),
            pages,
            count,
        }
    }

    /// The table of the whole document with these pages for the chapter.
    pub fn with(&self, chapter: &[Page]) -> Introspector {
        let mut builder = IntrospectorBuilder::new();
        builder.pages = self.count - self.pages.len() + chapter.len();
        // Every page has the numbering of the chapter's: the trials have no other.
        let numbering = chapter.first().and_then(|page| page.numbering.clone());
        let supplement = chapter.first().map(|page| page.supplement.clone()).unwrap_or_default();
        builder.page_numberings = vec![numbering; builder.pages];
        builder.page_supplements = vec![supplement; builder.pages];
        let mut all = self.before.clone();
        for (rank, page) in chapter.iter().enumerate() {
            let at = number(self.pages.start + rank);
            builder.discover_in_frame(&mut all, &page.frame, at, Transform::identity());
        }
        // The chapters after move by the pages the chapter gained or lost.
        all.extend(self.after.iter().map(|(element, place)| {
            let rank = place.page.get() - 1 + chapter.len() - self.pages.len();
            (element.clone(), Position { page: number(rank), point: place.point })
        }));
        builder.finalize(all)
    }
}
