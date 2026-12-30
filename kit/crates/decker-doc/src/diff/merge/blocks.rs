//! One block that the two copies have, made one.
//!
//! What is written in words shows their changes as tracked changes. What has no words is merged field by field, and
//! nothing shows it: the level of a heading, the width of a figure. Between the two are the things that cannot be
//! struck in part: the formula of an equation, a picture, code. There the block is there twice: ours struck, then
//! the one of both inserted. So it is when each put the block in other editions: a guess would print it for somebody
//! who is not to read it.

use decker_text::{Change, Revision, Text};

use super::{fields, table, words, By, Tally};
use crate::block::{Block, BlockAttrs, BlockKind, Part};
use crate::diff::{each_text, shape, Draft};

/// The three forms of a block: of the base, ours, theirs.
pub(super) type Three<'a> = (&'a Block, &'a Block, &'a Block);

/// The block, or the two blocks, that stand for one both copies have.
pub(super) fn merged(by: &By, (base, ours, theirs): Three, tally: &mut Tally) -> Vec<Draft> {
    let same = |one: &Block, other: &Block| one.attrs.has_tags_of(&other.attrs);
    if !same(ours, base) && !same(theirs, base) && !same(ours, theirs) {
        tally.choices += 1;
        return side_by_side(by, ours, (theirs.attrs.clone(), theirs.kind.clone()));
    }
    let attrs = attrs((&base.attrs, &ours.attrs, &theirs.attrs), tally);
    if let (BlockKind::Table(b), BlockKind::Table(o), BlockKind::Table(t)) = (&base.kind, &ours.kind, &theirs.kind) {
        return match table::merged(by, (b, o, t), tally) {
            Some((table, is_reordered)) => {
                if is_reordered {
                    tally.reordered.push(ours.id);
                }
                vec![(attrs, BlockKind::Table(table))]
            }
            None => {
                tally.choices += 1;
                side_by_side(by, ours, (attrs, theirs.kind.clone()))
            }
        };
    }
    let mut clash = false;
    let is_one_kind = |other: &Block| std::mem::discriminant(&other.kind) == std::mem::discriminant(&base.kind);
    let mut kind = if is_one_kind(ours) && is_one_kind(theirs) {
        fields::all(&shape(&base.kind), &shape(&ours.kind), &shape(&theirs.kind), &mut clash)
    } else {
        theirs.kind.clone()
    };
    let is_replaced = has_no_words(&base.kind) != has_no_words(&theirs.kind)
        && has_no_words(&ours.kind) != has_no_words(&theirs.kind);
    if !is_replaced {
        each_text(&mut kind, |part, text| *text = part_of(by, (base, ours, theirs), part, tally));
        // Our own formula, our own picture: nothing of theirs can be shown, and only a clash of the rest is left.
        tally.choices += usize::from(clash);
        return vec![(attrs, kind)];
    }
    let mut inside = Tally::default();
    each_text(&mut kind, |part, text| {
        *text = words::taken(by, part_of(by, (base, ours, theirs), part, &mut inside));
    });
    if clash || inside.choices > 0 {
        // Both changed it: theirs is offered as they made it.
        tally.choices += 1;
        kind = theirs.kind.clone();
    }
    tally.close += inside.close;
    side_by_side(by, ours, (attrs, kind))
}

/// One text of a block, merged. One that a copy does not have is empty there.
fn part_of(by: &By, (base, ours, theirs): Three, part: &Part, tally: &mut Tally) -> Text {
    let of = |block: &Block| block.kind.text(part).cloned().unwrap_or_default();
    words::merged(by, &of(base), &of(ours), &of(theirs), tally)
}

/// What a block holds that is no text of decker and that no field can stand for: two that differ are never mixed.
fn has_no_words(kind: &BlockKind) -> Vec<String> {
    match kind {
        BlockKind::Equation(equation) => vec![equation.source.clone()],
        BlockKind::Code(code) => vec![code.source.clone()],
        BlockKind::Figure(figure) => figure.pictures.iter().map(|picture| picture.source.clone()).collect(),
        BlockKind::Raw(raw) => vec![format!("{raw:?}")],
        BlockKind::Listing(listing) => vec![format!("{listing:?}")],
        _ => Vec::new(),
    }
}

/// Our block struck, and beside it another inserted by them.
fn side_by_side(by: &By, ours: &Block, (attrs, kind): Draft) -> Vec<Draft> {
    let inserted = BlockAttrs { revision: Some(by.inserted.clone()), ..attrs };
    vec![struck(by, ours), (inserted, kind)]
}

/// One of our blocks, removed by them. What waits for a decision already keeps its own mark.
pub(super) fn struck(by: &By, ours: &Block) -> Draft {
    let revision = ours.attrs.revision.clone().or(Some(by.deleted.clone()));
    let mut kind = ours.kind.clone();
    by.without_gone(&mut kind);
    (BlockAttrs { revision, ..ours.attrs.clone() }, kind)
}

/// One of their blocks, added by them; `None` when they had struck it already: it says nothing we have.
pub(super) fn inserted(by: &By, theirs: &Block) -> Option<Draft> {
    let is_struck = |revision: &Revision| revision.change == Change::Deleted;
    if theirs.attrs.revision.as_ref().is_some_and(is_struck) {
        return None;
    }
    let revision = theirs.attrs.revision.clone().or(Some(by.inserted.clone()));
    let mut kind = theirs.kind.clone();
    by.without_gone(&mut kind);
    Some((BlockAttrs { revision, ..theirs.attrs.clone() }, kind))
}

/// What any block has, field by field. A label is ours when both changed it.
fn attrs((base, ours, theirs): (&BlockAttrs, &BlockAttrs, &BlockAttrs), tally: &mut Tally) -> BlockAttrs {
    let mut clash = false;
    // What waits only in their copy is no news: we have it for good.
    let is_known = |one: &Option<Revision>| {
        base.revision.is_none() && one.as_ref().is_some_and(|one| one.change == Change::Inserted)
    };
    let revision = if theirs.revision == base.revision || is_known(&theirs.revision) {
        ours.revision.clone()
    } else if ours.revision == base.revision || is_known(&ours.revision) {
        theirs.revision.clone()
    } else {
        ours.revision.clone()
    };
    let attrs = BlockAttrs {
        label: fields::one(&base.label, &ours.label, &theirs.label, &mut clash),
        continues: ours.continues,
        deeper: ours.deeper,
        landscape: fields::one(&base.landscape, &ours.landscape, &theirs.landscape, &mut clash),
        place: fields::one(&base.place, &ours.place, &theirs.place, &mut clash),
        wide: fields::one(&base.wide, &ours.wide, &theirs.wide, &mut clash),
        language: fields::one(&base.language, &ours.language, &theirs.language, &mut clash),
        only: fields::one(&base.only, &ours.only, &theirs.only, &mut clash),
        around: fields::one(&base.around, &ours.around, &theirs.around, &mut clash),
        unread: fields::one(&base.unread, &ours.unread, &theirs.unread, &mut clash),
        revision,
    };
    let depth = fields::one(&base.depth(), &ours.depth(), &theirs.depth(), &mut clash);
    tally.choices += usize::from(clash);
    attrs.at_depth(depth)
}
