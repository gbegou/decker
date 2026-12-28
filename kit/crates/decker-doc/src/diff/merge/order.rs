//! One order out of two: the blocks of a document, the rows and the columns of a table.
//!
//! Ours is the spine. Theirs is gone through from its start, and what they added is put after what it follows in
//! their copy. What they moved goes to its new place, with what we had added after it. What only we moved stays where
//! we put it.

/// One place of the merged sequence: the rank of what stands there in each copy that has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Slot {
    /// Its rank in the base.
    pub base: Option<usize>,
    /// Its rank in ours.
    pub ours: Option<usize>,
    /// Its rank in theirs.
    pub theirs: Option<usize>,
    /// Whether they moved it.
    pub moved: bool,
}

/// Three sequences, lined up.
pub(super) struct Sequences<'a> {
    /// For each element of the base, its rank in ours.
    pub in_ours: &'a [Option<usize>],
    /// For each element of the base, its rank in theirs.
    pub in_theirs: &'a [Option<usize>],
    /// How many elements ours has.
    pub ours: usize,
    /// How many elements theirs has.
    pub theirs: usize,
}

/// What the order depends on, beside the ranks.
pub(super) struct Rules<'a> {
    /// Whether an element we added and one they added at the same place are one.
    pub is_same: &'a dyn Fn(usize, usize) -> bool,
    /// Whether an element we added belongs to what stands before it, as seen by what they put there (an element of
    /// theirs, or none for something that moves away): a paragraph does, the title of a new section does not.
    pub belongs: &'a dyn Fn(usize, Option<usize>) -> bool,
}

/// The merged sequence.
pub(super) struct Ordered {
    /// Its places, in order. What they removed is there, and what we removed and they kept.
    pub slots: Vec<Slot>,
    /// What both moved, each to a place of their own (ranks in the base).
    pub clashes: Vec<usize>,
    /// Where each replaced the same elements by others: the first element of ours and of theirs.
    pub replaced: Vec<(usize, usize)>,
}

/// The places of the merged sequence as a chain: an element is moved by changing what its neighbors lead to.
struct Chain {
    /// The places. The first is no place: the chain starts and ends there.
    slots: Vec<Slot>,
    /// What comes after each.
    next: Vec<usize>,
    /// What comes before each.
    before: Vec<usize>,
}

impl Chain {
    /// The rank of the start of the chain.
    const START: usize = 0;

    /// An empty chain.
    fn new() -> Chain {
        Chain { slots: vec![Slot::default()], next: vec![0], before: vec![0] }
    }

    /// Links a place after another.
    fn link(&mut self, after: usize, place: usize) {
        let next = self.next[after];
        (self.next[after], self.before[place]) = (place, after);
        (self.next[place], self.before[next]) = (next, place);
    }

    /// Adds a place after another, and gives its rank.
    fn add(&mut self, after: usize, slot: Slot) -> usize {
        self.slots.push(slot);
        self.next.push(0);
        self.before.push(0);
        self.link(after, self.slots.len() - 1);
        self.slots.len() - 1
    }

    /// Takes a place out of the chain.
    fn take(&mut self, place: usize) {
        let (before, next) = (self.before[place], self.next[place]);
        (self.next[before], self.before[next]) = (next, before);
    }

    /// The element only we have that comes after a place, with its rank in ours.
    fn addition_after(&self, place: usize) -> Option<(usize, usize)> {
        let next = self.next[place];
        let slot = &self.slots[next];
        slot.ours
            .filter(|_| next != Chain::START && slot.base.is_none() && slot.theirs.is_none())
            .map(|own| (next, own))
    }

    /// The places in order.
    fn in_order(&self) -> Vec<Slot> {
        let mut slots = Vec::with_capacity(self.slots.len());
        let mut at = self.next[Chain::START];
        while at != Chain::START {
            slots.push(self.slots[at]);
            at = self.next[at];
        }
        slots
    }
}

/// Where the walk through theirs is in the chain.
struct Cursor {
    /// The place what they added next goes after.
    last: usize,
    /// The last one that we did not move: what they move goes after that.
    steady: usize,
    /// What we added after the last element both have, less what they added too; `None` until it is asked for.
    additions: Option<Vec<(usize, usize)>>,
}

impl Cursor {
    /// Goes to something put after the last place.
    fn follow(&mut self, place: usize) {
        if self.steady == self.last {
            self.steady = place;
        }
        self.last = place;
    }
}

/// Merges the order of two copies.
pub(super) fn merged(sequences: &Sequences, rules: &Rules) -> Ordered {
    let Sequences { in_ours, in_theirs, ours, theirs } = *sequences;
    let (from_ours, from_theirs) = (back(in_ours, ours), back(in_theirs, theirs));
    let (moved_here, moved_there) = (moved(&from_ours, in_ours.len()), moved(&from_theirs, in_theirs.len()));
    let (own_before, their_before) = (befores(&from_ours, in_ours.len()), befores(&from_theirs, in_theirs.len()));
    let mut chain = Chain::new();
    // The place of each element of ours.
    let places: Vec<usize> = (0..ours)
        .map(|own| {
            let base = from_ours[own];
            let slot = Slot { base, ours: Some(own), theirs: base.and_then(|at| in_theirs[at]), moved: false };
            chain.add(chain.before[Chain::START], slot)
        })
        .collect();
    let (mut clashes, mut replaced) = (Vec::new(), Vec::new());
    let mut cursor = Cursor { last: Chain::START, steady: Chain::START, additions: None };
    for (their, base) in from_theirs.iter().enumerate() {
        let Some(base) = *base else {
            let old = chain.slots[cursor.last].base.map_or(0, |at| at + 1);
            let both_removed = in_ours.get(old).is_some_and(Option::is_none) && in_theirs[old].is_none();
            let (after, own) = past_additions(&chain, cursor.last, their, rules);
            let additions = cursor.additions.get_or_insert_with(|| own.clone());
            if let Some(same) = additions.iter().position(|(_, own)| (rules.is_same)(*own, their)) {
                let (place, _) = additions.remove(same);
                chain.slots[place].theirs = Some(their);
                cursor.follow(place);
                continue;
            }
            if let (true, Some((_, own))) = (both_removed, own.first()) {
                replaced.push((*own, their));
            }
            cursor.follow(chain.add(after, Slot { theirs: Some(their), ..Slot::default() }));
            continue;
        };
        let Some(own) = in_ours[base] else {
            // We removed it. It keeps its place, for the caller to say whether it comes back.
            let slot = Slot { base: Some(base), theirs: Some(their), ..Slot::default() };
            let after = past_additions(&chain, cursor.last, their, rules).0;
            cursor.follow(chain.add(after, slot));
            continue;
        };
        let place = places[own];
        if moved_there[base] && moved_here[base] && own_before[base] != their_before[base] {
            clashes.push(base);
        }
        if moved_there[base] && !moved_here[base] && cursor.steady != place {
            relocate(&mut chain, place, cursor.steady, their, rules);
        }
        cursor.last = place;
        cursor.additions = None;
        if !moved_here[base] {
            cursor.steady = place;
        }
    }
    Ordered { slots: chain.in_order(), clashes, replaced }
}

/// Moves an element of ours after another, with what we added after it.
fn relocate(chain: &mut Chain, place: usize, cursor: usize, their: usize, rules: &Rules) {
    let mut company = vec![place];
    while let Some((next, own)) = chain.addition_after(company[company.len() - 1]) {
        if !(rules.belongs)(own, None) || next == cursor {
            break;
        }
        company.push(next);
    }
    let stood_after = chain.before[place];
    company.iter().for_each(|one| chain.take(*one));
    let mut after = past_additions(chain, cursor, their, rules).0;
    for one in company {
        chain.link(after, one);
        after = one;
    }
    chain.slots[place].moved = chain.before[place] != stood_after;
}

/// Where an element of theirs that follows `cursor` goes: after what we added there. With it, what we added.
fn past_additions(chain: &Chain, cursor: usize, their: usize, rules: &Rules) -> (usize, Vec<(usize, usize)>) {
    let (mut after, mut passed) = (cursor, Vec::new());
    while let Some((next, own)) = chain.addition_after(after) {
        if !(rules.belongs)(own, Some(their)) {
            break;
        }
        passed.push((next, own));
        after = next;
    }
    (after, passed)
}

/// For each element of a copy, its rank in the base.
fn back(from_base: &[Option<usize>], count: usize) -> Vec<Option<usize>> {
    let mut ranks = vec![None; count];
    for (base, own) in from_base.iter().enumerate() {
        if let Some(own) = own {
            ranks[*own] = Some(base);
        }
    }
    ranks
}

/// For each element of the base a copy has, the one of the base that comes before it there.
fn befores(from_copy: &[Option<usize>], base: usize) -> Vec<Option<usize>> {
    let mut before = vec![None; base];
    let mut last = None;
    for at in from_copy.iter().flatten() {
        before[*at] = last;
        last = Some(*at);
    }
    before
}

/// Which elements of the base a copy moved: the fewest that must move to go from one order to the other. The rest is
/// the longest sequence that stands in the same order in both.
fn moved(from_copy: &[Option<usize>], base: usize) -> Vec<bool> {
    let ranks: Vec<usize> = from_copy.iter().flatten().copied().collect();
    // `ends[n]` is where the sequence of n + 1 elements that ends the lowest ends; `before` leads back from there.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; ranks.len()];
    for (at, rank) in ranks.iter().enumerate() {
        let length = ends.partition_point(|end| ranks[*end] < *rank);
        before[at] = length.checked_sub(1).map(|last| ends[last]);
        if length == ends.len() {
            ends.push(at);
        } else {
            ends[length] = at;
        }
    }
    let mut moved = vec![true; base];
    let mut at = ends.last().copied();
    while let Some(one) = at {
        moved[ranks[one]] = false;
        at = before[one];
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order of two copies of a word merged, letter by letter. A letter only one has is an addition; one that is
    /// the same in both copies and not in the base is one addition.
    fn order(base: &str, ours: &str, theirs: &str) -> String {
        let find = |copy: &str| base.chars().map(|one| copy.chars().position(|other| other == one)).collect::<Vec<_>>();
        let (own, their): (Vec<char>, Vec<char>) = (ours.chars().collect(), theirs.chars().collect());
        let sequences =
            Sequences { in_ours: &find(ours), in_theirs: &find(theirs), ours: own.len(), theirs: their.len() };
        let rules = Rules { is_same: &|a, b| own[a] == their[b], belongs: &|a, _| !own[a].is_uppercase() };
        let slots = merged(&sequences, &rules).slots.into_iter();
        slots.filter_map(|slot| slot.ours.map(|at| own[at]).or(slot.theirs.map(|at| their[at]))).collect()
    }

    #[test]
    fn additions_of_both_are_there_ours_first() {
        assert_eq!(order("abc", "abxc", "abyc"), "abxyc");
        assert_eq!(order("abc", "xabc", "abcy"), "xabcy");
        assert_eq!(order("abc", "abxc", "abxyc"), "abxyc", "what both added is there once");
        assert_eq!(order("", "xy", "zy"), "xyz");
        assert_eq!(order("ab", "abX", "aby"), "abyX", "their paragraph stays out of our new section");
    }

    #[test]
    fn what_they_moved_takes_what_we_added_to_it() {
        assert_eq!(order("abcd", "abcd", "acdb"), "acdb");
        assert_eq!(order("abcd", "abxcd", "acdb"), "acdbx");
        assert_eq!(order("abcd", "acdb", "abycd"), "acdby", "ours moved, and their addition follows");
        assert_eq!(order("abcd", "bacd", "abdc"), "badc");
    }
}
