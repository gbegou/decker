//! A library open by itself: changes saved at once, undo, what other programs write, PDF files,
//! proposals.

use std::path::{Path, PathBuf};

use decker_science::bib::{KeyClash, KeyRule};
use decker_session::{
    Added, BibChange, BibEntryEdit, BibEntryField, ExportForm, FieldProposal, LibraryKind, NotationChange, OpenLibrary,
    ProposalAnswer, ProposalKind, Proposals, Settings, Taking,
};

/// A library as another program left it.
const TEXT: &str = "% mine\n@string{jmu = {J. Made Up}}\n\n@article{roe, title = {Tides}, author = {Roe, Anna}, \
journal = jmu, year = 2001, comment = {Good.}}\n\n@article{poe, title = {Waves}, author = {Poe, Bo}, \
journal = {B}, year = 2002, crossref = {roe}}\n";

/// A library file with this text, in a folder of its own.
pub(crate) fn library(text: impl AsRef<[u8]>) -> (OpenLibrary, tempfile::TempDir, PathBuf) {
    let place = tempfile::tempdir().expect("a folder");
    let path = place.path().join("all.bib");
    std::fs::write(&path, text).expect("written");
    let mut open = OpenLibrary::open(&path, LibraryKind::Bibliography).expect("opened");
    // Choices of the test's own: none is made at first.
    open.use_settings(Settings::at(Some(place.path().join("settings"))));
    (open, place, path)
}

/// What a file holds.
pub(crate) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("read")
}

/// A summary written for an entry.
fn summary(key: &str, text: &str) -> BibChange {
    BibChange::SetSummary { key: key.into(), text: text.into() }
}

/// A PDF of one page with these lines, and a title and an author of its own.
pub(crate) fn pdf(title: &str, author: &str, lines: &[&str]) -> Vec<u8> {
    let shown: String = lines.iter().map(|line| format!("({line}) Tj T* ")).collect();
    let content = format!("BT /F1 12 Tf 72 700 Td 14 TL {shown}ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        format!("<< /Title ({title}) /Author ({author}) >>"),
    ];
    let mut text = "%PDF-1.4\n".to_string();
    let mut places = Vec::new();
    for (rank, object) in objects.iter().enumerate() {
        places.push(text.len());
        text.push_str(&format!("{} 0 obj\n{object}\nendobj\n", rank + 1));
    }
    let start = text.len();
    text.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    places.iter().for_each(|place| text.push_str(&format!("{place:010} 00000 n \n")));
    text.push_str(&format!("trailer << /Size 7 /Root 1 0 R /Info 6 0 R >>\nstartxref\n{start}\n%%EOF\n"));
    text.into_bytes()
}

#[test]
fn a_change_is_saved_at_once_and_undone_and_the_rest_stays() {
    let (mut open, _place, path) = library(TEXT);
    open.change_bib_entries(summary("roe", "Better *now*, é.")).expect("changed");
    assert!(read(&path).contains("comment = {Better *now*, é.}"));
    assert_eq!(open.state().undo.as_deref(), Some("Change summary"));
    assert!(open.step(true).expect("undone"));
    assert_eq!(read(&path), TEXT);
    assert!(open.step(false).expect("done again"));
    assert!(read(&path).contains("Better *now*"));
    open.step(true).expect("undone");
    assert!(!open.step(true).expect("nothing left"));
}

#[test]
fn what_another_program_writes_is_kept_and_noticed() {
    let (mut open, _place, path) = library(TEXT);
    assert!(!open.look());
    let theirs = format!("{TEXT}\n@misc{{new, title = {{From elsewhere}}}}\n");
    std::fs::write(&path, &theirs).expect("written");
    // No look before: the change itself reads the file again.
    open.change_bib_entries(BibChange::Remove { key: "poe".into() }).expect("changed");
    assert!(read(&path).contains("From elsewhere") && !read(&path).contains("Waves"));
    std::fs::write(&path, &theirs).expect("written");
    assert!(open.look());
    assert_eq!(open.state().undo, None, "a step made before somebody else's is not undone");
    std::fs::remove_file(&path).expect("removed");
    assert!(open.look());
    assert!(open.state().error.is_some());
    assert!(open.change_bib_entries(summary("roe", "x")).is_err(), "a file that is gone is not made again");
    std::fs::write(&path, &theirs).expect("written");
    assert!(open.look());
    assert_eq!(open.state().error, None);
}

#[test]
fn what_another_program_writes_in_the_same_tick_is_kept_too() {
    let (mut open, _place, path) = library(TEXT);
    open.change_bib_entries(summary("roe", "one")).expect("changed");
    let date = std::fs::metadata(&path).and_then(|there| there.modified()).expect("a date");
    std::fs::write(&path, read(&path).replace("comment = {one}", "comment = {two}")).expect("written");
    std::fs::File::options().write(true).open(&path).and_then(|file| file.set_modified(date)).expect("dated");
    open.change_bib_entries(BibChange::Remove { key: "poe".into() }).expect("changed");
    assert!(read(&path).contains("comment = {two}") && !read(&path).contains("Waves"));
}

#[test]
fn an_old_file_stays_in_its_encoding() {
    let (mut open, _place, path) = library(b"@misc{a, title = {Caf\xe9}, note = {x}}\r\n");
    assert_eq!(open.bib_entries_view().entries[0].title, "Café");
    assert!(open.state().old_encoding);
    open.change_bib_entries(summary("a", "Très bien")).expect("changed");
    let bytes = std::fs::read(&path).expect("read");
    assert!(bytes.windows(4).any(|part| part == b"Tr\xe8s") && bytes.windows(4).any(|part| part == b"Caf\xe9"));
    let before = bytes;
    assert!(open.change_bib_entries(summary("a", "γ")).is_err());
    assert_eq!(std::fs::read(&path).expect("read"), before);
    assert_eq!(open.bib_entries_view().entries[0].summary, "Très bien", "what is shown is what the file holds");
}

#[test]
fn records_of_one_work_are_merged_and_keys_made_alike() {
    let (mut open, _place, _) = library(
        "@article{a, title = {Tides}, author = {Roe, A}, year = 2001}\n@misc{b, title = {tides}, doi = {10.1/x}}\n\
         @misc{c, title = {Other}, crossref = {b}}\n",
    );
    assert_eq!(open.bib_entries_view().duplicates, [["a", "b"]]);
    let field = |name: &str, value: &str| BibEntryField { name: name.into(), value: value.into(), raw: false };
    let fields =
        vec![field("title", "Tides"), field("author", "Roe, A"), field("year", "2001"), field("doi", "10.1/x")];
    let entry = BibEntryEdit { kind: "article".into(), key: "a".into(), fields };
    open.change_bib_entries(BibChange::Merge { into: "a".into(), from: vec!["b".into()], entry }).expect("merged");
    assert_eq!(open.bib_entries_view().entries.len(), 2);
    let change = BibChange::MakeKeys { keys: vec!["a".into(), "c".into()] };
    let done = open.change_bib_entries(change).expect("renamed");
    assert_eq!((done.count, done.key.as_deref()), (2, Some("roe2001tides")));
    assert_eq!(done.renamed, [("a", "roe2001tides"), ("c", "other")].map(pair));
}

/// A pair of keys.
fn pair((from, to): (&str, &str)) -> (String, String) {
    (from.into(), to.into())
}

#[test]
fn the_one_that_comes_is_told_apart_and_both_can_be() {
    let (mut open, place, path) =
        library("@misc{roe1981, title = {Approximate schemes}, author = {Roe, P}, year = 1981}\n");
    let settings = Settings::at(Some(place.path().join("settings")));
    let rule = KeyRule { pattern: "[auth:lower][year]".into(), ..KeyRule::default() };
    settings.set_key_rule(&rule).expect("kept");
    // Written in the form without a key.
    let entry = |title: &str| {
        let field = |name: &str, value: &str| BibEntryField { name: name.into(), value: value.into(), raw: false };
        let fields = vec![field("author", "Roe, P"), field("year", "1981"), field("title", title)];
        BibEntryEdit { kind: "misc".into(), key: String::new(), fields }
    };
    let done =
        open.change_bib_entries(BibChange::Put { old: None, entry: entry("On Riemann solvers") }).expect("added");
    assert_eq!(done.key.as_deref(), Some("roe1981riemann"));
    assert_eq!(done.told_apart, [pair(("roe1981", "roe1981riemann"))]);
    // The same through the fields of a record looked up.
    let added = open.take_fields(None, None, None, entry("Shocks").fields).expect("added");
    assert_eq!(
        added,
        Added { key: "roe1981shocks".into(), how: Taking::New, taken: Some("roe1981".into()), identified: true }
    );
    let done = open.change_bib_entries(BibChange::TellApart { keys: vec!["roe1981".into()] }).expect("renamed");
    assert_eq!(done.renamed, [pair(("roe1981", "roe1981approximate"))]);
    assert!(read(&path).starts_with("@misc{roe1981approximate,"));
    // With letters, for who prefers them; what was told apart by a word is then made again.
    settings.set_key_rule(&KeyRule { clash: KeyClash::Letter, ..rule }).expect("kept");
    let keys = ["roe1981approximate", "roe1981riemann"].map(String::from);
    assert_eq!(
        open.new_keys(&keys).expect("known"),
        [("roe1981approximate", "roe1981"), ("roe1981riemann", "roe1981a")].map(pair)
    );
    assert!(read(&path).contains("roe1981riemann"), "only asked");
}

#[test]
fn a_part_of_a_library_is_exported_without_what_is_the_persons() {
    let (open, place, path) = library(TEXT);
    let text = open.exported(&["poe".into()], ExportForm::Bibtex).expect("exported");
    assert!(text.starts_with("@article{poe"), "{text}");
    assert!(text.contains("@article{roe"), "the entry it refers to comes along: {text}");
    assert!(text.contains("{J. Made Up}") && !text.contains("Good."), "{text}");
    assert!(open.exported(&["roe".into()], ExportForm::BibtexWhole).expect("exported").contains("Good."));
    assert!(open.export(&["roe".into()], ExportForm::Bibtex, &path).is_err(), "never over the library");
    open.export(&["roe".into()], ExportForm::Bibtex, &place.path().join("part.bib")).expect("written");
    assert!(open.exported(&[], ExportForm::LatexTable).is_err());
}

#[test]
fn a_pdf_becomes_an_entry_to_complete_or_joins_the_one_there_is() {
    let (mut open, place, _) = library("");
    let paper = place.path().join("papers").join("a paper.pdf");
    std::fs::create_dir_all(paper.parent().expect("a folder")).expect("made");
    let lines = ["Tides over a ridge", "doi:10.5555/made.up.1", "We measure."];
    std::fs::write(&paper, pdf("Tides over a ridge", "Anna Roe; Bo Poe", &lines)).expect("written");
    let Added { key, how, taken, identified } = open.take_pdf(&paper).expect("taken");
    assert!(how == Taking::New && taken.is_none() && identified);
    let view = open.bib_entries_view();
    let entry = &view.entries[0];
    assert_eq!((entry.key.as_str(), entry.title.as_str()), (key.as_str(), "Tides over a ridge"));
    assert_eq!(entry.attached, ["papers/a paper.pdf"]);
    assert!(entry.missing.contains(&"journal".to_string()), "it is to complete: {:?}", entry.missing);
    assert!(entry.fields.iter().any(|field| field.value == "10.5555/made.up.1"), "{:?}", entry.fields);
    assert_eq!(open.pdf_of(&key).expect("there").file_name(), paper.file_name());
    assert_eq!(
        open.take_pdf(&paper).expect("known"),
        Added { key: key.clone(), how: Taking::Same, taken: None, identified: true }
    );
    assert_eq!(open.bib_entries_view().entries[0].attached.len(), 1);
    let text = decker_session::read_paper(&paper, 1, 5).expect("read");
    assert_eq!((text.pages, text.text.len()), (1, 1));
    assert!(text.text[0].contains("We measure."), "{text:?}");
    assert!(decker_session::read_paper(&paper, 2, 1).is_err());
    std::fs::remove_file(&paper).expect("removed");
    assert!(open.pdf_of(&key).expect_err("gone").contains("moved or deleted"));
}

/// A field proposed.
fn proposed(name: &str, value: &str) -> FieldProposal {
    FieldProposal { name: name.into(), now: String::new(), value: value.into() }
}

#[test]
fn proposals_wait_until_the_person_answers_each() {
    let (mut open, place, path) = library(TEXT);
    let settings = Settings::at(Some(place.path().join("settings")));
    let proposals = Proposals::of(&settings, &path);
    let entry = |key: Option<&str>, fields| ProposalKind::Entry {
        key: key.map(str::to_string),
        new_key: None,
        kind: None,
        fields,
    };
    let first = proposals.add("Helper", "", entry(Some("roe"), vec![proposed("title", "Tides at sea")])).expect("kept");
    let fields = vec![proposed("comment", "The *point*. See [@poe]."), proposed("volume", "3")];
    assert_eq!(proposals.add("Helper", "Read it.", entry(Some("roe"), fields)).expect("joined"), first);
    let second = proposals.add("Helper", "", entry(None, vec![proposed("title", "New")])).expect("kept");
    proposals.add("Helper", "", entry(Some("gone"), vec![])).expect("kept");
    let waiting = open.proposals(&settings);
    assert_eq!(waiting.len(), 2, "one about an entry that is gone is not shown");
    let ProposalKind::Entry { fields, .. } = &waiting[0].what else { panic!("an entry") };
    assert_eq!(fields.iter().map(|field| field.now.as_str()).collect::<Vec<_>>(), ["Tides", "Good.", ""]);
    // The person takes the summary, changed, and leaves the title.
    let fields = vec![BibEntryField { name: "comment".into(), value: "My words. [@poe]".into(), raw: false }];
    open.answer(&settings, first, ProposalAnswer::Fields { kind: None, key: None, fields }).expect("taken");
    let text = read(&path);
    assert!(text.contains("My words. [@poe]") && text.contains("title = {Tides}"), "{text}");
    open.answer(&settings, second, ProposalAnswer::Dismiss).expect("dismissed");
    assert!(open.proposals(&settings).is_empty());
    assert!(open.answer(&settings, first, ProposalAnswer::Dismiss).is_err());
}

#[test]
fn a_notation_file_is_changed_undone_and_exported() {
    let place = tempfile::tempdir().expect("a folder");
    let path = place.path().join("all.toml");
    OpenLibrary::create(&path, LibraryKind::Notations).expect("made");
    assert!(OpenLibrary::create(&path, LibraryKind::Notations).is_err(), "nothing is written over");
    let text = "# mine\nlanguages = [\"en\"]\n[notations.speed]\nsymbol = 'u'\ndescription = 'Speed'\nunits = 'm/s'\n\
                [notations.energy]\nsymbol = 'u'\ndescription = 'Energy'\n[acronyms.piv]\nshort = 'PIV'\nlong = 'velocimetry'\n";
    std::fs::write(&path, text).expect("written");
    let mut open = OpenLibrary::open(&path, LibraryKind::Notations).expect("opened");
    assert_eq!(open.notations_view().conflicts, [["speed", "energy"]]);
    open.change_notations(NotationChange::Remove { name: "energy".into() }).expect("changed");
    assert!(open.notations_view().conflicts.is_empty() && read(&path).contains("# mine"));
    open.step(true).expect("undone");
    assert_eq!(read(&path), text);
    let names = ["speed".to_string(), "piv".to_string()];
    let table = open.exported(&names, ExportForm::LatexTable).expect("exported");
    assert!(table.contains("  $u$ & Speed & m/s \\\\\n  PIV & velocimetry &  \\\\"), "{table}");
    let latex = open.exported(&names, ExportForm::LatexPreamble).expect("exported");
    assert!(latex.contains("\\newcommand{\\speed}") && !latex.contains("energy"), "{latex}");
    assert!(open.exported(&names, ExportForm::TypstModule).expect("exported").contains("#let speed"));
    assert!(OpenLibrary::open(&place.path().join("none.toml"), LibraryKind::Notations).is_err());
}

#[test]
fn several_entries_are_changed_in_one_step() {
    let (mut open, place, path) = library(TEXT);
    let keys: Vec<String> = open.bib_entries_view().entries.iter().map(|entry| entry.key.clone()).collect();
    let change = BibChange::AddKeyword { keys: keys.clone(), keyword: "To Read".into() };
    assert_eq!(open.change_bib_entries(change.clone()).expect("added").count, keys.len());
    assert!(open.bib_entries_view().entries.iter().all(|entry| entry.keywords.contains(&"To Read".to_string())));
    assert_eq!(open.change_bib_entries(change).expect("added").count, 0, "a keyword is not added twice");
    assert_eq!(
        open.change_bib_entries(BibChange::RemoveMany { keys: keys.clone() }).expect("deleted").count,
        keys.len()
    );
    assert!(open.bib_entries_view().entries.is_empty());
    assert!(open.step(true).expect("undone"));
    assert_eq!(open.bib_entries_view().entries.len(), keys.len());
    assert!(open.change_bib_entries(BibChange::RemoveMany { keys: vec!["none".into()] }).is_err());

    assert!(decker_session::read_references(&path).expect("read").contains("@"));
    let other = place.path().join("a.toml");
    std::fs::write(&other, "x").expect("written");
    assert!(decker_session::read_references(&other).is_err());
}
