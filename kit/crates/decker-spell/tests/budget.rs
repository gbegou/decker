//! The time and memory budget of `docs/dev/language.md`, measured on a long text.
//!
//! Run in release mode to see the real numbers:
//! `cargo test --release -p decker-spell --test budget -- --nocapture`.
//! In a debug build the numbers are printed but not compared with the budget.
#![allow(clippy::unwrap_used, clippy::missing_docs_in_private_items)]

use std::time::Instant;

use decker_spell::{Dictionary, Folders, Speller};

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
    let started = Instant::now();
    let mut speller = Speller::new(Folders::default());
    assert!(speller.has_dictionary("en-US"));
    let loading = started.elapsed();

    let text = long_text();
    let started = Instant::now();
    let wrong = speller.check(&text, "en-US");
    let checking = started.elapsed();

    // One paragraph of about 150 words, as typing changes.
    let paragraph: String = text.split('\n').take(10).collect::<Vec<_>>().join(" ");
    let started = Instant::now();
    let _ = speller.check(&paragraph, "en-US");
    let paragraph_time = started.elapsed();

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
    let started = Instant::now();
    let dictionary = Dictionary::from_text(
        include_str!("../dictionaries/fr/fr.aff"),
        include_str!("../dictionaries/fr/fr.dic"),
        "test",
    )
    .unwrap();
    let loading = started.elapsed();
    println!("loading the French dictionary: {loading:?}");
    assert!(dictionary.accepts("vagues"));
    if !cfg!(debug_assertions) {
        assert!(loading.as_millis() < 200, "loading took {loading:?}");
    }
}
