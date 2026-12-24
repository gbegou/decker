//! Tests of the keyword logic: reading, folding, near-duplicates, and changing a keyword in
//! a file without touching the entries that do not have it.

use super::keywords::{count_keywords, fold, near_duplicates, normal_form, Keywords};
use super::BibSource;

/// A file with two separators, an untidy entry and an entry without keywords.
const FILE: &str = "% mine\n@article{a,\n\ttitle = \"One\",\n\tkeywords = {Flow; Boundary layer},\n\tyear = 2001\n}\n\n@misc{b, title = {Two}, keywords = {flow, turbulence}}\n\n@misc{c,\n  title = {Three}\n}\n";

#[test]
fn keywords_are_split_on_commas_or_semicolons_and_keep_their_separator() {
    let k = Keywords::parse("a, b ,c");
    assert_eq!(k.items, ["a", "b", "c"]);
    assert_eq!(k.separator, ", ");
    let k = Keywords::parse("Alpha;Beta; Gamma");
    assert_eq!(k.separator, ";");
    assert_eq!(k.join(), "Alpha;Beta;Gamma");
    assert_eq!(Keywords::parse("{Navier, Stokes}, flow").items, ["{Navier, Stokes}", "flow"]);
    assert_eq!(Keywords::parse(" ").items, Vec::<String>::new());
}

#[test]
fn matching_ignores_case_and_accents_and_near_duplicates_ignore_more() {
    assert_eq!(fold("Écoulement"), "ecoulement");
    assert_eq!(normal_form("Boundary-Layers"), normal_form("boundary layer"));
    assert_eq!(normal_form("Flows"), normal_form("flow"));
    assert_ne!(normal_form("glass"), normal_form("glas"), "a double s is not a plural");
    let counts =
        vec![("flow".to_string(), 3), ("Flows".to_string(), 1), ("Écoulement".to_string(), 2), ("heat".to_string(), 1)];
    assert_eq!(near_duplicates(&counts), [["flow", "Flows"]]);
}

#[test]
fn keywords_are_counted_once_per_entry_as_spelled() {
    let source = BibSource::parse(FILE);
    let counts = count_keywords(source.entries());
    let expected: Vec<(String, usize)> =
        [("Boundary layer", 1), ("Flow", 1), ("flow", 1), ("turbulence", 1)].map(|(k, n)| (k.to_string(), n)).to_vec();
    assert_eq!(counts, expected);
}

#[test]
fn renaming_a_keyword_writes_only_the_entries_that_have_it() {
    let mut source = BibSource::parse(FILE);
    assert_eq!(source.change_keyword("Flow", Some("flow")), 1);
    let text = source.text();
    assert!(text.contains("keywords = {flow; Boundary layer}"), "the separator of the entry stays: {text}");
    assert!(text.contains("\ttitle = \"One\""), "the other fields of the entry are as written");
    let rest = &FILE[FILE.find("@misc{b").unwrap_or(0)..];
    assert!(text.ends_with(rest), "the other entries are byte for byte");
    assert_eq!(source.change_keyword("nothing", Some("x")), 0);
    assert_eq!(source.text(), text);
}

#[test]
fn merging_does_not_repeat_a_keyword_and_deleting_the_last_one_drops_the_field() {
    let mut source = BibSource::parse("@misc{b, keywords = {flow, turbulence, Flow}}\n@misc{c, keywords = {Flow}}\n");
    assert_eq!(source.change_keyword("Flow", Some("flow")), 2);
    assert!(source.text().contains("keywords = {flow, turbulence}"), "{}", source.text());
    assert_eq!(source.change_keyword("flow", None), 2);
    assert!(source.text().contains("keywords = {turbulence}"));
    assert_eq!(source.text().matches("keywords").count(), 1, "{}", source.text());
}

#[test]
fn setting_the_keywords_of_one_entry_uses_the_separator_of_the_file() {
    let mut source = BibSource::parse(FILE);
    assert!(source.set_keywords("c", &["x".into(), "y".into()]).is_ok());
    assert!(source.text().contains("keywords = {x; y}"), "the file's own separator: {}", source.text());
    let before = source.text();
    assert!(source.set_keywords("c", &["x".into(), "y".into()]).is_ok());
    assert_eq!(source.text(), before);
    assert!(source.set_keywords("zz", &[]).is_err());
}
