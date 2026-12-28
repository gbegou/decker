//! Who made each change between two versions.
//!
//! A comparison says what differs, not who did it. The versions between the two say it, word by word, as `git blame`
//! does line by line: a word that is in a version and in none of those it was made from was written by who saved it;
//! a word of the first version was removed by who saved the first one without it.
//!
//! A document is taken as its words, block by block. To follow a word from a version to the next, the blocks are lined
//! up first and the words of each pair after: a whole thesis is too long for a table of its words.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use decker_text::{Change, Inline, InlineKind, Revision, Text};

use super::align::{align, Step};
use super::compare::VersionState;
use super::shape;
use super::words::{tokens, Token};
use crate::block::{Block, BlockKind, Part};
use crate::document::Document;
use crate::edit::Stamp;

/// The author of a change that is not signed yet. No person has a name like it: the file cannot hold it.
pub(super) const NOBODY: &str = "\u{0}";

/// How much of their words two blocks must share to be taken as one that was edited.
const ALIKE: f64 = 0.4;

/// A word of a version.
#[derive(Clone)]
struct Word {
    /// What it is.
    key: String,
    /// The version it was written in; `None` when it is older than all of them.
    by: Option<usize>,
    /// Its rank among the words of the first version, when it comes from there.
    origin: Option<usize>,
}

/// The words of a document, block by block.
type Words = Vec<Vec<Word>>;

/// What the words of a document are, one list for each block. The title and the abstract come first. A block without
/// text (a formula, a picture) is one word.
fn words_of(document: &Document, keeps: impl Fn(Option<&Revision>) -> bool) -> Vec<Vec<String>> {
    let of_text = |text: &Text| {
        let is_kept = marks(text).into_iter().map(|mark| keeps(mark.as_ref())).collect::<Vec<_>>();
        let words = cut(text).into_iter().filter(|word| is_kept.get(word.range.start).copied().unwrap_or(true));
        words.map(|word| word.key).collect::<Vec<_>>()
    };
    let mut all = vec![of_text(&document.meta.title), of_text(&document.meta.summary)];
    for block in document.blocks().iter().filter(|block| keeps(block.attrs.revision.as_ref())) {
        let mut words = Vec::new();
        for part in block.kind.parts() {
            words.extend(block.kind.text(&part).map(of_text).unwrap_or_default());
        }
        if words.is_empty() || !is_of_text(&block.kind) {
            words.push(format!("{:?}", shape(&block.kind)));
        }
        all.push(words);
    }
    all
}

/// Whether a block is its words: what else it has (the level of a title) is not worth a word.
fn is_of_text(kind: &BlockKind) -> bool {
    kind.text(&Part::Body).is_some() || matches!(kind, BlockKind::Table(_))
}

/// The words of a text. One ends where the mark of a change does: of `coldwarm`, `cold` may be struck.
fn cut(text: &Text) -> Vec<Token> {
    let (mut words, mut start) = (Vec::new(), 0);
    for run in marks(text).chunk_by(|one, other| one == other) {
        let piece = text.slice(start..start + run.len()).unwrap_or_default();
        words.extend(
            tokens(&piece)
                .into_iter()
                .map(|word| Token { range: word.range.start + start..word.range.end + start, ..word }),
        );
        start += run.len();
    }
    words
}

/// The mark of each character of a text.
fn marks(text: &Text) -> Vec<Option<Revision>> {
    text.inlines().iter().flat_map(|inline| std::iter::repeat_n(inline.revision.clone(), inline.len())).collect()
}

/// The words two versions share, as pairs of ranks in each.
fn shared<A: AsRef<str>, B: AsRef<str>>(old: &[Vec<A>], new: &[Vec<B>]) -> Vec<(usize, usize)> {
    let starts = |lengths: &mut dyn Iterator<Item = usize>| {
        let mut at = 0;
        lengths
            .map(|length| {
                let start = at;
                at += length;
                start
            })
            .collect::<Vec<usize>>()
    };
    let (old_at, new_at) = (starts(&mut old.iter().map(Vec::len)), starts(&mut new.iter().map(Vec::len)));
    let mut pairs = Vec::new();
    let mut pair = |a: usize, b: usize| {
        for step in align(&old[a], &new[b], |one, other| one.as_ref() == other.as_ref()) {
            if let Step::Same(x, y) = step {
                pairs.push((old_at[a] + x, new_at[b] + y));
            }
        }
    };
    let is_same = |a: &Vec<A>, b: &Vec<B>| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.as_ref() == b.as_ref());
    let (mut gone, mut come): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut steps = align(old, new, is_same);
    // So that what differs at the end is looked at too.
    steps.push(Step::Same(old.len(), new.len()));
    for step in steps {
        match step {
            Step::Removed(a) => gone.push(a),
            Step::Added(b) => come.push(b),
            Step::Same(a, b) => {
                for edited in align(&gone, &come, |a, b| are_alike(&old[*a], &new[*b])) {
                    if let Step::Same(x, y) = edited {
                        pair(gone[x], come[y]);
                    }
                }
                (gone, come) = (Vec::new(), Vec::new());
                if a < old.len() {
                    pair(a, b);
                }
            }
        }
    }
    pairs
}

/// Whether two blocks have enough words in common, in any order, to be one that somebody edited.
fn are_alike<A: AsRef<str>, B: AsRef<str>>(one: &[A], other: &[B]) -> bool {
    let is_word = |key: &&str| key.chars().any(char::is_alphanumeric);
    let mut count: HashMap<&str, usize> = HashMap::new();
    let mut words = (0, 0);
    for key in one.iter().map(AsRef::as_ref).filter(is_word) {
        *count.entry(key).or_default() += 1;
        words.0 += 1;
    }
    let mut both = 0;
    for key in other.iter().map(AsRef::as_ref).filter(is_word) {
        words.1 += 1;
        if let Some(left) = count.get_mut(key).filter(|left| **left > 0) {
            *left -= 1;
            both += 1;
        }
    }
    // Counts are small: the conversion to a fraction loses nothing that matters.
    #[allow(clippy::cast_precision_loss)]
    let share = both as f64 / words.0.min(words.1).max(1) as f64;
    share >= ALIKE
}

impl AsRef<str> for Word {
    fn as_ref(&self) -> &str {
        &self.key
    }
}

/// Who wrote each word of the last version, and who removed each word of the first.
#[derive(Default)]
struct Blame {
    /// For each word of the last version, the version it was written in.
    written: Vec<Option<usize>>,
    /// The words of the first version that are gone, each with the version that lost it.
    removed: BTreeMap<usize, usize>,
}

/// Follows the words from version to version.
fn blame(versions: &[VersionState]) -> Blame {
    let mut all: Vec<Words> = Vec::new();
    let mut blame = Blame::default();
    for (at, version) in versions.iter().enumerate() {
        let is_first = at == 0;
        let by = (!version.parents.is_empty()).then_some(at);
        let mut rank = 0;
        let mut word = |key: String| {
            rank += 1;
            Word { key, by, origin: is_first.then_some(rank - 1) }
        };
        let blocks = words_of(&version.document, |_| true).into_iter();
        let mut words: Words = blocks.map(|block| block.into_iter().map(&mut word).collect()).collect();
        let mut known: BTreeSet<usize> = BTreeSet::new();
        let mut had: BTreeSet<usize> = BTreeSet::new();
        // A list of versions given out of order has parents that are not there yet: they say nothing.
        for parent in version.parents.iter().filter_map(|parent| all.get(*parent)) {
            let pairs = shared(parent, &words);
            let before: Vec<&Word> = parent.iter().flatten().collect();
            had.extend(before.iter().filter_map(|word| word.origin));
            let mut now: Vec<&mut Word> = words.iter_mut().flatten().collect();
            for (from, to) in pairs {
                if known.insert(to) {
                    now[to].by = before[from].by;
                }
                now[to].origin = now[to].origin.or(before[from].origin);
            }
        }
        let has: BTreeSet<usize> = words.iter().flatten().filter_map(|word| word.origin).collect();
        for gone in had.difference(&has) {
            blame.removed.entry(*gone).or_insert(at);
        }
        all.push(words);
    }
    blame.written = all.last().into_iter().flatten().flatten().map(|word| word.by).collect();
    blame
}

/// The mark of the version where something became what it is in the last one.
pub(super) fn who<T: PartialEq>(versions: &[VersionState], what: impl Fn(&Document) -> T) -> &Stamp {
    let values: Vec<T> = versions.iter().map(|version| what(&version.document)).collect();
    let is_news = |at: &usize| {
        let parents = &versions[*at].parents;
        !parents.is_empty() && parents.iter().all(|parent| values.get(*parent) != Some(&values[*at]))
    };
    let made = (0..versions.len()).rev().filter(is_news).find(|at| Some(&values[*at]) == values.last());
    &versions[made.unwrap_or(versions.len() - 1)].stamp
}

/// Signs the changes of a comparison of the first version with the last, whose changes are all of [`NOBODY`].
pub(super) fn sign(document: &mut Document, versions: &[VersionState]) {
    let Some(last) = versions.last() else { return };
    let mut of_version = versions.iter().filter(|version| !version.parents.is_empty());
    let signs = if of_version.all(|version| version.stamp.author == last.stamp.author) {
        // Nothing to look for. The last version is not older than any of the changes.
        Signs { last: &last.stamp, inserted: Vec::new(), deleted: Vec::new(), at: (0, 0) }
    } else {
        found(document, versions, &last.stamp)
    };
    signs.put(document);
}

/// The marks to put on the words of a comparison, in their order.
struct Signs<'a> {
    /// That of a word nothing is known of.
    last: &'a Stamp,
    /// Those of the words that are in the last version.
    inserted: Vec<&'a Stamp>,
    /// Those of the words that were in the first.
    deleted: Vec<&'a Stamp>,
    /// How many of each were met.
    at: (usize, usize),
}

/// Looks for who made the changes of a comparison.
fn found<'a>(document: &Document, versions: &'a [VersionState], last: &'a Stamp) -> Signs<'a> {
    let blame = blame(versions);
    // The comparison without what it strikes is the last version, without what it adds the first.
    let is_ours = |mark: Option<&Revision>, change| mark.is_some_and(|mark| is_unsigned(mark) && mark.change == change);
    let ends = [(versions.len() - 1, Change::Deleted), (0, Change::Inserted)].map(|(version, other)| {
        let compared = words_of(document, |mark| !is_ours(mark, other));
        let there = words_of(&versions[version].document, |_| true);
        let mut ranks = vec![None; compared.iter().map(Vec::len).sum()];
        for (there, here) in shared(&there, &compared) {
            ranks[here] = Some(there);
        }
        ranks
    });
    let [after, before] = ends;
    let stamp = |version: Option<usize>| version.map_or(last, |version| &versions[version].stamp);
    let written = |rank: Option<usize>| stamp(rank.and_then(|rank| blame.written.get(rank).copied().flatten()));
    let removed = |rank: Option<usize>| stamp(rank.and_then(|rank| blame.removed.get(&rank).copied()));
    Signs {
        last,
        inserted: after.into_iter().map(written).collect(),
        deleted: before.into_iter().map(removed).collect(),
        at: (0, 0),
    }
}

/// Whether nobody signed a change yet.
fn is_unsigned(mark: &Revision) -> bool {
    mark.author == NOBODY
}

impl<'a> Signs<'a> {
    /// The mark of the next word, which has this change. `sides` says whether it is a word of the last version, and
    /// of the first, should its change allow it.
    fn next(&mut self, mark: Option<&Revision>, sides: (bool, bool)) -> &'a Stamp {
        let change = mark.filter(|mark| is_unsigned(mark)).map(|mark| mark.change);
        let of = |is_there: bool, signs: &[&'a Stamp], at: &mut usize| {
            *at += usize::from(is_there);
            is_there.then(|| signs.get(*at - 1).copied()).flatten()
        };
        let written = of(sides.0 && change != Some(Change::Deleted), &self.inserted, &mut self.at.0);
        let removed = of(sides.1 && change != Some(Change::Inserted), &self.deleted, &mut self.at.1);
        if change == Some(Change::Deleted) { removed } else { written }.unwrap_or(self.last)
    }

    /// Signs all the changes of a comparison.
    fn put(mut self, document: &mut Document) {
        document.meta.title = self.text(&document.meta.title);
        document.meta.summary = self.text(&document.meta.summary);
        for block in document.blocks_mut() {
            self.block(block);
        }
    }

    /// Signs the changes of a block: its own mark is of who wrote its first word.
    fn block(&mut self, block: &mut Block) {
        let own = block.attrs.revision.clone().filter(is_unsigned);
        let (before, mut first) = (self.at, None);
        for part in block.kind.parts() {
            let Some(text) = block.kind.text_mut(&part) else { continue };
            if own.is_none() {
                *text = self.text(text);
                continue;
            }
            for _ in cut(text) {
                let stamp = self.next(own.as_ref(), (true, true));
                first = first.or(Some(stamp));
            }
            *text = settled(text, self.last);
        }
        // The word that stands for a block without any, as in `words_of`, on each side.
        let alone = !is_of_text(&block.kind);
        let stands = (alone || self.at.0 == before.0, alone || self.at.1 == before.1);
        if stands.0 || stands.1 {
            let stamp = self.next(own.as_ref(), stands);
            first = first.or(Some(stamp));
        }
        if let (Some(own), Some(stamp)) = (own, first) {
            block.attrs.revision =
                Some(Revision { change: own.change, author: stamp.author.clone(), date: stamp.date.clone() });
        }
    }

    /// Signs the changes of a text.
    fn text(&mut self, text: &Text) -> Text {
        let marks = marks(text);
        let words = cut(text);
        let mut signs: Vec<&Stamp> = words
            .iter()
            .map(|word| self.next(marks.get(word.range.start).and_then(Option::as_ref), (true, true)))
            .collect();
        if !marks.iter().flatten().any(is_unsigned) {
            return settled(text, self.last);
        }
        // A space goes with the word before it, or after it at the start of a change: it says nothing by itself.
        let mark = |at: usize| marks.get(words[at].range.start).and_then(Option::as_ref);
        for at in 1..words.len() {
            if !words[at].is_word() && mark(at) == mark(at - 1) {
                signs[at] = signs[at - 1];
            }
        }
        for at in (1..words.len()).rev() {
            let starts = at == 1 || mark(at - 2) != mark(at - 1);
            if !words[at - 1].is_word() && starts && mark(at) == mark(at - 1) {
                signs[at - 1] = signs[at];
            }
        }
        let mut signed = Text::new();
        for (word, stamp) in words.iter().zip(signs) {
            // The ranges come from the text itself, so the slices are always there.
            signed.append(settled(&text.slice(word.range.clone()).unwrap_or_default(), stamp));
        }
        signed
    }
}

/// A text whose changes that nobody signed, those of its notes too, are signed by one person.
fn settled(text: &Text, stamp: &Stamp) -> Text {
    let sign = |inline: &Inline| {
        let mut inline = inline.clone();
        if let Some(mark) = inline.revision.as_mut().filter(|mark| is_unsigned(mark)) {
            mark.author.clone_from(&stamp.author);
            mark.date.clone_from(&stamp.date);
        }
        if let InlineKind::Note(note) = &mut inline.kind {
            note.content = settled(&note.content, stamp);
        }
        inline
    };
    Text::from_inlines(text.inlines().iter().map(sign).collect())
}
