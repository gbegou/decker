//! Lining up two sequences: which elements are the same in both, which were removed,
//! which were added.
//!
//! This is the classic "longest common subsequence": among all the ways to match elements
//! of the old sequence with equal elements of the new one, in order, the one that matches
//! the most. It is used twice, for the blocks of two documents and for the words of two
//! texts.

/// One step of the way from an old sequence to a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The element at this rank of the old sequence is the same as the one at this rank of
    /// the new.
    Same(usize, usize),
    /// The element at this rank of the old sequence is not in the new.
    Removed(usize),
    /// The element at this rank of the new sequence was not in the old.
    Added(usize),
}

/// The most cells the table of [`align`] may have. Past it, the sequences are taken as
/// wholly different rather than using too much memory; it is far above any paragraph and
/// any ordinary document (2000 changed blocks against 2000).
const MOST_CELLS: usize = 4_000_000;

/// Lines up `old` and `new`: the steps, in order, that lead from one to the other. `same`
/// tells whether an element of the old sequence and one of the new are the same.
///
/// `<T, U>` makes the function work for any two types of elements: it is "generic".
pub(crate) fn align<T, U>(old: &[T], new: &[U], same: impl Fn(&T, &U) -> bool) -> Vec<Step> {
    align_by_worth(old, new, same, |_| 1)
}

/// The same, where some elements are worth more than others: a word found again says more than a space.
pub(super) fn align_by_worth<T, U>(
    old: &[T],
    new: &[U],
    same: impl Fn(&T, &U) -> bool,
    worth: impl Fn(&T) -> u32,
) -> Vec<Step> {
    // What both start with and end with is the same: only the middle needs the table.
    let shortest = old.len().min(new.len());
    let start = (0..shortest).take_while(|at| same(&old[*at], &new[*at])).count();
    let end = (0..shortest - start).take_while(|at| same(&old[old.len() - 1 - at], &new[new.len() - 1 - at])).count();
    let (old_middle, new_middle) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    let mut steps: Vec<Step> = (0..start).map(|at| Step::Same(at, at)).collect();
    steps.extend(middle(old_middle, new_middle, &same, &worth).into_iter().map(|step| match step {
        Step::Same(a, b) => Step::Same(a + start, b + start),
        Step::Removed(a) => Step::Removed(a + start),
        Step::Added(b) => Step::Added(b + start),
    }));
    steps.extend((0..end).map(|at| Step::Same(old.len() - end + at, new.len() - end + at)));
    steps
}

/// Lines up two sequences with the table of the longest common subsequence.
fn middle<T, U>(old: &[T], new: &[U], same: &impl Fn(&T, &U) -> bool, worth: &impl Fn(&T) -> u32) -> Vec<Step> {
    let (rows, columns) = (old.len() + 1, new.len() + 1);
    if old.is_empty() || new.is_empty() || rows.saturating_mul(columns) > MOST_CELLS {
        return (0..old.len()).map(Step::Removed).chain((0..new.len()).map(Step::Added)).collect();
    }
    // `longest[a * columns + b]` is what the longest common subsequence of what follows rank `a` in `old` and
    // rank `b` in `new` is worth: its length, when each element is worth 1. It is filled from the end.
    let mut longest = vec![0u32; rows * columns];
    for a in (0..old.len()).rev() {
        for b in (0..new.len()).rev() {
            longest[a * columns + b] = if same(&old[a], &new[b]) {
                longest[(a + 1) * columns + b + 1] + worth(&old[a])
            } else {
                longest[(a + 1) * columns + b].max(longest[a * columns + b + 1])
            };
        }
    }
    // Then the table is walked from the start, always towards the longest.
    let mut steps = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < old.len() && b < new.len() {
        if same(&old[a], &new[b]) {
            steps.push(Step::Same(a, b));
            (a, b) = (a + 1, b + 1);
        } else if longest[(a + 1) * columns + b] >= longest[a * columns + b + 1] {
            steps.push(Step::Removed(a));
            a += 1;
        } else {
            steps.push(Step::Added(b));
            b += 1;
        }
    }
    steps.extend((a..old.len()).map(Step::Removed));
    steps.extend((b..new.len()).map(Step::Added));
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps between two words, letter by letter, as a short text: `=` same, `-`
    /// removed, `+` added.
    fn steps(old: &str, new: &str) -> String {
        let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let sign = |step: Step| match step {
            Step::Same(a, _) => format!("={}", old[a]),
            Step::Removed(a) => format!("-{}", old[a]),
            Step::Added(b) => format!("+{}", new[b]),
        };
        align(&old, &new, |a, b| a == b).into_iter().map(sign).collect()
    }

    #[test]
    fn what_is_common_is_kept_and_the_rest_removed_or_added() {
        assert_eq!(steps("abc", "abc"), "=a=b=c");
        assert_eq!(steps("abcd", "axcd"), "=a-b+x=c=d");
        assert_eq!(steps("", "ab"), "+a+b");
        assert_eq!(steps("ab", ""), "-a-b");
        assert_eq!(steps("xaby", "abz"), "-x=a=b-y+z");
    }

    #[test]
    fn every_element_is_in_exactly_one_step() {
        let (old, new) = ("the deep water", "a deep cold water");
        let all = align(&old.chars().collect::<Vec<_>>(), &new.chars().collect::<Vec<_>>(), |a, b| a == b);
        let olds: Vec<usize> = all
            .iter()
            .filter_map(|step| match step {
                Step::Same(a, _) | Step::Removed(a) => Some(*a),
                Step::Added(_) => None,
            })
            .collect();
        let news: Vec<usize> = all
            .iter()
            .filter_map(|step| match step {
                Step::Same(_, b) | Step::Added(b) => Some(*b),
                Step::Removed(_) => None,
            })
            .collect();
        assert_eq!(olds, (0..old.len()).collect::<Vec<_>>());
        assert_eq!(news, (0..new.len()).collect::<Vec<_>>());
    }
}
