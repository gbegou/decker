//! Tests of the bibliography: BibTeX read and written back with nothing lost. The expected texts
//! date from the first decker: a difference is a change of behavior, to be made on purpose or not
//! at all.

use super::*;

/// A file with a comment, a macro, an entry between braces and one between parentheses.
const SAMPLE: &str = r#"% My references
@string{jfm = "Journal of Fluid Mechanics"}

@Article{lamport1986,
  author  = {Lamport, Leslie and {van der Berg}, Jan},
  title   = "A {LaTeX} title, with \"quotes\"",
  journal = jfm,
  year    = 1986,
  pages   = {1--10}
}

@comment{jabref-meta: databaseType:bibtex;}

@book(knuth1984, title={The {\TeX}book}, author={Donald E. Knuth}, year={1984}, publisher={Addison} # "-Wesley")
"#;

/// An entry with a type and a key and nothing else.
fn bare(kind: &str, key: &str) -> BibEntry {
    BibEntry { kind: kind.into(), key: key.into(), fields: vec![] }
}

#[test]
fn a_file_reads_edits_and_writes_back() {
    let mut bib = BibFile::parse(SAMPLE);
    let keys: Vec<&str> = bib.entries().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["lamport1986", "knuth1984"]);
    let lamport = bib.entry("lamport1986").unwrap();
    assert_eq!(lamport.kind, "article");
    assert_eq!(lamport.get("title"), Some(r#"A {LaTeX} title, with \"quotes\""#));
    let journal = lamport.fields.iter().find(|f| f.name == "journal").unwrap();
    assert!(journal.raw && journal.value == "jfm", "a macro stays a macro");
    assert_eq!(lamport.first_author(), "Lamport");
    let knuth = bib.entry("knuth1984").unwrap();
    assert_eq!(knuth.first_author(), "Knuth");
    assert_eq!(knuth.suggested_key(), "knuth1984");
    assert!(knuth.fields.iter().any(|f| f.name == "publisher" && f.raw), "a concatenation is kept as written");
    // What is not an entry survives a round trip.
    let written = bib.write();
    assert!(written
        .starts_with("% My references\n@string{jfm = \"Journal of Fluid Mechanics\"}\n\n@article{lamport1986,\n"));
    assert!(written.contains("@comment{jabref-meta: databaseType:bibtex;}"));
    assert!(written.contains("  journal = jfm,\n") && written.contains("  year    = 1986,\n"));
    assert_eq!(BibFile::parse(&written), bib, "{written}");
    // Editing.
    let mut e = bib.entry("knuth1984").unwrap().clone();
    e.set("edition", "2");
    e.key = "knuth".into();
    bib.put(Some("knuth1984"), e).unwrap();
    assert_eq!(bib.entries().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["lamport1986", "knuth"], "in place");
    assert!(bib.put(None, bare("misc", "knuth")).is_err(), "a taken key");
    assert!(bib.put(None, bare("misc", "a b")).is_err());
    let added = bib.merge("@misc{knuth, title={Other}}\n@article{, author={Doe, Jane}, year={2020}}");
    assert_eq!(added, ["knutha", "doe2020"]);
    assert!(bib.remove("knutha") && !bib.remove("nothing"));
}

#[test]
fn what_is_not_an_entry_is_kept_and_hides_no_entry() {
    // An entry that never closes, text with an `@`, an entry without fields, then a good one.
    let text = "Contact: me@example.org\n\n@article{broken, title = {never closed\n\n@misc{bare}\n\n@book{good, title = {Fine}, year = 2001}\n";
    let bib = BibFile::parse(text);
    let keys: Vec<&str> = bib.entries().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["bare", "good"]);
    let written = bib.write();
    assert!(written.contains("me@example.org") && written.contains("@article{broken, title = {never closed"));
    assert_eq!(BibFile::parse(&written), bib, "{written}");
    // Nothing to read: nothing, and a file of one line.
    assert_eq!(BibFile::parse("").items, []);
    assert_eq!(BibFile::parse("").write(), "\n");
    for garbage in ["@", "@article", "@article{", "@article{k,", "@article{k, a", "@article{k, a =", "@a{k, a = {é"] {
        let bib = BibFile::parse(garbage);
        assert_eq!(bib.entries().count(), 0, "{garbage}");
        assert_eq!(bib.write().trim(), garbage, "kept as written");
    }
}

#[test]
fn a_key_is_never_used_twice_by_an_edit() {
    // The same key twice is reported, and a merge never makes one.
    let mut twice = BibFile::parse("@misc{a, title={1}}\n@misc{a, title={2}}\n");
    assert_eq!(twice.problems(), [BibProblem { key: "a".to_string(), message: "the key is used twice".to_string() }]);
    assert_eq!(twice.merge("@misc{a, title={3}}"), ["aa"]);
    // An entry is replaced under its own key, and an unknown `old` adds it.
    twice.put(Some("aa"), bare(" Misc ", "aa")).unwrap();
    twice.put(Some("nothing"), bare(" Misc ", "zz")).unwrap();
    assert_eq!(twice.entry("zz").unwrap().kind, "misc");
    assert_eq!(twice.put(None, bare(" ", "yy")), Err(BibError::NoType), "an entry needs a type");
    assert!(twice.put(None, bare(" Misc ", "")).is_err());
}

#[test]
fn problems_name_missing_fields() {
    let bib = BibFile::parse("@article{a, title={T}, author={X}, date={2020}}\n@book{b, editor={E}, title={T}}");
    let problems: Vec<(String, String)> = bib.problems().into_iter().map(|p| (p.key, p.message)).collect();
    assert_eq!(
        problems,
        [
            ("a".to_string(), "journal is missing".to_string()),
            ("b".to_string(), "publisher is missing".to_string()),
            ("b".to_string(), "year is missing".to_string())
        ]
    );
}

#[test]
fn the_messages_of_the_errors_say_what_the_old_ones_said() {
    let mut bib = BibFile::parse("@misc{a}");
    let message = |result: Result<(), BibError>| result.unwrap_err().to_string();
    assert_eq!(
        message(bib.put(None, bare("misc", "a b"))),
        "\"a b\" is not a usable key: no space, comma, brace or quote"
    );
    assert_eq!(message(bib.put(None, bare("misc", "a"))), "the key a is already used");
    assert_eq!(message(bib.put(None, bare("", "b"))), "an entry needs a type");
}
