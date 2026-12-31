//! The named values: a number is written once in `values.toml` and printed wherever a formula has its name.

use decker_session::{CopyOf, PdfChoices, ValueChange};

use super::*;

const TEXT: &str =
    "The pipe is $val.D1$ wide.\n\n$$\nA = pi num.D1^2 / 4\n$$\n\n::: {.solution}\nIt is $val.A$.\n:::\n";
const VALUES: &str =
    "# The pipe\n[values.D1]\nvalue = 0.25\nunit = \"m\"\ndigits = 3\n\n[values.A]\nvalue = 0.0491\nunit = \"m^2\"\n";

/// A document with files beside it.
pub(super) fn with_files(text: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, OpenDocument) {
    let place = tempfile::tempdir().expect("a folder");
    let folder = place.path().join("paper");
    std::fs::create_dir_all(&folder).expect("a folder");
    for (name, text) in files.iter().chain([&("document.md", text)]) {
        std::fs::write(folder.join(name), text).expect("written");
    }
    let open = OpenDocument::open(&folder, "").expect("a document").0;
    (place, open)
}

/// A document in the file format.
fn saved(document: &decker_doc::Document) -> String {
    decker_doc::format::write(document).expect("written")
}

/// The codes and messages of what Problems says of the values.
fn said(open: &mut OpenDocument) -> Vec<(String, String)> {
    let found = open.refresh(&Engine::new()).diagnostics;
    found.into_iter().filter(|one| one.code.starts_with("values.")).map(|one| (one.code.into(), one.message)).collect()
}

/// A value that is a number of meters.
fn meters(name: &str, value: f64) -> decker_science::values::Value {
    decker_science::values::Value {
        name: name.into(),
        value: decker_science::values::Amount::Number(value),
        unit: "m".into(),
        digits: None,
        description: String::new(),
        compute: String::new(),
    }
}

#[test]
fn a_file_has_the_numbers_and_never_the_names_nor_what_nothing_prints() {
    let (_place, open) = with_files(TEXT, &[("values.toml", VALUES)]);
    let file = open.for_file(CopyOf::default(), None).expect("written");
    let source = decker_typeset::write(file.with_names(), &open.export_options(&file)).source;
    assert!(source.contains("0.250 thin \"m\"") && source.contains("0.250^2 / 4"), "{source}");
    assert!(!source.contains("val.") && !source.contains("0.0491"), "{source}");
    let numbered = saved(&file.with_numbers());
    assert!(!numbered.contains("val.") && !numbered.contains("0.0491"), "{numbered}");
}

#[test]
fn a_value_that_is_missing_unused_or_typed_as_words_is_said() {
    let text = "$val.D2$, val.D1 and `val.D1`, for $L = val.D1$.\n";
    let (_place, mut open) = with_files(text, &[("values.toml", &format!("{VALUES}[values.b]\nunit = 'm'\n"))]);
    let found = said(&mut open);
    let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
    for code in ["values.entry", "values.missing", "values.typed", "values.unused"] {
        assert_eq!(codes.iter().filter(|one| **one == code).count(), 1, "{code}: {found:?}");
    }
    assert!(found.iter().any(|(_, message)| message == "A is in values.toml, and nothing uses it."), "{found:?}");
}

#[test]
fn a_formula_without_its_value_costs_only_itself() {
    let (_place, mut open) = with_files("One $val.D2$ and two $x$.\n\nThree.\n", &[]);
    assert_eq!(said(&mut open).len(), 1);
    assert_eq!(open.view().page_count(), 1);
}

#[test]
fn a_change_is_one_step_and_the_formulas_follow_a_new_name() {
    let (place, mut open) = with_files(TEXT, &[("values.toml", VALUES)]);
    let read = || std::fs::read_to_string(place.path().join("paper/values.toml")).expect("there");
    let put = |old: &str, value| ValueChange::Put { old: Some(old.into()), value };
    open.change_values(None, put("D1", meters("D", 0.5))).expect("changed");
    assert!(read().starts_with("# The pipe\n[values.D]\nvalue = 0.5\nunit = \"m\"\n\n[values.A]"), "{}", read());
    let text = saved(open.document());
    assert!(text.contains("$val.D$") && text.contains("num.D^2"), "{text}");
    let rows: Vec<_> =
        open.values(None).expect("read").rows.into_iter().map(|row| (row.value.name, row.uses)).collect();
    assert_eq!(rows, [("D".into(), 2), ("A".into(), 1)]);
    open.undo(None).expect("undone");
    assert_eq!((read().as_str(), saved(open.document()).contains("val.D1")), (VALUES, true));
    assert_eq!(open.values(None).expect("read").rows[0].value.name, "D1");
    assert!(open.change_values(None, put("D1", meters("A", 1.0))).is_err_and(|why| why.contains("Another value")));
    assert!(open.change_values(None, put("D1", meters("D 1", 1.0))).is_err());
}

#[test]
fn a_pdf_can_print_the_values_of_another_file() {
    let other = "[values.D1]\nvalue = 0.4\nunit = \"m\"\n";
    // Many times wider: the second paper has more pages.
    let text = format!("{}\n", "$val.D1$ ".repeat(400).trim_end());
    let long = format!("[values.D1]\nvalue = \"{}\"\n", "wide ".repeat(8));
    let files =
        [("values.toml", other), ("values-B.toml", long.as_str()), ("values-C.toml", "[values.x]\nvalue = 1\n")];
    let (_place, mut open) = with_files(&text, &files);
    let engine = Engine::new();
    open.refresh(&engine);
    assert_eq!(open.folder().value_files(), ["values.toml", "values-B.toml", "values-C.toml"]);
    let made = |file: Option<&str>| {
        let choices = PdfChoices { values: file.map(String::from), ..PdfChoices::default() };
        open.pdf_and_pages(&engine, &choices).expect("there are pages").map(|made| made.pages)
    };
    assert!(made(Some("values-B.toml")).expect("a PDF") > made(None).expect("a PDF"));
    let unknown = "values-C.toml: could not read the value \"x\": values.toml has no such value.";
    assert_eq!(made(Some("values-C.toml")), Err(unknown.into()));
    assert_eq!(made(Some("values-D.toml")), Err("values-D.toml is not in the document folder.".into()));
}

#[test]
fn a_file_changed_elsewhere_is_read_again() {
    let (place, mut open) = with_files("$val.D1$\n", &[("values.toml", VALUES)]);
    std::fs::write(place.path().join("paper/values.toml"), "[values.D1]\nvalue = 3.75\n").expect("written");
    open.look_outside();
    assert_eq!(open.values(None).expect("read").rows[0].formula, "3.75");
}

#[test]
fn a_file_has_no_symbol_that_only_a_hidden_solution_uses() {
    let text = "$speed$\n\n::: {.solution}\n$answer$\n:::\n";
    let set = "[notations.speed]\nsymbol = 'U'\n[notations.answer]\nsymbol = 'K'\n";
    let (_place, open) = with_files(text, &[("notations.toml", set)]);
    for (edition, is_there) in [(None, false), (Some("all"), true)] {
        let options = open.export_options(&open.for_file(edition.into(), None).expect("written"));
        assert!(options.symbols.contains("speed"));
        assert_eq!(options.symbols.contains("answer"), is_there);
        assert_eq!(options.notations.expect("a module").contains("answer"), is_there);
    }
}

#[test]
fn a_variant_says_only_its_own_numbers_and_its_answers_follow() {
    let main = "[values.D]\nvalue = 2\nunit = \"m\"\n[values.A]\ncompute = \"D^2\"\n";
    let text = "+++\n[editions.paper]\n\n[editions.key]\nshows = [\"solution\"]\n+++\n\nPaper $val.variant$: $val.D$, $val.A$.\n";
    let (place, mut open) = with_files(text, &[("values.toml", main)]);
    let read = |name: &str| std::fs::read_to_string(place.path().join("paper").join(name)).unwrap_or_default();
    open.change_values(None, ValueChange::NewVariant).expect("made");
    assert_eq!(open.folder().value_files(), ["values.toml", "values-B.toml"]);
    let b = Some("values-B.toml");
    let put = |name: &str, value| ValueChange::Put { old: Some(name.into()), value: meters(name, value) };
    open.change_values(b, put("D", 3.0)).expect("changed");
    assert_eq!(read("values-B.toml"), "[values]\nvariant = \"B\"\n\n[values.D]\nvalue = 3\n");
    let shown = |open: &OpenDocument, edition: &str| {
        saved(&open.for_file(Some(edition).into(), None).expect("a file").with_numbers())
            .lines()
            .last()
            .map(String::from)
    };
    assert_eq!(shown(&open, "key").as_deref(), Some("Paper $\"A\"$: $2 thin \"m\"$, $4.00$."));
    assert_eq!(shown(&open, "key-b").as_deref(), Some("Paper $\"B\"$: $3 thin \"m\"$, $9.00$."));
    let rows = open.values(b).expect("read").rows;
    let own: Vec<&str> = rows.iter().filter(|row| !row.as_usual).map(|row| row.value.name.as_str()).collect();
    assert_eq!(own, ["D", "A", "variant"]);
    // A new name goes to every file, and a number that would stop a computation is refused.
    open.change_values(None, ValueChange::Put { old: Some("D".into()), value: meters("d", 2.0) }).expect("renamed");
    assert!(read("values-B.toml").contains("[values.d]") && read("values.toml").contains("compute = \"d^2\""));
    let refused = open.change_values(None, ValueChange::Remove { name: "d".into() });
    assert_eq!(refused.expect_err("A needs it"), "Could not compute A: no value is named d.");
    assert!(open.change_values(b, put("x", 1.0)).is_err());
    open.undo(None).expect("undone");
    open.undo(None).expect("undone");
    open.undo(None).expect("undone");
    assert_eq!((read("values.toml").as_str(), open.document().meta.editions.len()), (main, 2));
}

#[test]
fn the_points_of_an_exercise_are_printed_where_it_is_written() {
    let answer = |points: &str, more: &str| format!("::: {{.answer points=\"{points}\"{more}}}\n:::\n\n");
    let text = format!(
        "+++\n[editions.paper]\n\n[editions.long]\nshows = [\"long\"]\n+++\n\nOut of $val.exercisePoints$.\n\n\
         # Tides ($val.exercisePoints$ points)\n\n{}{}# Waves^[$val.exercisePoints$ here.]\n\n{}\
         ::: {{.exercise}}\nFor $val.exercisePoints$ of $val.points$.\n\n{}:::\n",
        answer("2", ""),
        answer("1.5", " only=\"long\""),
        answer("3", ""),
        answer("4", ""),
    );
    let (_place, mut open) = with_files(&text, &[]);
    let numbered =
        |edition: &str| saved(&open.for_file(Some(edition).into(), None).expect("an edition").with_numbers());
    let (paper, long) = (numbered("paper"), numbered("long"));
    assert!(paper.contains("# Tides ($2$ points)") && long.contains("# Tides ($3.5$ points)"), "{paper}\n{long}");
    // The panel says the total of the exercise the caret is in, by edition.
    let block = open.document().blocks()[2].id;
    open.input(Input::Select(Selection::Block(block))).expect("selected");
    let shown = open.shown().exercise_points;
    assert_eq!([shown[""], shown["paper"], shown["long"], shown["all"]], [2.0, 2.0, 3.5, 3.5]);
    // The section has the exercise in it; the exercise has its own.
    assert!(paper.contains("^[$7$ here.]") && paper.contains("For $4$ of $9$."), "{paper}");
    // Typst is given the same numbers, for a file and on the pages.
    let file = open.for_file(Some("long").into(), None).expect("a file");
    let source = decker_typeset::write(file.with_names(), &open.export_options(&file)).source;
    assert!(source.contains("$3.5$") && !source.contains("$val.exercisePoints$ points"), "{source}");
    let message = "This isn't in an exercise with points.";
    assert_eq!(said(&mut open), [("values.missing".to_string(), message.to_string())], "before the first heading");
}

#[test]
fn the_points_are_added_up_for_the_edition_that_is_printed() {
    let text =
        "+++\ntitle = \"Out of $val.points$\"\n\n[editions.short]\n\n[editions.long]\nshows = [\"long\"]\n+++\n\n\
                Out of $val.points$.\n\n::: {.answer points=\"2\"}\n:::\n\n\
                ::: {.answer points=\"1.5\" only=\"long\"}\n:::\n";
    let (_place, mut open) = with_files(text, &[]);
    let points = open.points();
    assert_eq!([points["short"], points["long"], points["all"]], [2.0, 3.5, 3.5]);
    let printed =
        |edition: Option<&str>| saved(&open.for_file(edition.into(), None).expect("an edition").with_numbers());
    assert!(printed(None).contains("Out of $2$."), "{}", printed(None));
    assert!(printed(Some("long")).contains("Out of $3.5$."), "{}", printed(Some("long")));
    assert_eq!(said(&mut open), []);

    // A file that has the name says what it is; without points there is nothing to print.
    let (_place, mut open) = with_files(text, &[("values.toml", "[values.points]\nvalue = 20\n")]);
    let expected = "points in values.toml is printed in place of the total of your points.";
    assert_eq!(said(&mut open), [("values.total".to_string(), expected.to_string())]);
    assert!(saved(&open.for_file(CopyOf::default(), None).expect("a file").with_numbers()).contains("Out of $20$."));
    let (_place, mut open) = with_files("Out of $val.points$.\n", &[]);
    assert_eq!(said(&mut open), [("values.missing".to_string(), "There are no points to add up.".to_string())]);
}

#[test]
fn a_value_that_is_missing_is_said_once_and_costs_only_its_formula() {
    for text in ["A formula $val.P$ here.\n", "::: {.solution}\nSo:\n\n$$ a = 1 $$\n\n$$ P = val.P $$\n:::\n"] {
        let (_place, mut open) = with_files(text, &[("values.toml", VALUES)]);
        let found = said(&mut open);
        let errors: Vec<_> =
            found.iter().filter(|(_, message)| message.contains("typeset") || message.contains("named")).collect();
        assert_eq!(errors.len(), 1, "{found:?}");
        assert!(errors[0].1.contains("No value is named P"), "{found:?}");
        assert_eq!(open.view().page_count(), 1);
    }
}
