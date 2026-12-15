//! How fast a big master library is listed and searched. The numbers only count in release
//! mode, as for the spelling budget:
//! `cargo test --release -p decker-session --test library_budget -- --nocapture`.

use std::time::Instant;

use decker_session::{BibChange, LibraryChange, OpenDocument, DOCUMENT_FILE};

/// A library of `count` works, each with authors, a title and three keywords.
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

#[test]
fn five_thousand_works_are_listed_summarised_and_changed_within_the_budget() {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), "Hello.\n").expect("written");
    let master = place.path().join("master.bib");
    std::fs::write(&master, big_library(5000)).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_config_folder(Some(config.path().to_path_buf()));
    let path = master.to_string_lossy().into_owned();
    open.change_library(LibraryChange::Choose { path: Some(path) }).expect("chosen");

    let started = Instant::now();
    let view = open.library_view(true);
    let reading = started.elapsed();
    assert_eq!(view.works.len(), 5000);
    let started = Instant::now();
    let again = open.library_view(false);
    let listing = started.elapsed();
    assert_eq!(again.works.len(), 5000);
    let started = Instant::now();
    let changed =
        open.change_library(LibraryChange::RenameKeyword { from: "Flow".into(), to: "flow".into() }).expect("renamed");
    let renaming = started.elapsed();
    assert_eq!(changed.count, 5000);
    let started = Instant::now();
    open.change_bibliography(
        None,
        BibChange::FromLibrary { keys: vec!["key4999".into()], replace: false, cite: false },
    )
    .expect("copied");
    let copying = started.elapsed();

    println!("reading and summarising 5,000 works: {reading:?}");
    println!("listing them again: {listing:?}");
    println!("renaming a keyword in all of them, writing the file: {renaming:?}");
    println!("copying one work into the document: {copying:?}");
    if !cfg!(debug_assertions) {
        assert!(reading.as_millis() < 300, "reading took {reading:?}");
        assert!(listing.as_millis() < 100, "listing took {listing:?}");
        assert!(renaming.as_millis() < 1500, "renaming took {renaming:?}");
        assert!(copying.as_millis() < 100, "copying took {copying:?}");
    }
}
