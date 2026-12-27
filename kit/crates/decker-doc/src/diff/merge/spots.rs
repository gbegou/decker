//! Where two people changed a text: which stretches of the base each changed, and which of those are so near each
//! other that no rule can join them.

use std::ops::Range;

use decker_text::Change;

use super::tokens::{Token, Words};
use crate::diff::{align, align_by_worth, words, Step};

/// One copy of a text against the base: which of its tokens are those of the base, and which are its own.
pub(super) struct Copy<'a> {
    /// The text.
    pub words: &'a Words,
    /// For each token of the base, the rank of the same one here.
    pub kept: Vec<Option<usize>>,
    /// What was added at each place of the base: before its first token, … after its last.
    pub added: Vec<Range<usize>>,
}

/// A stretch of the base that one person changed, with what they put at its end. It is empty (`start == end`)
/// when they only added something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    /// The first token changed.
    pub start: usize,
    /// The token after the last one changed.
    pub end: usize,
}

/// A stretch of the base that both changed, to be settled as one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shared {
    /// The first token of the stretch, and the one after its last.
    pub spot: Spot,
    /// Whether what was added before its first token is in it.
    pub from_before: bool,
}

/// Whether a token can stand for another one of the base: the same content, in a state that leads from one to the
/// other. A deleted word is not the one that was inserted.
fn follows(base: &Words, at: usize, copy: &Words, to: usize) -> bool {
    let (one, other) = (&base.tokens[at], &copy.tokens[to]);
    if (one.change(), other.change()) == (Some(Change::Deleted), Some(Change::Inserted)) {
        return false;
    }
    match (base.note(one), copy.note(other)) {
        (Some(one), Some(other)) => words::likeness(one, other) >= crate::diff::ALIKE,
        _ => one.is_the_same_as(other),
    }
}

/// The way from the base to a copy: the sentences that did not change first, then the words between them. Word by word
/// alone, the points and the spaces of a sentence would be found again in another.
fn steps(base: &Words, copy: &Words, meetings: &[bool]) -> Vec<Step> {
    let (old, new) = (sentences(base, meetings), sentences(copy, &copy.meetings()));
    let is_whole = |a: &Range<usize>, b: &Range<usize>| {
        a.len() == b.len()
            && base.count(a.clone()) > 1
            && a.clone().zip(b.clone()).all(|(a, b)| follows(base, a, copy, b))
    };
    let mut steps = Vec::new();
    let (mut a, mut b) = (0, 0);
    let words = |a: Range<usize>, b: Range<usize>| {
        let (old, new): (Vec<usize>, Vec<usize>) = (a.clone().collect(), b.clone().collect());
        /// What a word found again is worth, against a space or a sign.
        const WORD: u32 = 4;
        let worth = |at: &usize| if base.count(*at..*at + 1) > 0 { WORD } else { 1 };
        let found = align_by_worth(&old, &new, |a, b| follows(base, *a, copy, *b), worth);
        found.into_iter().map(move |step| match step {
            Step::Same(one, other) => Step::Same(one + a.start, other + b.start),
            Step::Removed(one) => Step::Removed(one + a.start),
            Step::Added(other) => Step::Added(other + b.start),
        })
    };
    for step in align(&old, &new, is_whole) {
        if let Step::Same(one, other) = step {
            let (one, other) = (&old[one], &new[other]);
            steps.extend(words(a..one.start, b..other.start));
            steps.extend(one.clone().zip(other.clone()).map(|(one, other)| Step::Same(one, other)));
            (a, b) = (one.end, other.end);
        }
    }
    steps.extend(words(a..base.tokens.len(), b..copy.tokens.len()));
    steps
}

/// The sentences of a text, without the space after each.
fn sentences(words: &Words, meetings: &[bool]) -> Vec<Range<usize>> {
    let mut sentences = Vec::new();
    let mut start = 0;
    for at in 1..=words.tokens.len() {
        if meetings[at] || at == words.tokens.len() {
            if !words.tokens[start..at].iter().all(Token::is_space) {
                sentences.push(start..at);
            }
            start = at;
        }
    }
    sentences
}

impl<'a> Copy<'a> {
    /// Lines a copy up with the base. `meetings` says where the sentences of the base meet.
    pub fn new(base: &Words, copy: &'a Words, meetings: &[bool]) -> Copy<'a> {
        let steps = steps(base, copy, meetings);
        let mut kept = Vec::with_capacity(base.tokens.len());
        let mut added = vec![0..0; base.tokens.len() + 1];
        for step in steps {
            match step {
                Step::Same(_, to) => kept.push(Some(to)),
                Step::Removed(_) => kept.push(None),
                Step::Added(to) => {
                    let range = &mut added[kept.len()];
                    *range = if range.start == range.end { to..to + 1 } else { range.start..to + 1 };
                }
            }
        }
        let mut copy = Copy { words: copy, kept, added };
        copy.settle_removals(base, meetings);
        copy.settle_additions(base, meetings);
        copy
    }

    /// Puts what was removed where a reader sees it. "It is deep. It is cold." without its second sentence lost
    /// " It is cold." as well as ". It is cold": the words are the same. A whole sentence is preferred, then what
    /// stands last, so that two copies that lost the same are seen to agree.
    fn settle_removals(&mut self, base: &Words, meetings: &[bool]) {
        let mut at = 0;
        while at < self.kept.len() {
            let (mut start, mut end) = (at, at);
            while end < self.kept.len() && self.kept[end].is_none() {
                end += 1;
            }
            at = end + 1;
            if start == end || !(start..=end).all(|place| self.is_free(place)) {
                continue;
            }
            // As far to the left as it goes, then to the right, with the best place kept in mind.
            while let Some(before) = start.checked_sub(1).filter(|_| self.is_free(start)) {
                let Some(to) = self.kept[before].filter(|to| follows(base, end - 1, self.words, *to)) else { break };
                (self.kept[end - 1], self.kept[before]) = (Some(to), None);
                (start, end) = (before, end - 1);
            }
            let mut best = start;
            let mut place = start;
            let length = end - start;
            let mut moves = 0;
            while let Some(to) = self.kept.get(place + length).copied().flatten() {
                if !self.is_free(place + length) || !follows(base, place, self.words, to) {
                    break;
                }
                (self.kept[place], self.kept[place + length]) = (Some(to), None);
                place += 1;
                moves += 1;
                if meetings[place] || !meetings[best] {
                    best = place;
                }
            }
            // Back to the best place.
            for _ in 0..moves - (best - start) {
                place -= 1;
                let to = self.kept[place].take();
                self.kept[place + length] = to;
            }
            at = at.max(best + length + 1);
        }
    }

    /// Puts what was added where a reader sees it, in the same way.
    fn settle_additions(&mut self, base: &Words, meetings: &[bool]) {
        for place in 0..self.added.len() {
            let Range { mut start, mut end } = self.added[place].clone();
            let is_kept = |copy: &Copy, at: usize| copy.kept.get(at).copied().flatten().is_some();
            // What was removed beside it was replaced by it: the two stay together.
            if start == end || (place > 0 && !is_kept(self, place - 1)) {
                continue;
            }
            let (mut at, mut best) = (place, (place, start..end));
            // The words added, taken one word further: the first of them must say what the base says there.
            while is_kept(self, at) && follows(base, at, self.words, start) && self.is_free(at + 1) {
                (at, start, end) = (at + 1, start + 1, end + 1);
                if meetings[at] || !meetings[best.0] {
                    best = (at, start..end);
                }
            }
            let (to, range) = best;
            if to == place || !(to..to + 1).all(|at| at == self.kept.len() || is_kept(self, at)) {
                continue;
            }
            let shift = range.end - range.start;
            for kept in self.kept[place..to].iter_mut().flatten() {
                *kept -= shift;
            }
            self.added[place] = 0..0;
            self.added[to] = range;
        }
    }

    /// Whether nothing was added at a place.
    fn is_free(&self, place: usize) -> bool {
        self.added.get(place).is_some_and(|range| range.start == range.end)
    }

    /// The tokens this copy has for a stretch of the base.
    pub fn across(&self, shared: &Shared) -> Vec<usize> {
        let Spot { start, end } = shared.spot;
        let mut found = Vec::new();
        for at in start..=end {
            if at > start || shared.from_before {
                found.extend(self.added[at].clone());
            }
            if at < end {
                found.extend(self.kept[at]);
            }
        }
        found
    }

    /// The stretches changed here. One that reaches over the end of a sentence is cut there, after the space. A word somebody had
    /// inserted, that was refused here, is a decision and not a change.
    pub fn spots(&self, base: &Words, meetings: &[bool]) -> Vec<Spot> {
        let is_deleted = |to: usize| self.words.tokens[to].change() == Some(Change::Deleted);
        let is_changed = |at: usize| base.tokens[at].change().is_none() && self.kept[at].is_none_or(is_deleted);
        // The space between two sentences goes with one of them, never alone: it would leave two words stuck together.
        let is_cut = |start: usize, at: usize| {
            meetings[at] && base.tokens[at - 1].is_space() && !base.tokens[start..at].iter().all(Token::is_space)
        };
        let mut spots = Vec::new();
        let mut start = 0;
        // One more than the words: what is added after the last.
        for (at, added) in self.added.iter().enumerate() {
            let goes_on = at < base.tokens.len() && is_changed(at);
            let adds = added.clone().any(|to| !is_deleted(to));
            if start < at && (!goes_on || adds || is_cut(start, at)) {
                spots.push(Spot { start, end: at });
                start = at;
            } else if start == at && adds {
                spots.push(Spot { start: at, end: at });
            }
            if !goes_on {
                start = at + 1;
            }
        }
        spots
    }

    /// Whether both changed a stretch in the same way.
    pub fn agrees(&self, own: Spot, other: &Copy, theirs: Spot) -> bool {
        let said = |copy: &'_ Copy, at: usize| {
            let tokens = copy.added[at].clone().map(|to| &copy.words.tokens[to]);
            tokens.map(|token| token.key.clone()).collect::<Vec<_>>()
        };
        own == theirs && said(self, own.end) == said(other, own.end)
    }

    /// Whether what is added at a place is whole sentences.
    fn adds_sentences(&self, at: usize) -> bool {
        self.words.are_sentences(self.added[at].clone())
    }
}

/// The stretches both changed: a change of each that overlap, or that stand in one sentence with a word or none
/// between them. `ours` and `theirs` come with the spots that are not agreed on.
pub(super) fn shared(
    base: &Words,
    meetings: &[bool],
    (ours, own): (&Copy, &[Spot]),
    (theirs, their): (&Copy, &[Spot]),
) -> Vec<Shared> {
    let touch = |a: Spot, b: Spot| {
        let is_one_place = a.start == a.end && a == b;
        if is_one_place {
            return !(meetings[a.start] && ours.adds_sentences(a.start) && theirs.adds_sentences(a.start));
        }
        if a.start < b.end && b.start < a.end {
            return true;
        }
        let between = a.end.min(b.end)..a.start.max(b.start);
        !meetings[between.start..=between.end].contains(&true) && base.count(between) <= 1
    };
    let mut found: Vec<Shared> = Vec::new();
    for a in own {
        for b in their.iter().filter(|b| touch(*a, **b)) {
            let spot = Spot { start: a.start.min(b.start), end: a.end.max(b.end) };
            let from_before = [a, b].iter().any(|one| one.start == one.end && one.start == spot.start);
            found.push(Shared { spot, from_before });
        }
    }
    joined(found, own.iter().chain(their))
}

/// Shared stretches grown over the changes that reach into them, until none overlaps another.
fn joined<'s>(mut found: Vec<Shared>, spots: impl Iterator<Item = &'s Spot> + Clone) -> Vec<Shared> {
    for shared in &mut found {
        // A change that reaches out of the stretch takes it further, where another may reach out in turn.
        while let Some(out) = spots.clone().find(|spot| {
            let inside = &mut shared.spot;
            spot.start < inside.end && inside.start < spot.end && (spot.start < inside.start || spot.end > inside.end)
        }) {
            shared.from_before &= shared.spot.start <= out.start;
            shared.spot = Spot { start: shared.spot.start.min(out.start), end: shared.spot.end.max(out.end) };
        }
    }
    found.sort_by_key(|shared| (shared.spot.start, shared.spot.end));
    let mut result: Vec<Shared> = Vec::new();
    for next in found {
        match result.last_mut() {
            // Two that meet share what was added where they do.
            Some(last) if next.spot.start < last.spot.end || (next.spot.start == last.spot.end && next.from_before) => {
                last.from_before |= next.from_before && next.spot.start == last.spot.start;
                last.spot.end = last.spot.end.max(next.spot.end);
            }
            _ => result.push(next),
        }
    }
    result
}
