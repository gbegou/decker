//! The files of the entries of a library: attached, missing and found again, stored in one folder under
//! the names of a pattern, dropped by the hundred.

use std::path::{Path, PathBuf};

use decker_science::bib::{AttachedFile, FILE_PATTERNS};
use decker_session::{
    BibChange, BibEntryField, FieldProposal, FileRule, FileState, Filing, OpenLibrary, ProposalAnswer, ProposalKind,
    Proposals, Settings, Taking,
};

use crate::manager::{library, pdf, read};

/// A library with two entries, one with a file that is not there.
const TEXT: &str = "@article{roe,\n  author = {Roe, Anna},\n  title = {Tides over a ridge},\n  year = {2001},\n  doi = \
                    {10.5555/x},\n  file = {:D\\:\\\\papers\\\\gone.pdf:PDF},\n}\n\n@book{poe,\n  title = {Waves},\n}\n";

/// Where a library keeps its files.
fn rule(name: &str, moves: bool) -> FileRule {
    FileRule { kept: true, name: name.into(), moves, ..FileRule::default() }
}

/// Makes a choice for the library of [`library`].
fn choose(place: &Path, rule: &FileRule) {
    Settings::at(Some(place.join("settings"))).set_file_rule(rule).expect("kept");
}

/// Writes a file that comes from elsewhere, the folder of downloads.
fn download(place: &Path, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
    let path = place.join("downloads").join(name);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    std::fs::write(&path, bytes).expect("written");
    path
}

/// The paths an entry has.
fn paths(open: &OpenLibrary, key: &str) -> Vec<String> {
    open.files_of(key).expect("an entry").files.into_iter().map(|row| row.file.path).collect()
}

/// What decker does of files that the entries have.
fn states(open: &OpenLibrary, key: &str) -> Vec<FileState> {
    open.files_of(key).expect("an entry").files.into_iter().map(|row| row.state).collect()
}

#[test]
fn any_file_is_attached_described_and_removed_and_stays_on_the_disk() {
    let (mut open, place, path) = library(TEXT);
    let data = place.path().join("data").join("runs.xlsx");
    std::fs::create_dir_all(data.parent().expect("a folder")).expect("made");
    std::fs::write(&data, "numbers").expect("written");
    let script = download(place.path(), "plot.py", "print()");
    assert_eq!(open.attach("poe", &data), Ok(Taking::Joined));
    assert_eq!(open.attach("poe", &script), Ok(Taking::Joined));
    assert_eq!(open.attach("poe", &data), Ok(Taking::Same));
    // Both are in the folder of the library or under it: they move with it.
    assert_eq!(paths(&open, "poe"), ["data/runs.xlsx", "downloads/plot.py"]);
    assert_eq!(states(&open, "poe"), [FileState::Opens, FileState::Shown], "a program is never opened");
    let file = AttachedFile { name: "The runs: all".into(), ..AttachedFile::at("data/runs.xlsx") };
    let change = BibChange::ChangeFile { key: "poe".into(), path: "data/runs.xlsx".into(), file };
    open.change_bib_entries(change).expect("described");
    assert!(read(&path).contains("file = {The runs\\: all:data/runs.xlsx:Excel 2007+;"), "{}", read(&path));
    open.change_bib_entries(BibChange::Detach { key: "poe".into(), path: "data/runs.xlsx".into() }).expect("removed");
    assert_eq!(open.state().undo.as_deref(), Some("Remove file"));
    assert_eq!(paths(&open, "poe"), ["downloads/plot.py"]);
    assert!(data.is_file());
    assert!(open.attach("poe", &place.path().join("nothing.pdf")).is_err());
}

#[test]
fn a_file_that_is_missing_stays_named_until_the_person_says_where_it_is() {
    let (mut open, place, _) = library(TEXT);
    assert_eq!(states(&open, "roe"), [FileState::Missing]);
    let written = paths(&open, "roe").remove(0);
    assert_eq!(written, "D:\\papers\\gone.pdf");
    assert!(open.attached_at("roe", &written).expect_err("gone").contains("Locate…"));
    let found = download(place.path(), "found.pdf", "x");
    open.locate("roe", &written, &found).expect("found");
    assert_eq!(paths(&open, "roe"), ["downloads/found.pdf"]);
    // Windows may write a folder in two ways: `RUNNER~1` and `runneradmin`.
    let whole = |path: &Path| path.canonicalize().expect("there");
    assert_eq!(whole(&open.attached_at("roe", "downloads/found.pdf").expect("there")), whole(&found));
    assert!(open.attached_at("roe", "settings/settings.toml").is_err(), "only what the entry has");
}

#[test]
fn a_file_outside_the_folder_of_the_library_is_written_as_the_person_gave_it() {
    let (mut open, _place, path) = library(TEXT);
    let elsewhere = tempfile::tempdir().expect("a folder");
    let file = download(elsewhere.path(), "far.pdf", "x");
    open.attach("poe", &file).expect("attached");
    // Not the form Windows gives to programs, `\\?\C:\…`, nor a short name made long.
    assert_eq!(paths(&open, "poe"), [file.display().to_string()]);
    assert_eq!(open.attached_at("poe", &file.display().to_string()), Ok(file));
    assert!(!read(&path).contains('?'));
}

#[test]
fn a_dropped_file_is_stored_under_the_name_of_the_pattern() {
    let (mut open, place, _) = library(TEXT);
    choose(place.path(), &FileRule { subfolder: "[year]".into(), ..rule(FILE_PATTERNS[1], false) });
    let first = download(place.path(), "s41586.pdf", "one");
    let other = download(place.path(), "notes.pdf", "two");
    assert_eq!(open.attach("roe", &first), Ok(Taking::Joined));
    assert_eq!(open.attach("roe", &other), Ok(Taking::Joined));
    let named = "papers/2001/2001_Roe_Tides_over_a_ridge";
    assert_eq!(paths(&open, "roe")[1..], [format!("{named}.pdf"), format!("{named}-2.pdf")]);
    assert_eq!(read(&place.path().join(format!("{named}-2.pdf"))), "two", "nothing is written over");
    assert!(first.is_file(), "a copy leaves the original");
    // The same bytes under another name are not stored again.
    let again = download(place.path(), "s41586 (1).pdf", "one");
    assert_eq!(open.attach("roe", &again), Ok(Taking::Same));
    // Undo takes the file off the entry; the copy stays.
    assert!(open.step(true).expect("undone"));
    assert_eq!(paths(&open, "roe").len(), 2);
    assert!(place.path().join(format!("{named}-2.pdf")).is_file() && other.is_file());
}

#[test]
fn a_file_that_was_moved_goes_back_with_undo() {
    let (mut open, place, _) = library(TEXT);
    choose(place.path(), &rule("[key]", true));
    let file = download(place.path(), "a.pdf", "one");
    let stored = place.path().join("papers").join("poe.pdf");
    open.attach("poe", &file).expect("attached");
    assert!(!file.exists() && stored.is_file());
    open.step(true).expect("undone");
    assert!(file.is_file() && !stored.exists());
    open.step(false).expect("done again");
    assert!(!file.exists() && stored.is_file());
    // Somebody put another file where it was: nothing is lost, and nothing changes.
    let other = download(place.path(), "a.pdf", "other");
    let why = open.step(true).expect_err("no room");
    assert!(why.contains("another file with this name"), "{why}");
    assert_eq!((read(&other).as_str(), read(&stored).as_str()), ("other", "one"));
    assert_eq!(paths(&open, "poe"), ["papers/poe.pdf"]);
}

#[test]
fn an_entry_is_as_it_was_when_its_file_cannot_be_stored() {
    let (mut open, place, path) = library(TEXT);
    // A file has the name of the folder.
    std::fs::write(place.path().join("papers"), "no folder").expect("written");
    choose(place.path(), &rule("[key]", true));
    let file = download(place.path(), "a.pdf", "one");
    let why = open.attach("poe", &file).expect_err("no folder");
    assert!(why.contains("Could not save"), "{why}");
    assert!(file.is_file());
    assert_eq!(read(&path), TEXT);
}

#[test]
fn files_are_stored_and_renamed_later_for_the_entries_chosen_as_one_step() {
    let (mut open, place, path) = library(TEXT);
    let (one, two) = (download(place.path(), "a.pdf", "one"), download(place.path(), "b.pdf", "two"));
    open.attach("roe", &one).expect("attached");
    open.attach("poe", &two).expect("attached");
    open.attach("poe", &one).expect("a file of two entries");
    let before = read(&path);
    choose(place.path(), &rule("[key]", true));
    let keys = ["roe".to_string(), "poe".to_string()];
    let plan = open.file_plan(&keys, Filing::Store).expect("a plan");
    assert_eq!(plan.missing, 1);
    let moves = [("downloads/a.pdf", "papers/roe.pdf"), ("downloads/b.pdf", "papers/poe.pdf")];
    assert_eq!(plan.moves, moves.map(|(from, to)| (from.to_string(), to.to_string())));
    assert_eq!(read(&path), before, "a plan changes nothing");
    let filed = open.file_away(&keys, Filing::Store).expect("stored");
    assert_eq!((filed.count, filed.failed.len()), (2, 0));
    assert_eq!(open.state().undo.as_deref(), Some("Store files"));
    assert_eq!(paths(&open, "poe"), ["papers/poe.pdf", "papers/roe.pdf"], "both entries follow the file");
    // The key of an entry changed: its file keeps its name until the person asks.
    open.change_bib_entries(BibChange::Rename { key: "poe".into(), new_key: "poe1845".into() }).expect("renamed");
    let keys = ["roe".to_string(), "poe1845".to_string()];
    assert_eq!(open.file_plan(&keys, Filing::Rename).expect("a plan").moves.len(), 1);
    open.file_away(&keys, Filing::Rename).expect("renamed");
    assert_eq!(paths(&open, "poe1845"), ["papers/poe1845.pdf", "papers/roe.pdf"]);
    assert!(!place.path().join("papers").join("poe.pdf").exists());
    for _ in 0..3 {
        assert!(open.step(true).expect("undone"));
    }
    assert_eq!(read(&path), before);
    assert!(one.is_file() && two.is_file());
}

#[test]
fn many_files_dropped_at_once_are_one_step() {
    let (mut open, place, path) = library(TEXT);
    choose(place.path(), &rule(FILE_PATTERNS[1], false));
    let paper = |title: &str, doi: &str| pdf(title, "Anna Roe", &[title, doi, "We measure."]);
    let files = [
        download(place.path(), "1.pdf", paper("Storms at sea", "doi:10.5555/one")),
        download(place.path(), "2.pdf", paper("Storms at sea", "doi:10.5555/one")),
        download(place.path(), "3.pdf", "not a PDF"),
        download(place.path(), "4.pdf", paper("Calm at sea", "no number")),
        download(place.path(), "5.pdf", paper("The ridge", "doi:10.5555/x")),
        download(place.path(), "6.pdf", paper("Calm at sea", "no number, again")),
    ];
    assert_eq!(OpenLibrary::pdfs_in(&place.path().join("downloads")).expect("read").len(), 6);
    let takes: Vec<_> = files.iter().map(|file| open.together(Some(7), |open| open.take_pdf(file))).collect();
    let how = |rank: usize| takes[rank].as_ref().map(|one| (one.how, one.identified)).ok();
    assert_eq!(how(0), Some((Taking::New, true)));
    assert_eq!(how(1), Some((Taking::Same, true)), "the same file twice");
    assert!(takes[2].as_ref().is_err_and(|why| why.contains("3.pdf")), "{:?}", takes[2]);
    assert_eq!(how(3), Some((Taking::New, false)));
    assert_eq!(how(4), Some((Taking::Joined, true)), "it is an entry there was");
    assert_eq!(how(5), Some((Taking::Joined, true)), "the same title and author");
    let stored = |name: &str| place.path().join("papers").join(name).is_file();
    assert!(stored("undated_Roe_Calm_at_sea.pdf") && stored("undated_Roe_Calm_at_sea-2.pdf"));
    assert!(stored("undated_Roe_Storms_at_sea.pdf") && stored("2001_Roe_Tides_over_a_ridge.pdf"));
    // One undo for all, and what the person does next is a step of its own.
    open.change_bib_entries(BibChange::SetSummary { key: "roe".into(), text: "Read.".into() }).expect("written");
    assert_eq!(open.bib_entries_view().entries.len(), 4);
    assert!(open.step(true).expect("undone"));
    assert_eq!(open.bib_entries_view().entries.len(), 4);
    assert!(open.step(true).expect("undone"));
    assert_eq!(read(&path), TEXT);
    assert!(stored("undated_Roe_Calm_at_sea.pdf"), "a copied file stays");
    assert!(!open.step(true).expect("nothing left"));
}

/// Proposes a PDF for an entry, or as a new one, and gives the number of the proposal.
fn propose(open: &OpenLibrary, settings: &Settings, key: Option<&str>, file: &Path) -> u64 {
    let value = open.with_file(key, file);
    let fields = vec![FieldProposal { name: "file".into(), now: String::new(), value }];
    let what = ProposalKind::Entry { key: key.map(str::to_string), new_key: None, kind: None, fields };
    Proposals::of(settings, open.path()).add("Helper", "", what).expect("kept")
}

/// What the person takes of a proposal: these fields, and this key.
fn taken(key: Option<&str>, fields: &[(&str, &str)]) -> ProposalAnswer {
    let field =
        |(name, value): &(&str, &str)| BibEntryField { name: (*name).into(), value: (*value).into(), raw: false };
    ProposalAnswer::Fields { kind: None, key: key.map(str::to_string), fields: fields.iter().map(field).collect() }
}

#[test]
fn a_pdf_an_assistant_proposes_is_stored_by_the_pattern_once_it_is_taken() {
    let (mut open, place, path) = library(TEXT);
    let settings = Settings::at(Some(place.path().join("settings")));
    let paper = download(place.path(), "1-s2.0.pdf", "one");
    // Without a folder the file stays where it is.
    let id = propose(&open, &settings, Some("poe"), &paper);
    open.answer(&settings, id, taken(None, &[("file", ":downloads/1-s2.0.pdf:PDF")])).expect("taken");
    assert_eq!(paths(&open, "poe"), ["downloads/1-s2.0.pdf"]);
    open.step(true).expect("undone");

    choose(place.path(), &rule("[key]", true));
    let id = propose(&open, &settings, Some("roe"), &paper);
    assert!(paper.is_file(), "nothing is moved before the person says so");
    let value = open.with_file(Some("roe"), &paper);
    // The key is taken too: the name of the file is made of the new one.
    open.answer(&settings, id, taken(Some("roe2001"), &[("file", &value)])).expect("taken");
    let stored = place.path().join("papers").join("roe2001.pdf");
    assert_eq!(paths(&open, "roe2001"), ["D:\\papers\\gone.pdf", "papers/roe2001.pdf"], "the missing one stays named");
    assert!(stored.is_file() && !paper.exists());
    open.step(true).expect("undone");
    assert!(paper.is_file() && !stored.exists());
    assert_eq!(read(&path), TEXT);

    // A new entry, and an answer that cannot be written: the file is where it was, and the proposal waits.
    let id = propose(&open, &settings, None, &paper);
    let new = [("title", "Bores"), ("file", ":downloads/1-s2.0.pdf:PDF")];
    let refused = propose(&open, &settings, Some("roe"), &paper);
    assert!(open.answer(&settings, refused, taken(Some("poe"), &[("file", &value)])).is_err(), "the key is another's");
    assert!(paper.is_file() && !place.path().join("papers").join("poe.pdf").exists());
    assert_eq!(open.proposals(&settings).len(), 2);
    let key = open.answer(&settings, id, taken(Some("bores"), &new)).expect("taken").expect("an entry").key;
    assert_eq!((key.as_str(), paths(&open, "bores")), ("bores", vec!["papers/bores.pdf".to_string()]));
}
