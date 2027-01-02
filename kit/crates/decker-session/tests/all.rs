//! The tests of `decker-session` from outside, in one program.
//!
//! Each file of this folder used to be a program of its own, with Typst and its fonts in each: some
//! 120 MB on the disk and a second to link, for every file, after every change. `cargo test -p decker-session
//! --test all alone::` runs those of one file.
//! Some are programs of their own (`Cargo.toml` lists them): `long.rs`, `long_talk.rs`, `library_budget.rs`
//! and `spelling.rs` hold a time, and nothing else may run beside them; `settle.rs` and `settle_slides.rs`
//! count the runs of Typst, which are counted for the whole program.

mod alone;
mod bibliography;
mod caret_place;
mod chapter_shapes;
mod chapters;
mod definitions;
mod drawing;
mod input;
mod kept;
mod label_marks;
mod late_pages;
mod library;
mod library_files;
mod manager;
mod news;
mod notation_library;
mod notations;
mod numbers;
mod open;
mod opening;
mod picture_library;
mod pictures_replaced;
mod session;
mod slide_fonts;
mod slide_notations;
mod slide_session;
mod slide_spelling;
mod slide_typing;
mod slides;
mod slides_reuse;
mod source_view;

/// A file of tests that no list names would be compiled by nothing, and its tests would pass by never
/// running. Each file of this folder is in the list above, or is a program of its own in `Cargo.toml`.
#[test]
fn every_file_of_tests_is_run() {
    let lists = [include_str!("all.rs"), include_str!("../Cargo.toml")].concat();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(folder).expect("the folder of the tests").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Others are what a test compares with, or what a failing one wrote.
        let is_code = name.ends_with(".rs") || entry.path().join("mod.rs").exists();
        let name = name.trim_end_matches(".rs");
        let is_listed = lists.contains(&format!("mod {name};")) || lists.contains(&format!("name = \"{name}\""));
        assert!(!is_code || is_listed, "tests/{name} is run by nothing: name it in tests/all.rs");
    }
}
