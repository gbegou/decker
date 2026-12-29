//! Which block of a copy is which block of the base, wherever it stands and whatever became of its words.
//!
//! What is certain is looked at first: blocks that did not change, then those that have the same label. Then come
//! those that are alike at the same place, then those that are alike elsewhere: somebody moved them. In the end, a
//! title or a formula wholly written again is still the one of its place, when nothing was added or removed there.

use std::collections::{BTreeMap, BTreeSet};

use decker_text::Text;

use crate::block::{Block, BlockKind, Part};
use crate::diff::{align, exact, words, Step, ALIKE};
use crate::figure::Figure;

/// The most pairs of blocks compared word by word, for what may have been moved: past it, a block both moved and
/// changed is taken for one removed and one added.
const MOST_PAIRS: usize = 20_000;

/// How alike two blocks must be to be the same one, moved. Higher than for blocks at the same place: two sections may
/// each say "The results are in the table below."
const ALIKE_ELSEWHERE: f64 = 0.7;

/// The pairs found so far.
struct Pairing<'a> {
    /// The blocks of the base.
    base: &'a [Block],
    /// The blocks of the copy.
    copy: &'a [Block],
    /// For each block of the base, the rank of its pair.
    of_base: Vec<Option<usize>>,
    /// Whether each block of the copy has its pair.
    taken: Vec<bool>,
    /// The pairs that stand in the same order on both sides: they cut the documents into stretches.
    fixed: Vec<(usize, usize)>,
}

/// For each block of the base, the rank of the same block in the copy.
pub(super) fn pairs(base: &[Block], copy: &[Block]) -> Vec<Option<usize>> {
    let (of_base, taken) = (vec![None; base.len()], vec![false; copy.len()]);
    let mut pairing = Pairing { base, copy, of_base, taken, fixed: Vec::new() };
    pairing.within(&exact);
    // A block whose removal is tracked, with its replacement beside it, is the one that holds the same.
    pairing.within(&|a, b| a.kind == b.kind && a.attrs.label == b.attrs.label);
    let same_label =
        |a: &Block, b: &Block| a.attrs.label.is_some() && a.attrs.label == b.attrs.label && same_kind(a, b);
    pairing.within(&same_label);
    pairing.elsewhere(&|block| block.attrs.label.clone().map(|label| (label, format!("{:?}", kind_of(block)))));
    pairing.elsewhere(&|block| says_something(block).then(|| (format!("{:?}", block.kind), String::new())));
    pairing.likely_within();
    pairing.moved_and_changed();
    pairing.by_place();
    pairing.of_base
}

/// Which variant of the enum a block is, whatever it holds.
fn kind_of(block: &Block) -> std::mem::Discriminant<BlockKind> {
    std::mem::discriminant(&block.kind)
}

/// Whether two blocks are of one kind.
fn same_kind(a: &Block, b: &Block) -> bool {
    kind_of(a) == kind_of(b)
}

/// Whether a block has words enough to be known somewhere else: a page break is like any other.
fn says_something(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Answer(_) | BlockKind::PageBreak | BlockKind::Listing(_) => false,
        kind => kind.text(&Part::Body).is_none_or(|text| !text.is_empty()),
    }
}

/// How alike two blocks at the same place are, from 0 to 1. More is taken for one block than in a comparison, since
/// what changed inside is merged: a table that gained a row, a figure whose picture was replaced.
fn likeness(a: &Block, b: &Block) -> f64 {
    if !same_kind(a, b) {
        return 0.0;
    }
    match (&a.kind, &b.kind) {
        (BlockKind::Table(_), BlockKind::Table(_)) => common(&cells(a), &cells(b)),
        (BlockKind::Figure(one), BlockKind::Figure(other)) => {
            let sources = |figure: &Figure| figure.pictures.iter().map(|one| one.source.clone()).collect::<Vec<_>>();
            let captions = if one.caption.is_empty() { 0.0 } else { words::likeness(&one.caption, &other.caption) };
            common(&sources(one), &sources(other)).max(captions)
        }
        (BlockKind::Code(one), BlockKind::Code(other)) => {
            let lines = |source: &str| source.lines().map(str::to_string).collect::<Vec<_>>();
            common(&lines(&one.source), &lines(&other.source))
        }
        _ => match (a.kind.text(&Part::Body), b.kind.text(&Part::Body)) {
            (Some(one), Some(other)) if share_a_sentence(one, other) => words::likely_one(one, other).max(ALIKE),
            (Some(one), Some(other)) => words::likely_one(one, other),
            _ => 0.0,
        },
    }
}

/// Whether two texts have a sentence in common, of two words at least.
fn share_a_sentence(one: &Text, other: &Text) -> bool {
    let sentences = |text: &Text| {
        let plain = text.to_plain();
        let sentences = plain.split_inclusive(['.', '!', '?']).map(|sentence| sentence.trim().to_string());
        sentences.filter(|sentence| sentence.contains(' ')).collect::<BTreeSet<_>>()
    };
    !sentences(one).is_disjoint(&sentences(other))
}

/// The texts of the cells of a table, those with nothing left out.
fn cells(block: &Block) -> Vec<String> {
    let BlockKind::Table(table) = &block.kind else { return Vec::new() };
    table.rows.iter().flatten().map(Text::to_plain).filter(|cell| !cell.is_empty()).collect()
}

/// How much two lists have in common, from 0 to 1, in whatever order.
pub(super) fn common(one: &[String], other: &[String]) -> f64 {
    let total = one.len() + other.len();
    if total == 0 {
        return 1.0;
    }
    let mut left: BTreeMap<&String, usize> = BTreeMap::new();
    one.iter().for_each(|value| *left.entry(value).or_default() += 1);
    let mut same = 0;
    for value in other {
        if let Some(count) = left.get_mut(value).filter(|count| **count > 0) {
            *count -= 1;
            same += 1;
        }
    }
    // Counts are small: the conversion to a fraction loses nothing that matters.
    #[allow(clippy::cast_precision_loss)]
    let share = (2 * same) as f64 / total as f64;
    share
}

impl Pairing<'_> {
    /// Notes that two blocks are one.
    fn pair(&mut self, base: usize, copy: usize) {
        self.of_base[base] = Some(copy);
        self.taken[copy] = true;
    }

    /// The blocks without a pair in each stretch between two pairs in order: their ranks in the base, and in the copy.
    fn stretches(&self) -> Vec<(Vec<usize>, Vec<usize>)> {
        let ends = self.fixed.iter().copied().chain([(self.base.len(), self.copy.len())]);
        let mut start = (0, 0);
        let mut stretches = Vec::new();
        for (base, copy) in ends {
            let left = (start.0..base).filter(|at| self.of_base[*at].is_none()).collect();
            stretches.push((left, (start.1..copy).filter(|at| !self.taken[*at]).collect()));
            start = (base + 1, copy + 1);
        }
        stretches
    }

    /// Pairs, inside each stretch and in order, the blocks `same` takes for one.
    fn within(&mut self, same: &dyn Fn(&Block, &Block) -> bool) {
        for (left, new) in self.stretches() {
            for step in align(&left, &new, |a, b| same(&self.base[*a], &self.copy[*b])) {
                if let Step::Same(a, b) = step {
                    self.pair(left[a], new[b]);
                    self.fixed.push((left[a], new[b]));
                }
            }
        }
        self.fixed.sort_unstable();
    }

    /// Pairs, inside each stretch, the blocks that are alike: the most alike first, and none that crosses another pair.
    fn likely_within(&mut self) {
        for (left, new) in self.stretches() {
            let mut likes: Vec<(f64, usize, usize)> = Vec::new();
            if left.len() * new.len() <= MOST_PAIRS {
                let all = left.iter().flat_map(|a| new.iter().map(move |b| (*a, *b)));
                likes.extend(all.map(|(a, b)| (likeness(&self.base[a], &self.copy[b]), a, b)));
            }
            likes.retain(|(like, ..)| *like >= ALIKE);
            likes.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut kept: Vec<(usize, usize)> = Vec::new();
            for (_, a, b) in likes {
                if kept.iter().all(|(one, other)| (a < *one && b < *other) || (a > *one && b > *other)) {
                    self.pair(a, b);
                    kept.push((a, b));
                }
            }
            self.fixed.extend(kept);
        }
        self.fixed.sort_unstable();
    }

    /// Pairs the blocks left that have the same key, when only one of each side has it.
    fn elsewhere(&mut self, key: &dyn Fn(&Block) -> Option<(String, String)>) {
        /// The ranks of the blocks that have a key, in the base and in the copy.
        type Found = BTreeMap<(String, String), (Vec<usize>, Vec<usize>)>;
        let mut found: Found = BTreeMap::new();
        for at in (0..self.base.len()).filter(|at| self.of_base[*at].is_none()) {
            key(&self.base[at]).into_iter().for_each(|key| found.entry(key).or_default().0.push(at));
        }
        for at in (0..self.copy.len()).filter(|at| !self.taken[*at]) {
            key(&self.copy[at]).into_iter().for_each(|key| found.entry(key).or_default().1.push(at));
        }
        for (base, copy) in found.into_values() {
            if let ([base], [copy]) = (base.as_slice(), copy.as_slice()) {
                self.pair(*base, *copy);
            }
        }
    }

    /// Pairs the texts left that share most of their words, the most alike first.
    fn moved_and_changed(&mut self) {
        /// A text shorter than this, in characters, is not known by its words.
        const SHORTEST: usize = 20;
        let is_text = |block: &Block| block.kind.text(&Part::Body).is_some_and(|text| text.len() >= SHORTEST);
        let left: Vec<usize> =
            (0..self.base.len()).filter(|at| self.of_base[*at].is_none() && is_text(&self.base[*at])).collect();
        let new: Vec<usize> = (0..self.copy.len()).filter(|at| !self.taken[*at] && is_text(&self.copy[*at])).collect();
        if left.len() * new.len() > MOST_PAIRS {
            return;
        }
        let mut likes: Vec<(f64, usize, usize)> = Vec::new();
        for a in &left {
            for b in new.iter().filter(|b| same_kind(&self.base[*a], &self.copy[**b])) {
                let texts = (self.base[*a].kind.text(&Part::Body), self.copy[*b].kind.text(&Part::Body));
                if let (Some(one), Some(other)) = texts {
                    likes.push((words::likeness(one, other), *a, *b));
                }
            }
        }
        likes.retain(|(like, ..)| *like >= ALIKE_ELSEWHERE);
        likes.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, a, b) in likes {
            if self.of_base[a].is_none() && !self.taken[b] {
                self.pair(a, b);
            }
        }
    }

    /// Pairs in order the titles left in a stretch, when there are as many on both sides; so the formulas, the
    /// figures and the others that have few words to be known by.
    fn by_place(&mut self) {
        for (left, new) in self.stretches() {
            let known = |kind: &BlockKind| {
                !matches!(
                    kind,
                    BlockKind::Paragraph(_) | BlockKind::ListItem(_) | BlockKind::Quote(_) | BlockKind::PageBreak
                )
            };
            let mut done: Vec<std::mem::Discriminant<BlockKind>> = Vec::new();
            for at in left.iter().filter(|at| known(&self.base[**at].kind)) {
                let kind = kind_of(&self.base[*at]);
                if done.contains(&kind) {
                    continue;
                }
                done.push(kind);
                let of_base: Vec<usize> = left.iter().copied().filter(|at| kind_of(&self.base[*at]) == kind).collect();
                let of_copy: Vec<usize> = new.iter().copied().filter(|at| kind_of(&self.copy[*at]) == kind).collect();
                if of_base.len() == of_copy.len() && of_base.iter().zip(&of_copy).all(|(a, b)| self.fits(*a, *b)) {
                    of_base.into_iter().zip(of_copy).for_each(|(a, b)| self.pair(a, b));
                }
            }
        }
    }

    /// Whether a block written again may be another one of the same place: a title must be of the same level.
    fn fits(&self, base: usize, copy: usize) -> bool {
        match (&self.base[base].kind, &self.copy[copy].kind) {
            (BlockKind::Heading(one), BlockKind::Heading(other)) => one.level == other.level,
            _ => true,
        }
    }
}
