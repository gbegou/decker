//! What a part shares with the others, by the inside of Typst.
//!
//! **This is the file to read again when Typst is upgraded**, with `compile.rs`. It is written
//! for Typst 0.14 and rests on these facts, none of which Typst promises:
//!
//! 1. All that a page takes from elsewhere (a number, a page, the entries cited) is asked of one
//!    table, the *introspector*, which is made by looking through the pages
//!    (`introspect_pages` in `typst-layout/src/pages/mod.rs`; [`of`] follows it line by line).
//! 2. The table is given to the layout from outside, *tracked*: what was asked of it is noted
//!    and can be asked again of another table ([`Reads`]). `typst::compile` ends its loop so.
//! 3. An element is known by its *location*, a number worked out from what it is and from how
//!    many equal ones came before it **in the same run**. Two parts give the same numbers to
//!    equal elements, so those of the others are put in the table under other names ([`named`]).
//!    What a part asks about its own elements is asked under the names it gave.
//! 4. Counters and states are worked out from the elements in the order of the table: the
//!    chapters before one need not be laid out with it for its number to be right.
//! 5. A chapter printed on both sides starts on an odd page, so the margins of its pages, which
//!    change sides with the number of the page, are right when it is laid out from page 1.
//! 6. A page carries its number (`Page::number`), which Typst counts from the first page of the
//!    run: [`joined`] counts again.
//! 7. A query gives whole elements, but what counts, refers and links asks only whether they are
//!    numbered, their label and their place; only outlines and `decker.typ` read titles and
//!    captions ([`bare`]). `Count` and `Refable` of formulas, notes, headings and figures say so.
//! 8. A span says which file it is of: those of two parts are never the same.
//!
//! `tests/parts.rs` fails when one of them is no longer true: it compares the pages with those
//! of the whole build, drawing by drawing.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};

use comemo::Track;
use typst::engine::Sink;
use typst::foundations::{Content, Label, NativeElement, Packed, Smart, StyleChain};
use typst::introspection::{Count, Introspector, IntrospectorBuilder, Location};
use typst::layout::{Frame, Page, Position, Transform};
use typst::math::EquationElem;
use typst::model::{
    CiteElem, CiteGroup, DocumentInfo, FigureElem, FigureKind, FootnoteBody, FootnoteElem, HeadingElem, TableElem,
};
use typst::syntax::Source;
use typst::visualize::ImageElem;
use typst::World;

use super::apart::Apart;
use super::cut::Titles;
use crate::compile;
use crate::engine::{CompileError, Desk, Diagnostic};
use crate::geometry::{span_starts, Kept};

/// An element and its place, its page counted from the first of its part.
type Placed = (Content, Position);

/// A part laid out.
#[derive(Debug)]
pub(super) struct Laid {
    /// The number it is known by.
    key: u64,
    /// The source it was laid out from.
    pub(super) source: Source,
    /// The pages it was laid out on, the first one new.
    pub(super) pages: Vec<Page>,
    /// The title, the authors and the language the document says it has.
    pub(super) info: DocumentInfo,
    /// Its elements as the other parts are told of them, under names no other part uses.
    named: Named,
    /// What it was made from besides its source.
    pub(super) reads: Reads,
    /// What Typst warned about.
    pub(super) warnings: Vec<Diagnostic>,
    /// What is wrong if the numbers are right: a reference to a label that is nowhere.
    pub(super) errors: Vec<Diagnostic>,
    /// Where the nodes of its source start, once asked.
    starts: OnceLock<Vec<(u64, usize)>>,
    /// Where everything is on its pages, once read.
    pub(super) places: Kept,
}

/// The elements of a part as the others are told of them.
#[derive(Debug)]
struct Named {
    /// The name of each in the other parts, by the one its part gave it.
    names: HashMap<Location, Location>,
    /// Without their words: what a count, a reference or a link asks for.
    bare: Vec<Placed>,
    /// The same ones with the words of the titles and of the captions, which a table of contents prints.
    titled: Vec<Placed>,
    /// The labels of the formulas and of the figures.
    labels: HashSet<String>,
}

impl Laid {
    /// The name an element has in the other parts and in the whole document.
    pub(super) fn name(&self, place: Location) -> Location {
        // One that is in no table is asked of by nobody: any name of its own will do.
        let other = || Location::new(typst::utils::hash128(&(self.key, place.hash())));
        self.named.names.get(&place).copied().unwrap_or_else(other)
    }

    /// Whether one of its formulas or figures has one of these labels.
    pub(super) fn is_named(&self, names: &HashSet<String>) -> bool {
        self.named.labels.iter().any(|label| names.contains(label))
    }

    /// Where the nodes of its source start (see [`span_starts`]).
    pub(super) fn starts(&self) -> &[(u64, usize)] {
        self.starts.get_or_init(|| span_starts(&self.source))
    }
}

/// What a layout asked, with what it was answered.
pub(super) struct Reads {
    /// What it asked the table of the elements: the numbers and the pages of other parts.
    table: comemo::Constraint<<Introspector as Track>::Call>,
    /// Of the files: the pictures, the entries, the modules, the fonts.
    files: comemo::Constraint<<dyn World as Track>::Call>,
}

impl fmt::Debug for Reads {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Reads")
    }
}

impl Reads {
    /// Whether a layout made from this table would be the same.
    pub(super) fn hold(&self, table: &Introspector) -> bool {
        self.table.validate(table)
    }

    /// Whether the files are those the part was laid out from.
    pub(super) fn same_files(&self, desk: &Desk<'_>, source: &Source) -> bool {
        let world = desk.world(source.clone());
        let world: &dyn World = &world;
        self.files.validate(world)
    }
}

/// Lays a part out once, with a table. `key` is the number the part is known by.
pub(super) fn lay(desk: &Desk<'_>, source: Source, key: u64, known: &Introspector) -> Result<Laid, CompileError> {
    let world = desk.world(source.clone());
    let reads = Reads { table: comemo::Constraint::new(), files: comemo::Constraint::new() };
    let mut said = Sink::new();
    let done = {
        let world: &dyn World = &world;
        let world = world.track_with(&reads.files);
        compile::evaluate(world, &source, &mut said)
            .and_then(|content| compile::lay_out(world, &content, known.track_with(&reads.table), &mut said))
    };
    let told = |found: &[typst::diag::SourceDiagnostic]| found.iter().map(|one| world.told(one)).collect::<Vec<_>>();
    let (pages, info) = match done {
        Ok(document) => (document.pages, document.info),
        Err(errors) => return Err(CompileError(told(&errors))),
    };
    let errors = told(&said.delayed());
    let warnings = told(&said.warnings());
    let named = named(&pages, key);
    Ok(Laid {
        key,
        source,
        pages,
        info,
        named,
        reads,
        warnings,
        errors,
        starts: OnceLock::new(),
        places: Kept::default(),
    })
}

/// The elements of the pages of a part, in order, as the other parts are told of them. `key` is
/// the number of the part.
///
/// The name of each is made from what it is, its label, and how many of the same come before it.
/// The one Typst gives is made from all that is in the element: with it, a letter typed in a note
/// would have every part that counts the notes laid out again.
fn named(pages: &[Page], key: u64) -> Named {
    let mut builder = IntrospectorBuilder::new();
    let mut found = Vec::new();
    for (rank, page) in pages.iter().enumerate() {
        builder.discover_in_frame(&mut found, &page.frame, number(rank), Transform::identity());
    }
    // It is the table that puts what is out of the flow (a note, a figure at the top of a page)
    // where it is in the text.
    let table = builder.finalize(found);
    let mut named = Named { names: HashMap::new(), bare: Vec::new(), titled: Vec::new(), labels: HashSet::new() };
    let mut ranks: HashMap<(&str, Option<Label>), usize> = HashMap::new();
    for element in table.all() {
        let Some(place) = element.location() else { continue };
        // A formula in a sentence is not counted here either: another would rename all after it.
        let Some(bare) = bare(element, false) else { continue };
        let what = (element.elem().name(), element.label());
        let rank = ranks.entry(what).or_default();
        *rank += 1;
        let name = Location::new(typst::utils::hash128(&(key, what, *rank)));
        named.names.insert(place, name);
        let counted = element.is::<EquationElem>() || element.is::<FigureElem>();
        named.labels.extend(element.label().filter(|_| counted).map(|label| label.resolve().to_string()));
        let at = table.position(place);
        named.bare.push((bare.located(name), at));
        named.titled.extend(self::bare(element, true).map(|titled| (titled.located(name), at)));
    }
    named
}

/// An element without what nobody asks for from another part, so that typing there changes nothing
/// here: the words of a formula, of a note, of a title and of a caption (these two kept with
/// `titles`), and where it is in the source, which a mistake alone would tell. What is left is what
/// it is counted, referred to and linked by. `None` for a formula in a sentence, which is not
/// counted. (A document whose own Typst may ask for more is not cut: `cut.rs`.)
fn bare(element: &Content, titles: bool) -> Option<Content> {
    Some(if let Some(formula) = element.to_packed::<EquationElem>() {
        if formula.update().is_none() && formula.label().is_none() {
            return None;
        }
        afresh(formula, |formula| formula.body = Content::empty())
    } else if let Some(note) = element.to_packed::<FootnoteElem>() {
        afresh(note, |note| {
            if matches!(note.body, FootnoteBody::Content(_)) {
                note.body = FootnoteBody::Content(Content::empty());
            }
        })
    } else if let Some(heading) = element.to_packed::<HeadingElem>() {
        afresh(heading, |heading| {
            if !titles {
                heading.body = Content::empty();
            }
        })
    } else if let Some(figure) = element.to_packed::<FigureElem>() {
        afresh(figure, |figure| {
            figure.body = Content::empty();
            if !titles {
                figure.caption.set(None);
            }
        })
    } else if let Some(citations) = element.to_packed::<CiteGroup>() {
        afresh(citations, |group| {
            let of_one = |one: &Packed<CiteElem>| Packed::new(CiteElem::clone(one));
            group.children = group.children.iter().map(of_one).collect();
        })
    } else {
        element.clone()
    })
}

/// A copy of an element, changed, that does not say where it is in the source.
fn afresh<T: NativeElement + Clone>(element: &Packed<T>, change: impl FnOnce(&mut T)) -> Content {
    let mut inside = T::clone(element);
    change(&mut inside);
    let copy = Content::new(inside);
    match element.label() {
        Some(label) => copy.labelled(label),
        None => copy,
    }
}

/// What a part is told of the others.
pub(super) struct Told {
    /// The words of their titles it prints.
    pub(super) titles: Titles,
    /// The formulas or figures it is not told of, but for those of the parts it needs (`apart.rs`).
    pub(super) without: Option<(Apart, Vec<bool>)>,
}

impl Told {
    /// Whether it is told of an element of the part of a rank.
    fn has(&self, rank: usize, element: &Content) -> bool {
        let Some((apart, _)) = self.without.as_ref().filter(|(_, needed)| !needed[rank]) else { return true };
        let figure = |figure: &Packed<FigureElem>| {
            // Those that `decker.typ` counts by chapter; a listing or a theorem is counted through all.
            let kind = figure.kind.get_ref(StyleChain::default());
            !matches!(kind, Smart::Custom(FigureKind::Elem(kind)) if *kind == ImageElem::ELEM || *kind == TableElem::ELEM)
        };
        (!apart.equations || !element.is::<EquationElem>())
            && (!apart.figures || element.to_packed::<FigureElem>().is_none_or(figure))
    }

    /// Whether it is told of the words of an element.
    fn has_words(&self, element: &Content) -> bool {
        match self.titles {
            Titles::None => false,
            Titles::Chapters => element
                .to_packed::<HeadingElem>()
                .is_some_and(|heading| heading.resolve_level(StyleChain::default()) == NonZeroUsize::MIN),
            Titles::All => true,
        }
    }
}

/// The table for the part of rank `own`: its own elements under the names its layout gives them,
/// those of the others that it is `told` of under their other names.
pub(super) fn of(parts: &[Option<Arc<Laid>>], own: usize, told: &Told, odd: bool) -> Introspector {
    let mut builder = IntrospectorBuilder::new();
    let mut all: Vec<Placed> = Vec::new();
    let mut last: Option<&Page> = None;
    for (rank, part) in parts.iter().enumerate() {
        let Some(part) = part else { continue };
        if let Some(blank) = last.filter(|_| odd && builder.pages % 2 == 1) {
            builder.pages += 1;
            builder.page_numberings.push(blank.numbering.clone());
            builder.page_supplements.push(blank.supplement.clone());
        }
        let first = builder.pages;
        for (at, page) in part.pages.iter().enumerate() {
            builder.page_numberings.push(page.numbering.clone());
            builder.page_supplements.push(page.supplement.clone());
            if rank == own {
                builder.discover_in_frame(&mut all, &page.frame, number(first + at), Transform::identity());
            }
        }
        if rank != own {
            let elements = part.named.bare.iter().zip(&part.named.titled);
            all.extend(elements.filter(|((element, _), _)| told.has(rank, element)).map(|(bare, titled)| {
                let (element, place) = if told.has_words(&bare.0) { titled } else { bare };
                (element.clone(), Position { page: number(first + place.page.get() - 1), point: place.point })
            }));
        }
        builder.pages += part.pages.len();
        last = part.pages.last();
    }
    builder.finalize(all)
}

/// The pages of the parts, one after the other, each with its number, and the blank ones that
/// bring a chapter to a page on the right; and the rank of the first page of each part. `true` beside a part: its first page is page 1.
pub(super) fn joined<'a>(parts: impl Iterator<Item = (&'a [Page], bool)>, odd: bool) -> (Vec<Page>, Vec<usize>) {
    let (mut pages, mut first): (Vec<Page>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut count = 0;
    for (part, restarts) in parts {
        if let Some(blank) = pages.last().filter(|_| odd && pages.len() % 2 == 1).map(blank_after) {
            count += 1;
            pages.push(blank);
        }
        if restarts {
            count = 0;
        }
        first.push(pages.len());
        for (rank, page) in part.iter().enumerate() {
            count += 1;
            // Typst counted from 1 in the part: a jump is where the main matter starts.
            if rank > 0 && page.number != part[rank - 1].number + 1 {
                count = page.number;
            }
            pages.push(Page { number: count, ..page.clone() });
        }
    }
    (pages, first)
}

/// The page with nothing on it after a page.
fn blank_after(page: &Page) -> Page {
    let frame = Frame::hard(page.frame.size());
    Page {
        frame,
        fill: page.fill.clone(),
        numbering: page.numbering.clone(),
        supplement: page.supplement.clone(),
        number: page.number + 1,
    }
}

/// A page number of Typst, from 1, for a rank from 0.
pub(super) fn number(rank: usize) -> NonZeroUsize {
    NonZeroUsize::MIN.saturating_add(rank)
}
