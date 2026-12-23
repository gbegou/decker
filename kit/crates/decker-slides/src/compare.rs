//! What changed between two states of a presentation, slide by slide.
//!
//! The slides of a file have no lasting identity: the ids are given when it is read. So the
//! slides of the two states are put side by side by what is on them. The pairs are chosen as
//! `diff` chooses its lines, in the order of the slides, so that what is alike most is paired; a
//! slide alike enough is the same slide, changed. What is left on both sides is then looked at
//! once more, out of order: a slide that is on both was moved.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::element::Element;
use crate::reuse::Brought;
use crate::slide::Slide;

/// How alike two slides are at least, out of [`SAME`], to be two states of one slide.
const ALIKE: u32 = 500;
/// How alike two equal slides are.
const SAME: u32 = 1000;
/// How alike two slides with the same title are at least: the title is what a person knows a
/// slide by.
const SAME_TITLE: u32 = 600;

/// The ranks of a slide before and after, from 0: `None` where it is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlidePair {
    /// Its rank before; `None` for a slide that was added.
    pub before: Option<usize>,
    /// Its rank after; `None` for a slide that was removed.
    pub after: Option<usize>,
    /// Something on it changed.
    pub changed: bool,
    /// What the speaker means to say with it changed.
    pub notes: bool,
    /// It is not where it was among the others.
    pub moved: bool,
}

/// What is compared of a slide.
struct Said {
    /// All that it holds but its notes, without the ids.
    content: Value,
    /// Its notes.
    notes: Value,
    /// Its title.
    title: String,
    /// How many times each word is in it: those of its texts and its notes, of its formulas
    /// and Typst markup, and the names of its files.
    words: BTreeMap<String, u32>,
    /// How many words that is.
    count: u32,
}

impl Said {
    /// Reads a slide.
    fn of(slide: &Slide) -> Said {
        let mut content = serde_json::to_value(slide).unwrap_or_default();
        without_ids(&mut content);
        let notes = content.get_mut("notes").map(Value::take).unwrap_or_default();
        let mut words = BTreeMap::new();
        let mut count = |text: &str| {
            for word in text.split_whitespace() {
                *words.entry(word.to_string()).or_default() += 1;
            }
        };
        count(&slide.notes.to_plain());
        texts(&slide.elements, &mut count);
        let needs = Brought { slides: vec![slide.clone()], ..Brought::default() }.needs();
        needs.files.iter().chain(&needs.sources).for_each(|text| count(text));
        Said { content, notes, title: slide.title(), count: words.values().sum(), words }
    }

    /// Whether two slides are the same in all.
    fn same(&self, other: &Said) -> bool {
        self.content == other.content && self.notes == other.notes
    }

    /// The pair these slides make.
    fn pair(&self, rank: usize, other: &Said, after: usize) -> SlidePair {
        let (changed, notes) = (self.content != other.content, self.notes != other.notes);
        SlidePair { before: Some(rank), after: Some(after), changed, notes, moved: false }
    }

    /// How alike two slides are, from 0 to [`SAME`]: the share of the words they have in common.
    fn alike(&self, other: &Said) -> u32 {
        if self.same(other) {
            return SAME;
        }
        let common: u32 =
            self.words.iter().map(|(word, count)| (*count).min(*other.words.get(word).unwrap_or(&0))).sum();
        if self.count + other.count == 0 {
            // Nothing is said on either (a line, a background): one is the other, changed.
            return ALIKE;
        }
        // Equal slides alone have all of it: two slides of the same words are laid out otherwise.
        let share = (2 * common * SAME).checked_div(self.count + other.count).unwrap_or(0).min(SAME - 1);
        if !self.title.is_empty() && self.title == other.title {
            share.max(SAME_TITLE)
        } else {
            share
        }
    }
}

/// Gives the texts of elements, and of those in groups, to `take`.
fn texts(elements: &[Element], take: &mut impl FnMut(&str)) {
    for element in elements {
        for part in element.kind.parts() {
            if let Some(text) = element.kind.text(&part) {
                take(&text.to_plain());
            }
        }
        texts(element.kind.children(), take);
    }
}

/// Takes the ids out of what was made of slides, layouts or themes, to compare what they hold:
/// two readings of one file give other ids.
pub fn without_ids(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.remove("id");
            fields.values_mut().for_each(without_ids);
        }
        Value::Array(list) => list.iter_mut().for_each(without_ids),
        _ => {}
    }
}

/// Puts the slides of two states of a presentation side by side: every slide of both, in the
/// order they are after, those removed where they were.
///
/// ```
/// use decker_slides::{compare_slides, format};
///
/// let state = |names: &[&str]| {
///     let slides: Vec<String> = names.iter().map(|name| format!("[[slides]]\nname = \"{name}\"\n")).collect();
///     format::read(&slides.join("\n"), &Default::default())
/// };
/// let pairs = compare_slides(state(&["Tide", "Sea"])?.slides(), state(&["Tide", "Basin", "Sea"])?.slides());
/// assert_eq!(pairs.iter().map(|pair| pair.before).collect::<Vec<_>>(), [Some(0), None, Some(1)]);
/// # Ok::<(), decker_slides::format::FormatError>(())
/// ```
pub fn compare_slides(before: &[Slide], after: &[Slide]) -> Vec<SlidePair> {
    let (before, after): (Vec<Said>, Vec<Said>) =
        (before.iter().map(Said::of).collect(), after.iter().map(Said::of).collect());
    let mut pairs = side_by_side(&before, &after);
    moved(&mut pairs, &before, &after);
    pairs
}

/// The pairs in the order of the slides, chosen so that they are alike as much as can be. Pairs
/// that are not [`ALIKE`] are not made.
fn side_by_side(before: &[Said], after: &[Said]) -> Vec<SlidePair> {
    // The ends that are the same need no search: in most comparisons that is nearly all.
    let same = |(one, other): &(&Said, &Said)| one.same(other);
    let start = before.iter().zip(after).take_while(same).count();
    let (rest_before, rest_after) = (&before[start..], &after[start..]);
    let end = rest_before.iter().rev().zip(rest_after.iter().rev()).take_while(same).count();
    let (rows, columns) = (rest_before.len() - end, rest_after.len() - end);

    let alike: Vec<Vec<u32>> = rest_before[..rows]
        .iter()
        .map(|one| rest_after[..columns].iter().map(|other| one.alike(other)).collect())
        .collect();
    // `best[row][column]` is how alike the pairs among the slides from there on can be at most.
    let mut best = vec![vec![0u32; columns + 1]; rows + 1];
    let paired = |best: &[Vec<u32>], row: usize, column: usize| {
        let alike = alike[row][column];
        (alike >= ALIKE).then(|| alike + best[row + 1][column + 1])
    };
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            let without = best[row + 1][column].max(best[row][column + 1]);
            best[row][column] = paired(&best, row, column).map_or(without, |with| with.max(without));
        }
    }

    let pair = |rank: usize, other: usize| before[rank].pair(rank, &after[other], other);
    let alone = |before, after| SlidePair { before, after, changed: false, notes: false, moved: false };
    let mut pairs: Vec<SlidePair> = (0..start).map(|rank| pair(rank, rank)).collect();
    let (mut row, mut column) = (0, 0);
    while row < rows || column < columns {
        if row < rows && column < columns && paired(&best, row, column) == Some(best[row][column]) {
            pairs.push(pair(start + row, start + column));
            (row, column) = (row + 1, column + 1);
        } else if row < rows && (column == columns || best[row + 1][column] >= best[row][column + 1]) {
            pairs.push(alone(Some(start + row), None));
            row += 1;
        } else {
            pairs.push(alone(None, Some(start + column)));
            column += 1;
        }
    }
    pairs.extend((0..end).map(|rank| pair(start + rows + rank, start + columns + rank)));
    pairs
}

/// Makes one slide moved of a slide removed and one added that are alike, those alike most
/// first.
fn moved(pairs: &mut Vec<SlidePair>, before: &[Said], after: &[Said]) {
    let removed = pairs.iter().filter(|pair| pair.after.is_none()).filter_map(|pair| pair.before);
    let added: Vec<usize> = pairs.iter().filter(|pair| pair.before.is_none()).filter_map(|pair| pair.after).collect();
    let mut found: Vec<(u32, usize, usize)> = removed
        .flat_map(|from| added.iter().map(move |to| (from, *to)))
        .map(|(from, to)| (before[from].alike(&after[to]), from, to))
        .filter(|(alike, ..)| *alike >= ALIKE)
        .collect();
    found.sort_by_key(|(alike, from, to)| (std::cmp::Reverse(*alike), *from, *to));
    for (_, from, to) in found {
        let gone = pairs.iter().position(|pair| pair.before == Some(from) && pair.after.is_none());
        let came = pairs.iter().position(|pair| pair.after == Some(to) && pair.before.is_none());
        if let (Some(gone), Some(came)) = (gone, came) {
            pairs[came] = SlidePair { moved: true, ..before[from].pair(from, &after[to], to) };
            pairs.remove(gone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slides with a title and a line each, written as `title: line`.
    fn slides(said: &[&str]) -> Vec<Slide> {
        let slide = |said: &&str| {
            let (title, line) = said.split_once(": ").unwrap_or((said, ""));
            format!(
                "[[slides]]\n[[slides.elements]]\ntype = \"text\"\nrect = [0, 0, 90, 30]\nplaceholder = \"title\"\n\
                 [[slides.elements.paragraphs]]\ntext = \"{title}\"\n\
                 [[slides.elements]]\ntype = \"text\"\nrect = [0, 40, 90, 30]\n\
                 [[slides.elements.paragraphs]]\ntext = \"{line}\"\n"
            )
        };
        let text = said.iter().map(slide).collect::<Vec<_>>().join("\n");
        crate::format::read(&text, &std::collections::BTreeSet::new()).expect("slides").slides().to_vec()
    }

    /// The pairs, each as `before>after` with `*` for a change and `~` for a move; those that
    /// are the same are left out.
    fn told(before: &[&str], after: &[&str]) -> Vec<String> {
        let rank = |rank: Option<usize>| rank.map_or("-".to_string(), |rank| rank.to_string());
        compare_slides(&slides(before), &slides(after))
            .into_iter()
            .filter(|pair| pair.changed || pair.moved || pair.before.is_none() || pair.after.is_none())
            .map(|pair| {
                let marks = format!("{}{}", if pair.changed { "*" } else { "" }, if pair.moved { "~" } else { "" });
                format!("{}>{}{marks}", rank(pair.before), rank(pair.after))
            })
            .collect()
    }

    #[test]
    fn slides_added_removed_and_changed_are_told_apart() {
        let talk = ["Tide: it rises twice a day", "Basin: it is deep and cold", "Sea: it is wide and salt"];
        assert!(told(&talk, &talk).is_empty());
        assert_eq!(told(&talk, &[talk[0], "Moon: what pulls all this water", talk[1], talk[2]]), ["->1"]);
        assert_eq!(told(&talk, &[talk[0], talk[2]]), ["1>-"]);
        assert_eq!(
            told(&talk, &[talk[0], "Basin: measured last summer by boat", talk[2]]),
            ["1>1*"],
            "the title stays"
        );
        let renamed = "Deep basin: it is deep and cold";
        assert_eq!(told(&talk, &[talk[0], renamed, talk[2]]), ["1>1*"], "the words stay");
    }

    #[test]
    fn a_slide_put_elsewhere_is_moved_and_not_two_changes() {
        let talk = ["Tide: it rises twice a day", "Basin: it is deep and cold", "Sea: it is wide and salt"];
        assert_eq!(told(&talk, &[talk[1], talk[2], talk[0]]), ["0>2~"]);
        assert_eq!(told(&talk, &[talk[1], talk[2], "Tide: it rises twice a day here"]), ["0>2*~"]);
    }

    #[test]
    fn notes_that_change_are_told_apart_from_the_slide() {
        let before = slides(&["Tide: it rises", "Sea: it is wide"]);
        let mut after = before.clone();
        after[1].notes = decker_text::Text::plain("Show the photograph.");
        let told: Vec<_> = compare_slides(&before, &after).iter().map(|pair| (pair.changed, pair.notes)).collect();
        assert_eq!(told, [(false, false), (false, true)]);
    }

    #[test]
    fn a_state_without_slides_is_compared_too() {
        assert_eq!(told(&[], &["Tide: one"]), ["->0"]);
        assert_eq!(told(&["Tide: one"], &[]), ["0>-"]);
    }
}
