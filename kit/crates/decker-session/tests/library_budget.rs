//! How fast a big library is listed and searched. The numbers only count in release
//! mode, as for the spelling budget (entries, then notations):
//! `cargo test --release -p decker-session --test library_budget -- --nocapture`.
//!
//! Each is the best of three turns, each with files of its own: another program at work on the machine makes some
//! longer, and none shorter.

use std::time::{Duration, Instant};

use decker_session::{BibChange, LibraryChange, LibraryKind, NotationChange, OpenDocument, DOCUMENT_FILE};

/// The shortest time of each step in three turns.
fn best<const STEPS: usize>(turn: impl Fn() -> [Duration; STEPS]) -> [Duration; STEPS] {
    let (first, second, third) = (turn(), turn(), turn());
    std::array::from_fn(|step| first[step].min(second[step]).min(third[step]))
}

/// A library of `count` entries, each with authors, a title and three keywords.
fn big_library(count: usize) -> String {
    let mut text = String::new();
    for n in 0..count {
        text.push_str(&format!(
            "@article{{key{n},\n  author = {{Family{n}, Given and Other{n}, Name}},\n  title = {{A study of case {n} in boundary layers}},\n  journal = {{J. Fluid Mech.}},\n  year = {},\n  keywords = {{topic{}, Flow, method{}}}\n}}\n\n",
            1950 + n % 70,
            n % 40,
            n % 7
        ));
    }
    text
}

/// Reads a library of 5,000 entries, lists it again, renames a keyword in all, copies one entry: how long each takes.
fn use_entries() -> [Duration; 4] {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), "Hello.\n").expect("written");
    let library = place.path().join("library.bib");
    std::fs::write(&library, big_library(5000)).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = library.to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Bibliography, Some(&path)).expect("chosen");

    let started = Instant::now();
    let view = open.library_view(true);
    let reading = started.elapsed();
    assert_eq!(view.entries.len(), 5000);
    let started = Instant::now();
    let again = open.library_view(false);
    let listing = started.elapsed();
    assert_eq!(again.entries.len(), 5000);
    let started = Instant::now();
    let changed =
        open.change_library(LibraryChange::RenameKeyword { from: "Flow".into(), to: "flow".into() }).expect("renamed");
    let renaming = started.elapsed();
    assert_eq!(changed.count, 5000);
    let started = Instant::now();
    open.change_bibliography(
        None,
        BibChange::FromLibrary { keys: vec!["key4999".into()], clash: decker_session::OnClash::Ask, cite: false },
    )
    .expect("copied");
    [reading, listing, renaming, started.elapsed()]
}

#[test]
fn five_thousand_entries_are_listed_summarised_and_changed_within_the_budget() {
    let [reading, listing, renaming, copying] = best(use_entries);
    println!("reading and summarising 5,000 entries: {reading:?}");
    println!("listing them again: {listing:?}");
    println!("renaming a keyword in all of them, writing the file: {renaming:?}");
    println!("copying one entry into the document: {copying:?}");
    if !cfg!(debug_assertions) {
        assert!(reading.as_millis() < 300, "reading took {reading:?}");
        assert!(listing.as_millis() < 100, "listing took {listing:?}");
        assert!(renaming.as_millis() < 1500, "renaming took {renaming:?}");
        assert!(copying.as_millis() < 100, "copying took {copying:?}");
    }
}

/// A notation library of `count` notations, each in a group, with a description in two
/// languages, every tenth using the one before it.
fn big_notations(count: usize) -> String {
    let mut text = String::from("languages = ['en', 'fr']\n\n");
    for group in 0..20 {
        text.push_str(&format!(
            "[groups.group{}]\ntitle = {{ en = 'Group {group}', fr = 'Groupe {group}' }}\n\n",
            letters(group)
        ));
    }
    for n in 0..count {
        let uses = if n % 10 == 9 { format!(" + @{{note{}}}", letters(n - 1)) } else { String::new() };
        text.push_str(&format!(
            "[notations.note{}]\ngroup = 'group{}'\nsymbol = {{ en = 'x_{n}{uses}', fr = 'y_{n}{uses}' }}\ndescription = {{ en = 'Quantity number {n}', fr = 'Grandeur numéro {n}' }}\ntags = ['tag{}']\n\n",
            letters(n),
            letters(n % 20),
            n % 15
        ));
    }
    text
}

/// A number as letters (names hold no digit): 0 is `a`, 25 `z`, 26 `ba`.
fn letters(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, char::from(b'a' + u8::try_from(n % 26).unwrap_or(0)));
        n /= 26;
        if n == 0 {
            return out;
        }
    }
}

/// Reads a library of 2,000 notations, lists it again, copies one: how long each takes.
fn use_notations() -> [Duration; 3] {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), "Hello $notaa$.\n").expect("written");
    std::fs::write(place.path().join("notations.toml"), "languages = ['en', 'fr']\n").expect("written");
    let library = place.path().join("library.toml");
    std::fs::write(&library, big_notations(2000)).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = library.to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Notations, Some(&path)).expect("chosen");

    let started = Instant::now();
    let view = open.notation_library_view(true);
    let reading = started.elapsed();
    assert_eq!((view.error.as_deref(), view.entries.len()), (None, 2000));
    let started = Instant::now();
    let again = open.notation_library_view(false);
    let listing = started.elapsed();
    assert_eq!(again.entries.len(), 2000);
    let started = Instant::now();
    let done = open
        .change_notations(NotationChange::FromLibrary { names: vec!["notej".into()], replace: false, insert: false })
        .expect("copied");
    let copying = started.elapsed();
    assert!(done.copied.contains(&"notej".to_string()), "{:?}", done.copied);
    [reading, listing, copying]
}

#[test]
fn two_thousand_notations_are_listed_summarised_and_copied_within_the_budget() {
    let [reading, listing, copying] = best(use_notations);
    println!("reading and summarising 2,000 notations: {reading:?}");
    println!("listing them again: {listing:?}");
    println!("copying one with what it needs into the document: {copying:?}");
    if !cfg!(debug_assertions) {
        assert!(reading.as_millis() < 300, "reading took {reading:?}");
        assert!(listing.as_millis() < 150, "listing took {listing:?}");
        assert!(copying.as_millis() < 150, "copying took {copying:?}");
    }
}
