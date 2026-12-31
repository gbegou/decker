//! Questions picked from a bank, and the exam they go in.

use decker_session::{create_exam, CopyOf};

use super::values::with_files;
use super::*;

/// A bank whose first question uses everything a folder has.
const BANK: &str = "+++\nbibliography = [\"refs.bib\"]\n+++\n\n# Pipes\n\n\
    ::: {.exercise #exr:flow only=\"easy\"}\nWater at $val.U$ in a pipe of $val.D$, as @white says. See @fig:pipe.\n\n\
    ![A pipe](pipe.svg){#fig:pipe}\n\n::: {.answer lines=\"4\" points=\"2\"}\n:::\n\n\
    ::: {.solution}\n$$ speed = val.Q $$ {#eq:flow}\n:::\n:::\n\n::: {.exercise}\nWhy?\n:::\n";
const VALUES: &str = "[values.D]\nvalue = 0.5\nunit = \"m\"\n[values.U]\nvalue = 2\n[values.Q]\ncompute = \"D * U\"\n\
    [values.other]\nvalue = 1\n";
const PICTURE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>";
const ENTRY: &str = "@book{white, title = {Flows}, author = {White, Ada}, year = 2001}\n";
const NOTATIONS: &str = "[notations.speed]\nsymbol = \"U\"\n";

/// The bank, open.
fn bank() -> (tempfile::TempDir, OpenDocument) {
    let files = [("values.toml", VALUES), ("pipe.svg", PICTURE), ("refs.bib", ENTRY), ("notations.toml", NOTATIONS)];
    with_files(BANK, &files)
}

#[test]
fn a_question_comes_with_all_it_uses_and_nothing_here_changes_its_meaning() {
    let (_bank, bank) = bank();
    // Here `D` is another number, a figure has the label, and another book has the key.
    let ours = "@book{white, title = {Snow}, author = {White, Bo}, year = 1990}\n";
    let text = "+++\nbibliography = [\"refs.bib\"]\n+++\n\nThe start, $val.D$ and @white.\n\n\
                ![Ours](a.svg){#fig:pipe}\n\nThe end.\n";
    let files =
        [("values.toml", "[values.D]\nvalue = 9\n[values.U]\nvalue = 2\n"), ("refs.bib", ours), ("a.svg", PICTURE)];
    let (place, mut open) = with_files(text, &files);
    let before = decker_doc::format::write(open.document()).expect("written");
    caret_at(&mut open, 0, 2);
    let (brought, _) = open.bring_questions(&bank, &[0], None).expect("brought");
    assert_eq!((brought.count, brought.blocks.len()), (1, 1));
    assert_eq!(brought.values, [("D".to_string(), "Db".to_string())]);
    assert!(brought.missing.is_empty() && brought.notations.is_empty(), "{brought:?}");
    let written = decker_doc::format::write(open.document()).expect("written");
    let start =
        written.find("::: {#exr:flow .exercise}").unwrap_or_else(|| panic!("no question without its tag: {written}"));
    assert!(written.find("$val.D$ and").expect("ours") < start && start < written.find("The end.").expect("ours"));
    for piece in [
        "$val.U$ in a pipe of $val.Db$",
        "@fig:pipe-2",
        "{#fig:pipe-2}",
        "::: {.answer lines=\"4\"",
        "$$ speed = val.Q $$ {#eq:flow}",
    ] {
        assert!(written.contains(piece), "{piece}: {written}");
    }
    let read = |name: &str| std::fs::read_to_string(place.path().join("paper").join(name)).unwrap_or_default();
    let values = read("values.toml");
    assert!(values.contains("compute = \"Db * U\"") && !values.contains("other"), "{values}");
    assert!(read("refs.bib").contains("Flows") && read("notations.toml").contains("speed"));
    assert!(open.refresh(&Engine::new()).diagnostics.iter().all(|one| one.severity != decker_doc::Severity::Error));
    // One step takes all of it back.
    open.undo(None).expect("undone");
    assert_eq!(decker_doc::format::write(open.document()).expect("written"), before);
    assert!(!read("values.toml").contains("Db") && !read("refs.bib").contains("Flows"));
}

#[test]
fn the_same_question_twice_has_two_labels_and_one_set_of_values() {
    let (_bank, bank) = bank();
    let (_place, mut open) = with_files("", &[]);
    open.bring_questions(&bank, &[1, 0], None).expect("brought");
    open.bring_questions(&bank, &[0], None).expect("brought");
    let labels = open.document().labels();
    assert!(labels.contains("exr:flow") && labels.contains("exr:flow-2"), "{labels:?}");
    let names: Vec<String> = open.values(None).expect("read").rows.into_iter().map(|row| row.value.name).collect();
    assert_eq!(names, ["D", "U", "Q"]);
    assert_eq!(open.questions().len(), 3);
    assert!(open.document().blocks()[0].kind.text(&Part::Body).is_some_and(|text| text.to_plain() == "Why?"));
    assert!(open.bring_questions(&bank, &[7], None).is_err());
}

#[test]
fn a_new_exam_prints_its_letter_and_computes_its_answer() {
    let place = tempfile::tempdir().expect("a folder");
    for (locale, title) in [("en_US", "Midterm, variant "), ("fr_FR", "Midterm, sujet ")] {
        let folder = place.path().join(locale);
        create_exam(&folder, "Midterm", &decker_layout::starting_for(locale)).expect("made");
        let mut open = OpenDocument::open(&folder, "").expect("a document").0;
        assert!(open.refresh(&Engine::new()).diagnostics.is_empty(), "{:?}", open.refresh(&Engine::new()).diagnostics);
        assert!(open.values(None).expect("read").rows.iter().all(|row| row.uses > 0));
        open.change_values(None, decker_session::ValueChange::NewVariant).expect("made");
        let file = open.for_file(Some("key-b").into(), None).expect("a file");
        let written = decker_doc::format::write(&file.with_numbers()).expect("written");
        assert!(written.contains(&format!("{title}$\"B\"$")), "{written}");
        assert_eq!(file.with_numbers().meta.written().title, format!("{title}B"));
        let paper = open.for_file(CopyOf::default(), None).expect("a file");
        let printed = decker_doc::format::write(&paper.with_numbers()).expect("written");
        assert!(
            !printed.contains("4.9") && !printed.contains("4,9") && !printed.contains(".answer lines"),
            "{printed}"
        );
        assert_eq!(open.document().editions().len(), 9);
    }
}

#[test]
fn a_list_of_questions_has_the_numbers_of_the_values() {
    let values = "[values.depth]\nvalue = 1.5\nunit = \"m\"\n";
    let (_place, open) = with_files("1.  A hole, $h = val.depth$ deep.\n", &[("values.toml", values)]);
    assert_eq!(open.questions()[0].text, "A hole, h = 1.5 m deep.");
}
