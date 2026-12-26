//! Tests of the bibliography: BibTeX read, and what a change may put in it. That a file comes back
//! byte for byte is in `tests/lossless.rs`.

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

/// The keys of a text, in order.
fn keys(text: &str) -> Vec<String> {
    BibFile::parse(text).entries().map(|entry| entry.key.clone()).collect()
}

#[test]
fn the_entries_of_a_file_are_read_with_their_fields() {
    let bib = BibFile::parse(SAMPLE);
    assert_eq!(keys(SAMPLE), ["lamport1986", "knuth1984"]);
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
}

#[test]
fn what_is_not_an_entry_is_kept_and_hides_no_entry() {
    // An entry that never closes, text with an `@`, an entry without fields, then a good one.
    let text = "Contact: me@example.org\n\n@article{broken, title = {never closed\n\n@misc{bare}\n\n@book{good, title = {Fine}, year = 2001}\n";
    assert_eq!(keys(text), ["bare", "good"]);
    assert_eq!(BibSource::parse(text).text(), text);
    for garbage in ["", "@", "@article", "@article{", "@article{k,", "@article{k, a", "@article{k, a =", "@a{k, a = {é"]
    {
        assert!(keys(garbage).is_empty(), "{garbage}");
        assert_eq!(BibSource::parse(garbage).text(), garbage, "kept as written");
    }
}

#[test]
fn an_entry_is_put_under_its_own_key_or_at_the_end() {
    let mut bib = BibSource::parse("@misc{a, title={1}}\n@misc{b, title={2}}\n");
    bib.put(Some("a"), bare(" Misc ", " c ")).unwrap();
    bib.put(Some("nothing"), bare("Book", "z")).unwrap();
    let entries: Vec<(&str, &str)> = bib.entries().map(|entry| (entry.key.as_str(), entry.kind.as_str())).collect();
    assert_eq!(entries, [("c", "misc"), ("b", "misc"), ("z", "book")]);
}

#[test]
fn what_an_entry_lacks_is_told() {
    let bib = BibFile::parse("@article{a, title={T}, author={X}, date={2020}}\n@book{b, editor={E}, title={T}}");
    let missing = |key: &str| bib.entry(key).unwrap().missing();
    assert_eq!(missing("a"), ["journal"]);
    assert_eq!(missing("b"), ["publisher", "year"]);
}

#[test]
fn a_change_that_is_refused_says_why() {
    let mut bib = BibSource::parse("@misc{a}");
    let message = |result: Result<(), BibError>| result.unwrap_err().to_string();
    assert_eq!(
        message(bib.put(None, bare("misc", "a b"))),
        "\"a b\" is not a usable key: no space, comma, brace or quote"
    );
    assert!(bib.put(None, bare("misc", "")).is_err());
    assert_eq!(message(bib.put(None, bare("misc", "a"))), "the key a is already used");
    assert_eq!(message(bib.put(None, bare(" ", "b"))), "an entry needs a type");
}
