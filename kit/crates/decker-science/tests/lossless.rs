//! A `.bib` file edited through `BibSource` keeps everything the edit does not touch, byte
//! for byte: odd real-world files are read, one entry is changed, and the rest is compared
//! as text.

use decker_science::bib::{BibEntry, BibSource, DuplicateReason, KeyClash, KeyRule};
use decker_science::BibError;

/// A file as people leave them: a comment, `@string`, `@preamble`, `#` concatenation,
/// accents, nested braces, a crossref, quotes and braces, parentheses, no final comma.
const SAMPLE: &str = "% My library, edited by hand\n\
@string{jfm = \"Journal of Fluid Mechanics\"}\n\
@preamble{ \"\\newcommand{\\noopsort}[1]{}\" }\n\
\n\
@Article{lamport1986,\n\
\tauthor  = {Lamport, Leslie and Sch{\\\"o}n, {\\'E}mile},\n\
\ttitle   = \"The {\\LaTeX} {C}ompanion, {A {nested} title}\",\n\
\tjournal = jfm # \" Letters\",\n\
\tyear    = 1986,\n\
\tcrossref = {proc1}\n\
}\n\
\n\
% a note between entries\n\
@comment{jabref-meta: databaseType:bibtex;}\n\
@proceedings(proc1,\n\
  title = {Proceedings, 1986},\n\
  year = {1986},\n\
)\n\
@book{knuth1984, title={The \\TeX book}, author={Knuth, Donald E.}, publisher={Addison-Wesley}, year=1984,}\n";

/// The text of the entry `key` in `text`: from its `@` to the end of its line group.
fn entry_text(text: &str, key: &str) -> String {
    let start = text.find(&format!("{key},")).expect("the key is in the text");
    let from = text[..start].rfind('@').expect("an @ before the key");
    let end = text[start..].find("\n}").or_else(|| text[start..].find('\n')).map_or(text.len(), |n| start + n + 2);
    text[from..end.min(text.len())].to_string()
}

#[test]
fn reading_a_file_and_writing_it_back_changes_nothing() {
    for text in [
        SAMPLE,
        "",
        "no entries here\n",
        "@misc{a,}\r\n@misc{b, title={B}}\r\n",
        "@article{unclosed, title = {x",
        "\n\n@a{b}",
    ] {
        assert_eq!(BibSource::parse(text).text(), text);
    }
}

#[test]
fn changing_a_field_rewrites_that_entry_alone() {
    let mut source = BibSource::parse(SAMPLE);
    let mut entry = source.entry("knuth1984").cloned().expect("there");
    entry.set("publisher", "Addison");
    source.put(Some("knuth1984"), entry).expect("the entry is valid");
    let after = source.text();
    let (head, _) = SAMPLE.split_once("@book{knuth1984").expect("the book is in the sample");
    assert!(after.starts_with(head), "everything before the entry is the same");
    assert!(after.contains("publisher={Addison}"), "{after}");
    // Fields that did not change keep their own text, quotes and all.
    assert!(after.contains("title={The \\TeX book}, ") || after.contains("title={The \\TeX book},\n"), "{after}");
    assert!(after.contains("year=1984"));
}

#[test]
fn an_entry_that_is_written_the_same_is_not_rewritten() {
    let mut source = BibSource::parse(SAMPLE);
    let entry = source.entry("lamport1986").cloned().expect("there");
    source.put(Some("lamport1986"), entry).expect("valid");
    assert_eq!(source.text(), SAMPLE);
}

#[test]
fn a_changed_entry_keeps_its_unknown_fields_order_quotes_and_concatenations() {
    let mut source = BibSource::parse(SAMPLE);
    let mut entry = source.entry("lamport1986").cloned().expect("there");
    entry.set("year", "1987");
    source.put(Some("lamport1986"), entry).expect("valid");
    let after = source.text();
    for kept in [
        "@Article{lamport1986,",
        "\tauthor  = {Lamport, Leslie and Sch{\\\"o}n, {\\'E}mile},",
        "\ttitle   = \"The {\\LaTeX} {C}ompanion, {A {nested} title}\",",
        "\tjournal = jfm # \" Letters\",",
        "\tyear    = 1987,",
        "\tcrossref = {proc1}\n}",
    ] {
        assert!(after.contains(kept), "{kept} is not in\n{after}");
    }
    let (rest, _) = SAMPLE.split_once("@proceedings").expect("in the sample");
    assert!(!rest.is_empty());
    assert!(after.ends_with(&SAMPLE[SAMPLE.find("% a note between").expect("a comment")..]));
}

#[test]
fn a_file_with_windows_line_endings_stays_so() {
    let text = "@misc{a,\r\n  title = {A}\r\n}\r\n";
    let mut source = BibSource::parse(text);
    let mut entry = BibEntry { kind: "book".into(), key: "b".into(), fields: vec![] };
    entry.set("title", "B");
    source.put(None, entry).expect("valid");
    let after = source.text();
    assert!(after.starts_with(text));
    assert!(!after.replace("\r\n", "").contains('\n'), "no bare line feed: {after:?}");
    assert!(after.contains("@book{b,\r\n  title = {B},\r\n}"));
}

#[test]
fn removing_an_entry_leaves_the_text_around_it() {
    let mut source = BibSource::parse(SAMPLE);
    assert!(source.remove("proc1"));
    assert!(!source.remove("proc1"));
    let after = source.text();
    assert!(
        after.contains("% a note between entries\n@comment{jabref-meta: databaseType:bibtex;}\n@book{knuth1984"),
        "{after}"
    );
    assert!(after.starts_with("% My library"));
    assert!(source.entry("proc1").is_none());
}

#[test]
fn adding_an_entry_goes_at_the_end_after_one_empty_line() {
    let mut source = BibSource::parse("@misc{a, title = {A}}");
    let entry = BibEntry { kind: "misc".into(), key: "b".into(), fields: vec![] };
    source.put(None, entry).expect("valid");
    assert_eq!(source.text(), "@misc{a, title = {A}}\n\n@misc{b,\n}\n");
}

#[test]
fn a_key_is_renamed_with_the_crossrefs_that_name_it() {
    let mut source = BibSource::parse(SAMPLE);
    assert_eq!(source.rename("proc1", "proc86"), Ok(2));
    let after = source.text();
    assert!(after.contains("@proceedings(proc86,"), "{after}");
    assert!(after.contains("crossref = {proc86}"), "{after}");
    assert_eq!(source.rename("proc86", "knuth1984"), Err(BibError::KeyUsed("knuth1984".into())));
    assert_eq!(source.rename("nope", "x"), Err(BibError::NoSuchKey("nope".into())));
    assert!(matches!(source.rename("proc86", "a b"), Err(BibError::UnusableKey(_))));
}

#[test]
fn a_duplicate_gets_the_next_free_key_and_an_exact_copy_of_the_fields() {
    let mut source = BibSource::parse(SAMPLE);
    let letters = KeyRule { clash: KeyClash::Letter, ..KeyRule::default() };
    assert_eq!(source.duplicate("knuth1984", &letters), Ok("knuth1984a".to_string()));
    let copy = source.entry("knuth1984a").expect("the copy");
    assert_eq!(copy.fields, source.entry("knuth1984").expect("the first").fields);
}

#[test]
fn duplicate_keys_in_a_file_are_kept_and_the_first_is_the_one_edited() {
    let text = "@misc{k, title = {One}}\n@misc{k, title = {Two}}\n";
    let mut source = BibSource::parse(text);
    let mut entry = source.entry("k").cloned().expect("there");
    entry.set("title", "Uno");
    source.put(Some("k"), entry).expect("valid");
    assert_eq!(source.text(), "@misc{k, title = {Uno}}\n@misc{k, title = {Two}}\n");
}

#[test]
fn importing_skips_what_is_there_and_says_why() {
    let mut source = BibSource::parse("@article{a, title = {Deep {Water}}, doi = {10.1/X}}\n");
    let incoming = "@article{other, title = {Something else}, doi = {https://doi.org/10.1/x}}\n\
        @misc{b, title = {deep water!}}\n\
        @misc{a, title = {A different work}}\n\
        @misc{fresh, title = {Fresh}, note = {kept {as} written}}\n";
    let report = source.import(incoming, &KeyRule::default()).expect("BibTeX imports");
    assert_eq!(
        report.added,
        ["a", "fresh"].map(String::from).map(|key| if key == "a" { "adifferent".into() } else { key })
    );
    assert_eq!(report.renamed, [("a".to_string(), "adifferent".to_string())]);
    let reasons: Vec<DuplicateReason> = report.duplicates.iter().map(|d| d.reason).collect();
    assert_eq!(reasons, [DuplicateReason::Doi, DuplicateReason::Title]);
    assert!(source.text().contains("@misc{fresh, title = {Fresh}, note = {kept {as} written}}"));
}

#[test]
fn two_works_of_a_batch_with_one_key_are_told_apart_and_a_child_follows_its_parent() {
    let mut source = BibSource::parse("@proceedings{oslo, title = {Oslo papers}, year = 1999}\n");
    let batch = "@inproceedings{roe1981, title = {Approximate Riemann solvers}, crossref = {oslo}}\n\
        @misc{roe1981, title = {Characteristic waves}}\n\
        @misc{, author = {Roe, P. L.}, title = {Shocks}, year = 1981}\n\
        @proceedings{oslo, title = {Oslo lectures}, year = 2003}\n";
    let report = source.import(batch, &KeyRule::default()).expect("BibTeX imports");
    assert_eq!(report.added, ["roe1981", "roe1981characteristic", "roe1981shocks", "oslolectures"]);
    let renamed = [("roe1981", "roe1981characteristic"), ("oslo", "oslolectures")];
    assert_eq!(report.renamed, renamed.map(|(had, has)| (had.to_string(), has.to_string())));
    assert_eq!(source.entry("roe1981").expect("added").get("crossref"), Some("oslolectures"));
    assert_eq!(source.entry("oslo").expect("kept").get("title"), Some("Oslo papers"));
}

#[test]
fn a_title_written_with_a_command_is_the_same_title() {
    let mut source = BibSource::parse("@book{knuth, title = {The {\\TeX}book}}\n");
    let report = source.import("@book{knuth1984, title = {The TeXbook}}", &KeyRule::default()).expect("read");
    assert_eq!((report.added.len(), report.duplicates.len()), (0, 1), "{report:?}");
}

#[test]
fn csl_json_is_imported_as_entries() {
    let json = r#"[{"id":"smith2020","type":"article-journal","title":"A study","author":[{"family":"Smith","given":"Jo"}],
        "container-title":"J. Things","issued":{"date-parts":[[2020,5]]},"DOI":"10.2/y","page":"1-9"}]"#;
    let mut source = BibSource::default();
    let report = source.import(json, &KeyRule::default()).expect("CSL-JSON imports");
    assert_eq!(report.added, ["smith2020"]);
    let entry = source.entry("smith2020").expect("added");
    assert_eq!(
        (entry.kind.as_str(), entry.get("journal"), entry.get("pages")),
        ("article", Some("J. Things"), Some("1--9"))
    );
    assert_eq!(entry.get("author"), Some("Smith, Jo"));
    assert!(matches!(BibSource::default().import("[1, 2", &KeyRule::default()), Err(BibError::NotCsl(_))));
}

#[test]
fn an_unclosed_entry_and_an_at_sign_in_text_stay_as_they_were() {
    let text = "mail me: a@b.org\n@article{broken, title = {never closed\n@misc{ok, title = {Fine}}\n";
    let mut source = BibSource::parse(text);
    assert_eq!(source.entries().map(|entry| entry.key.as_str()).collect::<Vec<_>>(), ["ok"]);
    assert!(source.remove("ok"));
    assert!(source.text().starts_with("mail me: a@b.org\n@article{broken"));
}

#[test]
fn an_entry_without_trailing_comma_keeps_that_way_after_a_change() {
    let mut source = BibSource::parse("@misc{a,\n  title = {A},\n  year = 2000\n}\n");
    let mut entry = source.entry("a").cloned().expect("there");
    entry.set("title", "B");
    source.put(Some("a"), entry).expect("valid");
    assert_eq!(source.text(), "@misc{a,\n  title = {B},\n  year = 2000\n}\n");
    assert_eq!(entry_text(&source.text(), "a").lines().count(), 4);
}

proptest::proptest! {
    /// Whatever a file holds, reading it and asking for its text gives it back.
    #[test]
    fn any_text_comes_back_as_it_was(text in "[@a-z{}(),=\"#% \\\\\n\r0-9]{0,120}") {
        proptest::prop_assert_eq!(BibSource::parse(&text).text(), text);
    }
}
