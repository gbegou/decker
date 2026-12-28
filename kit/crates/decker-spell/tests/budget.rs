//! The time and memory budget of `docs/dev/language.md`, measured on a long text.
//!
//! Run in release mode to see the real numbers:
//! `cargo test --release -p decker-spell --test budget -- --nocapture`.
//! In a debug build the numbers are printed but not compared with the budget.
//!
//! Each is the best of three turns: another program at work on the machine makes some longer, and none shorter.
#![allow(clippy::unwrap_used, clippy::missing_docs_in_private_items)]

use std::time::{Duration, Instant};

use decker_spell::{Dictionary, Folders, Speller};

/// The shortest time some work takes in three turns, and what the last gave. It must start from nothing each time.
fn best<T>(mut work: impl FnMut() -> T) -> (Duration, T) {
    let mut turn = || {
        let started = Instant::now();
        let done = work();
        (started.elapsed(), done)
    };
    let (first, second, (third, done)) = (turn().0, turn().0, turn());
    (first.min(second).min(third), done)
}

/// The words of the English dictionary file, without their flags: a vocabulary.
fn vocabulary() -> Vec<String> {
    let text = include_str!("../dictionaries/en/en_US.dic");
    text.lines()
        .skip(1)
        .filter_map(|line| line.split('/').next())
        .filter(|word| word.len() > 2)
        .map(String::from)
        .collect()
}

/// A text of about 100,000 words drawn from 15,000 different ones, with a few wrong, as a
/// long document would be. A fixed formula picks the words, so the text is the same each run.
fn long_text() -> String {
    let words = vocabulary();
    let mut seed: u64 = 12345;
    let mut text = String::new();
    for index in 0..100_000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let pick = usize::try_from(seed >> 33).unwrap() % 15_000;
        let word = &words[pick % words.len()];
        text.push_str(word);
        if index % 5000 == 0 {
            text.push('x');
        }
        text.push(if index % 15 == 14 { '\n' } else { ' ' });
    }
    text
}

#[test]
fn a_dictionary_loads_fast_and_a_long_text_is_checked_fast() {
    // Read from its files: a speller takes one that this program has read from where it is kept.
    let (affixes, words) = (include_str!("../dictionaries/en/en_US.aff"), include_str!("../dictionaries/en/en_US.dic"));
    let (loading, _) = best(|| Dictionary::from_text(affixes, words, "test").unwrap());
    let mut speller = Speller::new(Folders::default());
    assert!(speller.has_dictionary("en-US"));

    let text = long_text();
    let (checking, wrong) = best(|| speller.check(&text, "en-US"));

    // One paragraph of about 150 words, as typing changes.
    let paragraph: String = text.split('\n').take(10).collect::<Vec<_>>().join(" ");
    let (paragraph_time, _) = best(|| speller.check(&paragraph, "en-US"));

    println!("loading the English dictionary: {loading:?}");
    println!("checking {} words ({} misspelt): {checking:?}", text.split_whitespace().count(), wrong.len());
    println!("checking one paragraph of 150 words: {paragraph_time:?}");
    assert!(wrong.len() >= 20, "the planted mistakes are found");
    if !cfg!(debug_assertions) {
        assert!(loading.as_millis() < 200, "loading took {loading:?}");
        assert!(checking.as_millis() < 500, "checking took {checking:?}");
    }
}

#[test]
fn the_french_dictionary_loads_within_the_budget() {
    let (affixes, words) = (include_str!("../dictionaries/fr/fr.aff"), include_str!("../dictionaries/fr/fr.dic"));
    let (loading, dictionary) = best(|| Dictionary::from_text(affixes, words, "test").unwrap());
    println!("loading the French dictionary: {loading:?}");
    assert!(dictionary.accepts("vagues"));
    if !cfg!(debug_assertions) {
        assert!(loading.as_millis() < 200, "loading took {loading:?}");
    }
}
