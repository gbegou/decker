//! Two copies of a text made one, word by word.
//!
//! Our copy is the spine: every word of ours is in the result. Each change they made is put on it as a tracked
//! change of theirs. Where both changed the same words, or words next to each other, ours are struck and theirs
//! are inserted beside them: one choice, which nobody but the person makes.

use std::collections::BTreeSet;

use decker_text::{Change, CharStyle, Inline, InlineKind, Note, Text};

use super::spots::{shared, Copy, Shared, Spot};
use super::tokens::Words;
use super::{By, Tally};

/// Our text with the changes they made since the base, each marked as theirs. What the two copies cannot both
/// have is counted in `tally`.
pub(super) fn merged(by: &By, base: &Text, ours: &Text, theirs: &Text, tally: &mut Tally) -> Text {
    if base == theirs && by.gone.is_empty() {
        return ours.clone();
    }
    let (base, ours, theirs) = (Words::new(base), Words::new(ours), Words::new(theirs));
    let sides = Sides::new(&base, &ours, &theirs);
    let mut found = tally.clone();
    let text = sides.join(by, &BTreeSet::new(), &mut found);
    // A comment of theirs on words we took out would have no place left: the words come back with it, as a choice.
    let placed: BTreeSet<u64> = text.comment_ids().into_iter().collect();
    let lost = |to: &usize| {
        let cells = &theirs.cells[theirs.tokens[*to].cells.clone()];
        cells.iter().flat_map(|cell| &cell.comments).any(|id| !placed.contains(id) && !by.gone.contains(id))
    };
    let held: BTreeSet<usize> =
        (0..base.tokens.len()).filter(|at| sides.theirs.kept[*at].as_ref().is_some_and(lost)).collect();
    if held.is_empty() {
        *tally = found;
        return text;
    }
    tally.choices += 1;
    sides.join(by, &held, tally)
}

/// A text with all of it struck by them. What waits for a decision already keeps its own mark.
pub(super) fn struck(by: &By, text: &Text) -> Text {
    marked(by, text, Change::Deleted)
}

/// A text with all of it inserted by them.
pub(super) fn inserted(by: &By, text: &Text) -> Text {
    marked(by, text, Change::Inserted)
}

/// A text with a mark of theirs on all that has none.
fn marked(by: &By, text: &Text, change: Change) -> Text {
    let mark = |cell: &Inline| by.mark(cell, change);
    Text::from_inlines(text.inlines().iter().map(mark).collect())
}

/// A text as it is once every change marked by this merge is accepted. The changes tracked before stay.
pub(super) fn taken(by: &By, text: Text) -> Text {
    let mut left = Vec::new();
    for mut inline in text.into_inlines() {
        if inline.revision.as_ref() == Some(&by.deleted) {
            continue;
        }
        if inline.revision.as_ref() == Some(&by.inserted) {
            inline.revision = None;
        }
        left.push(inline);
    }
    Text::from_inlines(left)
}

/// The three texts, lined up.
struct Sides<'a> {
    /// The text both started from.
    base: &'a Words,
    /// Our copy.
    ours: Copy<'a>,
    /// Their copy.
    theirs: Copy<'a>,
    /// The stretches both changed.
    shared: Vec<Shared>,
    /// The places where both added the same words.
    agreed: BTreeSet<usize>,
    /// How many sentences both changed without touching the same words.
    close: usize,
}

impl<'a> Sides<'a> {
    /// Lines the three up, and finds where both changed something.
    fn new(base: &'a Words, ours: &'a Words, theirs: &'a Words) -> Sides<'a> {
        let meetings = base.meetings();
        let (ours, theirs) = (Copy::new(base, ours, &meetings), Copy::new(base, theirs, &meetings));
        let (mut own, mut their) = (ours.spots(base, &meetings), theirs.spots(base, &meetings));
        let agreed: Vec<Spot> =
            own.iter().filter(|spot| their.contains(spot) && ours.agrees(**spot, &theirs, **spot)).copied().collect();
        own.retain(|spot| !agreed.contains(spot));
        their.retain(|spot| !agreed.contains(spot));
        let shared = shared(base, &meetings, (&ours, &own), (&theirs, &their));

        // The sentence a change is in, by its rank; none for a sentence added between two others.
        let free = |spot: &&Spot| {
            let is_new = spot.start == spot.end && meetings[spot.start];
            let is_shared = |one: &Shared| one.spot.start <= spot.start && spot.end <= one.spot.end;
            !is_new && !shared.iter().any(is_shared)
        };
        let sentence = |spot: &Spot| meetings[..=spot.start].iter().filter(|meets| **meets).count();
        let sentences = |spots: &[Spot]| spots.iter().filter(free).map(sentence).collect::<BTreeSet<_>>();
        let close = sentences(&own).intersection(&sentences(&their)).count();
        let agreed = agreed.iter().map(|spot| spot.end).collect();
        Sides { base, ours, theirs, shared, agreed, close }
    }

    /// The text made of the three. The tokens of the base `held` come back when we took them out.
    fn join(&self, by: &By, held: &BTreeSet<usize>, tally: &mut Tally) -> Text {
        tally.close += self.close;
        let mut out: Vec<Inline> = Vec::new();
        let mut shared = self.shared.iter().peekable();
        let mut at = 0;
        // Whether what was added at `at` is in the result already.
        let mut added = false;
        loop {
            if let Some(next) = shared.next_if(|next| next.spot.start == at && next.from_before && !added) {
                self.choice(by, next, &mut out, tally);
                (at, added) = (next.spot.end, true);
                continue;
            }
            if !added {
                self.additions(by, at, &mut out);
            }
            if let Some(next) = shared.next_if(|next| next.spot.start == at && next.spot.end > at) {
                self.choice(by, next, &mut out, tally);
                (at, added) = (next.spot.end, true);
                continue;
            }
            if at == self.base.tokens.len() {
                return Text::from_inlines(out);
            }
            self.token(by, at, held.contains(&at), &mut out, tally);
            (at, added) = (at + 1, false);
        }
    }

    /// Adds the cells of one of our tokens, struck by them or as they are.
    fn put_ours(&self, by: &By, to: usize, is_struck: bool, out: &mut Vec<Inline>) {
        let cells = &self.ours.words.cells[self.ours.words.tokens[to].cells.clone()];
        out.extend(cells.iter().map(|cell| if is_struck { by.mark(cell, Change::Deleted) } else { by.noted(cell) }));
    }

    /// Adds a token that both wrote in the same way, with the comments of both.
    fn put_both(&self, by: &By, own: usize, their: usize, out: &mut Vec<Inline>) {
        let cells = |words: &Words, at: usize| words.cells[words.tokens[at].cells.clone()].to_vec();
        for (own, their) in cells(self.ours.words, own).iter().zip(&cells(self.theirs.words, their)) {
            out.push(Inline { comments: by.comments(own, their), ..by.noted(own) });
        }
    }

    /// Adds the cells of one of their tokens, inserted. What they had struck is not brought here: we never had it,
    /// or we have it struck too. `is_known` is for a word of the base, that waits for a decision only in their copy.
    fn put_theirs(&self, by: &By, to: usize, is_known: bool, out: &mut Vec<Inline>) {
        let token = &self.theirs.words.tokens[to];
        if token.change() == Some(Change::Deleted) {
            return;
        }
        for cell in &self.theirs.words.cells[token.cells.clone()] {
            let mut cell = cell.clone();
            if is_known {
                cell.revision = None;
            }
            out.push(by.mark(&cell, Change::Inserted));
        }
    }

    /// What each added at a place of the base, ours first.
    fn additions(&self, by: &By, at: usize, out: &mut Vec<Inline>) {
        self.ours.added[at].clone().for_each(|to| self.put_ours(by, to, false, out));
        if !self.agreed.contains(&at) {
            self.theirs.added[at].clone().for_each(|to| self.put_theirs(by, to, false, out));
        }
    }

    /// A stretch both changed: ours struck, theirs inserted. What the two wordings start and end with stays as it is.
    fn choice(&self, by: &By, shared: &Shared, out: &mut Vec<Inline>, tally: &mut Tally) {
        let (ours, theirs) = (self.ours.across(shared), self.theirs.across(shared));
        let is_struck = |to: &usize| self.theirs.words.tokens[*to].change() == Some(Change::Deleted);
        let theirs: Vec<usize> = theirs.into_iter().filter(|to| !is_struck(to)).collect();
        let same = |(own, their): &(&usize, &usize)| {
            let (own, their) = (&self.ours.words.tokens[**own], &self.theirs.words.tokens[**their]);
            own.change().is_none() && own.is_the_same_as(their)
        };
        let start = ours.iter().zip(&theirs).take_while(same).count();
        let (own, their) = (&ours[start..], &theirs[start..]);
        let end = own.iter().rev().zip(their.iter().rev()).take_while(same).count();
        let (own, their) = (&own[..own.len() - end], &their[..their.len() - end]);
        tally.choices += usize::from(!own.is_empty() || !their.is_empty());
        ours.iter().zip(&theirs).take(start).for_each(|(own, their)| self.put_both(by, *own, *their, out));
        own.iter().for_each(|to| self.put_ours(by, *to, true, out));
        their.iter().for_each(|to| self.put_theirs(by, *to, self.theirs.kept.contains(&Some(*to)), out));
        let tail = ours[ours.len() - end..].iter().zip(&theirs[theirs.len() - end..]);
        tail.for_each(|(own, their)| self.put_both(by, *own, *their, out));
    }

    /// A token of the base outside the stretches both changed: kept, taken out by one, or decided.
    fn token(&self, by: &By, at: usize, is_held: bool, out: &mut Vec<Inline>, tally: &mut Tally) {
        let before = self.base.tokens[at].change();
        match (self.ours.kept[at], self.theirs.kept[at]) {
            (Some(own), Some(their)) => self.kept(by, at, (own, their), out, tally),
            // They refused what was inserted, or accepted that it goes: so it is for us, if we did not decide.
            (Some(own), None) if before.is_some() && self.ours.words.tokens[own].change() == before => {}
            // They took out words of theirs that still waited here for our decision.
            (Some(own), None) if before.is_none() && self.is_pending(own) => {}
            (Some(own), None) => {
                tally.choices += usize::from(before.is_some());
                self.put_ours(by, own, true, out);
            }
            (None, Some(their)) => {
                let kept_there = before.is_some() && self.theirs.words.tokens[their].change().is_none();
                tally.choices += usize::from(kept_there);
                if kept_there || is_held {
                    self.put_theirs(by, their, true, out);
                }
            }
            (None, None) => {}
        }
    }

    /// Whether one of our tokens is inserted and waits for a decision.
    fn is_pending(&self, own: usize) -> bool {
        self.ours.words.tokens[own].change() == Some(Change::Inserted)
    }

    /// A token the three have: its characters are the same, not always its style, its comments or its mark.
    fn kept(&self, by: &By, at: usize, (own, their): (usize, usize), out: &mut Vec<Inline>, tally: &mut Tally) {
        let (b, o, t) = (&self.base.tokens[at], &self.ours.words.tokens[own], &self.theirs.words.tokens[their]);
        if let (Some(base), Some(ours), Some(theirs)) =
            (self.base.note(b), self.ours.words.note(o), self.theirs.words.note(t))
        {
            if theirs != base && theirs != ours {
                return self.note(by, (own, their), (base, ours, theirs), out, tally);
            }
        }
        let is_theirs = t.revision != b.revision && (o.revision == b.revision || o.change() == Some(Change::Inserted));
        // What waits only in their copy is no news: we have it for good.
        let is_news = !(b.revision.is_none() && t.change() == Some(Change::Inserted));
        let revision = if is_theirs && is_news { &t.revision } else { &o.revision };
        for place in 0..o.cells.len() {
            let own = &self.ours.words.cells[o.cells.start + place];
            let base = self.base.cells.get(b.cells.start + place).unwrap_or(own);
            let their = self.theirs.words.cells.get(t.cells.start + place).unwrap_or(own);
            let mut cell = by.noted(own);
            cell.revision.clone_from(revision);
            cell.comments = by.comments(own, their);
            if let (InlineKind::Run(b), InlineKind::Run(o), InlineKind::Run(t)) =
                (&base.kind, &mut cell.kind, &their.kind)
            {
                o.style = style(&b.style, &o.style, &t.style);
            }
            out.push(cell);
        }
    }

    /// A note they changed. A note is one mark in the text, so ours is struck and the one of both comes beside it.
    fn note(
        &self,
        by: &By,
        (own, their): (usize, usize),
        (base, ours, theirs): (&Text, &Text, &Text),
        out: &mut Vec<Inline>,
        tally: &mut Tally,
    ) {
        let mut inside = Tally::default();
        let both = taken(by, merged(by, base, ours, theirs, &mut inside));
        self.put_ours(by, own, true, out);
        let mut cell = self.theirs.words.cells[self.theirs.words.tokens[their].cells.start].clone();
        let content = if inside.choices == 0 { both } else { theirs.clone() };
        tally.choices += usize::from(inside.choices > 0);
        tally.close += inside.close;
        cell.kind = InlineKind::Note(Note { content });
        cell.revision = None;
        out.push(by.mark(&cell, Change::Inserted));
    }
}

/// The style of a character both may have changed: each property as whoever changed it left it.
fn style(base: &CharStyle, ours: &CharStyle, theirs: &CharStyle) -> CharStyle {
    /// A property: theirs when we left it as it was.
    macro_rules! of_both {
        ($($field:ident),*) => {
            CharStyle {
                $($field: if ours.$field == base.$field { &theirs.$field } else { &ours.$field }.clone()),*
            }
        };
    }
    of_both!(bold, italic, underline, strike, small_caps, code, script, color, highlight, named, link, language, unread)
}
