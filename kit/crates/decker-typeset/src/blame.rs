//! Finding what a Typst package refuses.
//!
//! A drawing of CeTZ is worked out when its place is known: what is wrong in it is then found inside
//! the package, and Typst no longer says which block or element asked for it. So, when all that is
//! said is in packages, the source is compiled again without some of the blocks, more of them each
//! time, until the mistake is gone: the last one left out is to blame. That takes about seven runs
//! for a hundred blocks, only when something is wrong in this way.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::engine::CompileError;

/// Whether all that Typst says is inside packages, with no place in the source.
fn is_in_packages(errors: &CompileError) -> bool {
    let in_package = |file: &Option<String>| file.as_deref().is_some_and(|file| file.starts_with('@'));
    !errors.0.is_empty() && errors.0.iter().all(|error| error.source.is_none() && in_package(&error.file))
}

/// What can be to blame, the likeliest first: what failed a moment ago (`before`), so that a key
/// typed while something is wrong costs little; then what is Typst's own (`is_typst`); then the
/// innermost, so that a block is not blamed for one inside it.
pub(crate) fn suspects<Id: Ord + Copy>(
    written: impl Iterator<Item = (Range<usize>, Id)>,
    before: Option<&BTreeMap<Id, String>>,
    is_typst: impl Fn(Id) -> bool,
) -> Vec<Id> {
    let mut found: Vec<(bool, bool, usize, Id)> = written
        .map(|(range, id)| (!before.is_some_and(|before| before.contains_key(&id)), !is_typst(id), range.len(), id))
        .collect();
    found.sort_unstable();
    // An element of a layout is written on several slides.
    let mut seen = BTreeSet::new();
    found.into_iter().map(|(.., id)| id).filter(|id| seen.insert(*id)).collect()
}

/// Adds to `failed` every suspect that a package refuses, with what it says. `compile` runs the
/// source with those of a map set aside, and gives what Typst refuses then. Gives whether
/// something was added.
pub(crate) fn set_aside<Id: Ord + Copy>(
    errors: &CompileError,
    suspects: &[Id],
    failed: &mut BTreeMap<Id, String>,
    compile: impl Fn(&BTreeMap<Id, String>) -> Option<CompileError>,
) -> bool {
    let before = failed.len();
    let mut left = Some(errors.clone());
    while let Some(errors) = left.take().filter(is_in_packages) {
        let message = errors.0[0].message.clone();
        // Whether the mistake is still there without the first `count` suspects.
        let remains = |count: usize| {
            let mut without = failed.clone();
            without.extend(suspects[..count].iter().map(|id| (*id, message.clone())));
            compile(&without).is_some_and(|errors| errors.0.iter().any(|error| error.message == message))
        };
        let Some(blamed) = last_needed(suspects.len(), remains) else { break };
        failed.insert(suspects[blamed], message);
        left = compile(failed);
    }
    failed.len() > before
}

/// The place of the suspect that makes the mistake go once it is left out with all those before it;
/// `None` when it `remains` without any of them.
fn last_needed(count: usize, remains: impl Fn(usize) -> bool) -> Option<usize> {
    // Without the first `low` it remains; without the first `high` it does not.
    let (mut low, mut high) = (0, 1);
    while remains(high.min(count)) {
        if high >= count {
            return None;
        }
        (low, high) = (high, high * 2);
    }
    high = high.min(count);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if remains(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(high - 1)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::engine::Diagnostic;

    /// What a package says of a mistake.
    fn refused(message: &str) -> CompileError {
        let file = Some(String::from("@preview/cetz:0.5.2/src/canvas.typ"));
        let message = message.to_string();
        CompileError(vec![Diagnostic { message, hints: Vec::new(), source: None, file, line: None, warning: false }])
    }

    #[test]
    fn every_place_is_found_in_a_few_runs() {
        for count in 1..40 {
            for wrong in 0..count {
                let runs = Cell::new(0);
                let remains = |without: usize| {
                    runs.set(runs.get() + 1);
                    without <= wrong
                };
                assert_eq!(last_needed(count, remains), Some(wrong), "{wrong} of {count}");
                assert!(runs.get() <= 13, "{} runs", runs.get());
            }
            assert_eq!(last_needed(count, |_| true), None);
        }
        assert_eq!(last_needed(0, |_| true), None);
    }

    #[test]
    fn all_that_is_wrong_is_set_aside_and_nothing_else() {
        let suspects: Vec<u32> = (0..50).collect();
        let wrong = [(3, "a"), (4, "a"), (17, "b"), (49, "a")];
        let compile = |without: &BTreeMap<u32, String>| {
            wrong.iter().find(|(id, _)| !without.contains_key(id)).map(|(_, message)| refused(message))
        };
        let mut failed = BTreeMap::new();
        assert!(set_aside(&refused("a"), &suspects, &mut failed, compile));
        let said: Vec<(u32, &str)> = failed.iter().map(|(id, message)| (*id, message.as_str())).collect();
        assert_eq!(said, wrong);
    }

    #[test]
    fn a_mistake_that_is_no_suspects_is_left() {
        let mut failed = BTreeMap::new();
        assert!(!set_aside(&refused("a"), &[1, 2, 3], &mut failed, |_| Some(refused("a"))));
        assert!(failed.is_empty());
    }

    #[test]
    fn what_failed_before_then_typst_then_the_innermost_come_first() {
        let written = [(0..100, 1), (10..20, 2), (30..90, 3), (95..99, 4), (10..20, 2)];
        let before = BTreeMap::from([(3, String::new())]);
        assert_eq!(suspects(written.into_iter(), Some(&before), |id| id == 1), [3, 1, 4, 2]);
    }
}
