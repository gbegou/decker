//! Files as they are found: by hand, from old programs, from other systems. Reading and writing
//! one changes nothing; changing one entry changes that entry.

use decker_science::bib::{duplicates, BibSource};

/// A library with a bit of everything, in the way of several programs.
const MESSY: &str = "% Encoding: UTF-8\r\n\r\nMy papers, do not lose!\r\n@STRING{jmu = \"J. Made Up\"}\r\n\
@string( pre = {Preprint } )\r\n@Preamble{ {\\providecommand{\\url}[1]{#1}} }\r\n\r\n\
@Article{Roe:2001/x,\r\n  Author\t=\t\"Anna Roe and {The {Tide} Group}\",\r\n   title={On {NaCl} \\& tides},\r\n  journal = jmu # { Series} # pre,\r\n  YEAR = 2001,\r\n  owner = {anna},\r\n  timestamp = {2001.02.03},\r\n  groups = {a;b},\r\n}\r\n\
@patent (p1, title = \"A {\"}quoted{\"} thing\", holder = {Nobody})\r\n\
@unheard{u.1,note={x},weird-field_2 = {kept},}\r\n\r\n\r\n\
@misc{broken, title = {never closed\r\n\r\n@misc{after, title = {Still here}}\r\n\
@misc{Roe:2001/x, title = {The same key again}}\r\n@Comment{jabref-meta: databaseType:bibtex;}\r\n@comment{ @misc{hidden, title={No}} }\r\n";

/// The text of the file without one entry's lines.
fn around(text: &str, key: &str) -> String {
    let source = BibSource::parse(text);
    let entry = source.entry_text(key).expect("the entry");
    text.replacen(entry, "<entry>", 1)
}

#[test]
fn a_messy_file_comes_back_byte_for_byte() {
    for text in [MESSY, &MESSY.replace("\r\n", "\n"), "", "@", "@misc{", "no entry at all", "@misc{a,}\u{0}\n"] {
        assert_eq!(BibSource::parse(text).text(), text);
    }
}

#[test]
fn a_change_of_one_entry_leaves_the_rest_of_the_file() {
    let mut source = BibSource::parse(MESSY);
    let mut entry = source.entry("Roe:2001/x").cloned().expect("the entry");
    entry.set("title", "On salt");
    source.put(Some("Roe:2001/x"), entry).expect("changed");
    assert_eq!(around(&source.text(), "Roe:2001/x"), around(MESSY, "Roe:2001/x"));
    let text = source.entry_text("Roe:2001/x").expect("the entry").to_string();
    // The head, the unknown fields, the sum of strings, the odd spacing of the others: as they were.
    for kept in [
        "@Article{Roe:2001/x,",
        "Author\t=\t\"Anna Roe and {The {Tide} Group}\"",
        "jmu # { Series} # pre",
        "YEAR = 2001",
        "groups = {a;b}",
    ] {
        assert!(text.contains(kept), "{kept} is lost in {text}");
    }
    assert!(text.contains("title={On salt}") || text.contains("title = {On salt}"), "{text}");
    assert!(!text.replace("\r\n", "").contains('\n'), "one kind of line end: {text:?}");
}

#[test]
fn what_cannot_be_read_is_told_and_kept() {
    let source = BibSource::parse(MESSY);
    assert_eq!(source.unread().len(), 1, "{:?}", source.unread());
    assert!(source.unread()[0].starts_with("@misc{broken"));
    assert!(source.entry("hidden").is_none(), "a comment is not an entry");
}

#[test]
fn a_brace_without_its_pair_is_refused_before_it_eats_the_file() {
    let mut source = BibSource::parse(MESSY);
    let mut entry = source.entry("u.1").cloned().expect("the entry");
    entry.set("note", "a } b {");
    assert!(source.put(Some("u.1"), entry).is_err());
    assert_eq!(source.text(), MESSY);
}

#[test]
fn two_entries_of_one_key_are_told_as_duplicates_only_when_they_are_one_work() {
    assert!(duplicates(&BibSource::parse(MESSY)).is_empty());
}
