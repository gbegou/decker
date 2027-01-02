//! The tests of `decker-host` from outside, in one program.
//!
//! Each file of this folder used to be a program of its own, with Typst and its fonts in each: some
//! 120 MB on the disk and a second to link, for every file, after every change. `cargo test -p decker-host
//! --test all chapter::` runs those of one file.
//! `budgets.rs` and `opening.rs` measure times: each is alone in its program, the second because what
//! it measures is cold.

mod chapter;
mod clipboard;
mod diagnosis;
mod drawing;
mod editions;
mod files;
mod host;
mod left_at;
mod macros;
mod manager;
mod managers;
mod old_files;
mod one_window;
mod place;
mod promise;
mod reuse;
mod scripting;
mod slides;
mod talk;
mod thesis;
mod together;
mod two_people;
mod two_people_files;
mod values;
mod ways_out;
mod whole_pictures;
mod wire;
mod word;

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
