//! Tests of the companions: what is read, what is said, and what the typesetter is given.

use super::*;
use decker_doc::Severity;
use decker_science::notations::NOTATIONS_FILE;

/// A folder with files in it, removed when the value is dropped.
fn folder(files: &[(&str, &str)]) -> (tempfile::TempDir, Folder) {
    let place = tempfile::tempdir().expect("a folder to write in");
    for (name, text) in files {
        std::fs::write(place.path().join(name), text).expect("the file is written");
    }
    let folder = Folder::at(place.path());
    (place, folder)
}

#[test]
fn a_folder_without_companions_has_nothing_to_say() {
    let (_place, folder) = folder(&[]);
    let companions = Companions::of(&folder);
    assert!(companions.notations.is_none() && companions.acronyms().is_empty());
    assert_eq!(companions.diagnostics().count(), 0);
}

#[test]
fn notations_that_cannot_be_read_are_a_diagnostic_and_not_an_error() {
    let (_place, folder) = folder(&[(NOTATIONS_FILE, "this is not = [ toml")]);
    let companions = Companions::of(&folder);
    assert!(companions.notations.is_none());
    let said: Vec<&Diagnostic> = companions.diagnostics().collect();
    assert_eq!((said.len(), said[0].code, said[0].severity), (1, "notations.unreadable", Severity::Error));
}

#[test]
fn a_file_in_which_git_left_two_versions_is_named_with_the_line() {
    let two =
        "@book{a, title = {A}}\n<<<<<<< HEAD\n@book{b, title = {B}}\n=======\n@book{b, title = {C}}\n>>>>>>> ben\n";
    let (_place, folder) = folder(&[("refs.bib", two)]);
    let mut companions = Companions::of(&folder);
    companions.read_bibliography(&folder, &["refs.bib".to_string()]);
    let said = companions.diagnostics().find(|one| one.code == "git.two_versions").expect("said");
    assert_eq!(
        (said.severity, &said.place),
        (Severity::Error, &Place::File { name: "refs.bib".into(), line: Some(2) })
    );
}

#[test]
fn a_notation_that_is_wrong_is_named_with_its_line_and_the_others_stay() {
    let file = "[notations.speed]\nsymbol = 'u'\n[notations.u2]\nsymbol = 'v'\n[notations.odd]\nsymbol = 'nosuch'\n";
    let (_place, folder) = folder(&[(NOTATIONS_FILE, file)]);
    let companions = Companions::of(&folder);
    let names = |set: &NotationSet| set.notations.iter().map(|one| one.name.clone()).collect::<Vec<_>>();
    assert_eq!(companions.notations.as_ref().map(names), Some(vec!["speed".into(), "odd".into()]));
    let line = |one: &Diagnostic| match &one.place {
        Place::File { line, .. } => *line,
        _ => None,
    };
    let said: Vec<_> = companions.diagnostics().map(|one| (one.code, line(one))).collect();
    assert_eq!(said, [("notations.entry", Some(3)), ("notations.entry", Some(5))]);
    // The window shows the file's own text; the pages, the name.
    assert_eq!(companions.notations.as_ref().expect("read").notations[1].symbol.0[0].1.typst, "nosuch");
    assert!(companions.options("en").notations.is_some_and(|module| module.contains("$\"odd\"$")));
}

#[test]
fn a_key_given_twice_names_the_first_entry_and_is_said_with_the_file() {
    let first = "@book{a, title = {The $\\alpha$ tides}}\n@book{a, title = {Other}}\n";
    let (_place, folder) = folder(&[("one.bib", first), ("two.bib", "@book{a, title = {Third}}\n")]);
    let mut companions = Companions::of(&folder);
    companions.read_bibliography(&folder, &["one.bib".into(), "two.bib".into()]);
    let said: Vec<&Diagnostic> = companions.diagnostics().collect();
    assert_eq!(said.iter().map(|one| one.code).collect::<Vec<_>>(), ["bibliography.twice"; 2]);
    assert!(said[1].message.starts_with("two.bib: the key a is given twice"), "{}", said[1].message);
    assert!(companions.bibliography[0].text.contains("$α$"), "{}", companions.bibliography[0].text);
    assert!(!companions.bibliography[0].text.contains("Other"));
    assert!(!companions.bibliography[1].text.contains("Third"));
}

#[test]
fn the_entries_of_a_bibliography_can_be_cited_and_a_missing_file_is_said() {
    let (_place, folder) = folder(&[("references.bib", "@book{knuth1984, title = {The TeXbook}, year = 1984}")]);
    let mut companions = Companions::of(&folder);
    companions.read_bibliography(&folder, &["references.bib".into(), "lost.bib".into()]);
    assert!(companions.options("en").entries.contains("knuth1984"));
    assert_eq!(companions.bibliography[0].file.entries().count(), 1);
    let codes: Vec<&str> = companions.diagnostics().map(|one| one.code).collect();
    assert_eq!(codes, ["bibliography.unreadable"]);
}

#[test]
fn a_bibliography_typst_refuses_is_mended_for_it_and_the_change_is_noted() {
    let (_place, folder) = folder(&[("r.bib", "@article{a, title = {T}, year = {March 2020}}")]);
    let mut companions = Companions::of(&folder);
    companions.read_bibliography(&folder, &["r.bib".into()]);
    let said: Vec<&Diagnostic> = companions.diagnostics().collect();
    assert_eq!((said.len(), said[0].code, said[0].severity), (1, "bibliography.mended", Severity::Note));
    assert!(companions.bibliography[0].mended);
    // The entries are those of the file: the mended copy is for Typst alone.
    assert_eq!(companions.bibliography[0].file.entry("a").and_then(|entry| entry.get("year")), Some("March 2020"));
}
