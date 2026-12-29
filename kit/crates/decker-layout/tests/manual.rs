//! The manual's page on the layout (`docs/manual/src/layout-options.md`) against the layout itself: its examples are
//! read, and it names every option and every field.

use decker_layout::{head_fields, Layout};
use serde_json::Value;

/// The page, with Unix line ends: a checkout on Windows may give it `\r\n`.
fn page() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/manual/src/layout-options.md");
    std::fs::read_to_string(path).expect("the page is there").replace("\r\n", "\n")
}

/// The names of the options in a group, and in those inside it.
fn names(group: &Value, found: &mut Vec<String>) {
    for (name, value) in group.as_object().into_iter().flatten() {
        found.push(name.clone());
        names(value, found);
    }
}

#[test]
fn every_option_and_every_field_is_on_the_page() {
    let page = page();
    let mut all = Vec::new();
    names(&serde_json::to_value(Layout::default()).expect("a layout"), &mut all);
    // decker writes the version of the base by itself.
    let missing: Vec<&String> =
        all.iter().filter(|name| *name != "base_version" && !page.contains(name.as_str())).collect();
    assert!(all.len() > 50 && missing.is_empty(), "docs/manual/src/layout-options.md says nothing of {missing:?}");
    for field in head_fields() {
        assert!(page.contains(&format!("`{{{field}}}`")), "{field}");
    }
}

#[test]
fn every_example_is_read_without_a_word() {
    let page = page();
    let examples =
        page.split("```toml\n").skip(1).filter_map(|rest| rest.split_once("```")).map(|(example, _)| example);
    let mut read = 0;
    for example in examples {
        let table: toml::Table = toml::from_str(example).unwrap_or_else(|error| panic!("{error}\n{example}"));
        // The types refuse a name they do not know.
        let layout: Result<Layout, _> = table["layout"].clone().try_into();
        assert!(layout.is_ok(), "{:?}\n{example}", layout.err());
        read += 1;
    }
    assert!(read >= 3, "the page has its examples");
}
