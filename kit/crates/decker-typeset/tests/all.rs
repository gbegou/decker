//! The tests of `decker-typeset` from outside, in one program.
//!
//! Each file of this folder used to be a program of its own, with Typst and its fonts in each: some
//! 120 MB on the disk and a second to link, for every file, after every change. `cargo test -p decker-typeset
//! --test all after::` runs those of one file.
//! `parts.rs` is apart: the CI runs it once more in a release build, with the long ones.

mod after;
mod alone;
mod anonymous;
mod answers;
mod captions;
mod chapters;
mod citations;
mod common;
mod damaged;
mod definitions;
mod edition_numbers;
mod edition_rows;
mod floated;
mod heads;
mod held;
mod labels;
mod letter;
mod long;
mod looks;
mod nesting;
mod notation_languages;
mod notation_prefixes;
mod number_patterns;
mod packages_refuse;
mod print;
mod raw;
mod readable;
mod references;
mod room;
mod samples;
mod section_language;
mod slides;
mod spoken;
mod symbols;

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
