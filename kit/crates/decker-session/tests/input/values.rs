//! The named values: a number is written once in `values.toml` and printed wherever a formula has its name.

use decker_session::{PdfChoices, ValueChange};

use super::*;

const TEXT: &str =
    "The pipe is $val.D1$ wide.\n\n$$\nA = pi num.D1^2 / 4\n$$\n\n::: {.solution}\nIt is $val.A$.\n:::\n";
const VALUES: &str =
    "# The pipe\n[values.D1]\nvalue = 0.25\nunit = \"m\"\ndigits = 3\n\n[values.A]\nvalue = 0.0491\nunit = \"m^2\"\n";

/// A document with files beside it.
fn with_files(text: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, OpenDocument) {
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
    }
}

#[test]
fn a_file_has_the_numbers_and_never_the_names_nor_what_nothing_prints() {
    let (_place, open) = with_files(TEXT, &[("values.toml", VALUES)]);
    let file = open.for_file(None, None).expect("written");
    let source = decker_typeset::write(&file.document.as_printed(), &open.export_options(&file)).source;
    assert!(source.contains("0.250 thin \"m\"") && source.contains("0.250^2 / 4"), "{source}");
    assert!(!source.contains("val.") && !source.contains("0.0491"), "{source}");
    let numbered = saved(&file.with_numbers().as_printed());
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
    open.change_values(put("D1", meters("D", 0.5))).expect("changed");
    assert!(read().starts_with("# The pipe\n[values.D]\nvalue = 0.5\nunit = \"m\"\n\n[values.A]"), "{}", read());
    let text = saved(open.document());
    assert!(text.contains("$val.D$") && text.contains("num.D^2"), "{text}");
    let rows: Vec<_> = open.values().into_iter().map(|row| (row.value.name, row.uses)).collect();
    assert_eq!(rows, [("D".into(), 2), ("A".into(), 1)]);
    open.undo(None).expect("undone");
    assert_eq!((read().as_str(), saved(open.document()).contains("val.D1")), (VALUES, true));
    assert_eq!(open.values()[0].value.name, "D1");
    assert!(open.change_values(put("D1", meters("A", 1.0))).is_err_and(|why| why.contains("Another value")));
    assert!(open.change_values(put("D1", meters("D 1", 1.0))).is_err());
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
    assert_eq!(open.value_files(), ["values.toml", "values-B.toml", "values-C.toml"]);
    let made = |file: Option<&str>| {
        let choices = PdfChoices { values: file.map(String::from), ..PdfChoices::default() };
        open.pdf_and_pages(&engine, &choices).expect("there are pages").map(|(_, pages)| pages)
    };
    assert!(made(Some("values-B.toml")).expect("a PDF") > made(None).expect("a PDF"));
    assert_eq!(made(Some("values-C.toml")), Err("values-C.toml has no value for D1, which the document uses.".into()));
    assert_eq!(made(Some("values-D.toml")), Err("values-D.toml is not in the document folder.".into()));
}

#[test]
fn a_file_changed_elsewhere_is_read_again() {
    let (place, mut open) = with_files("$val.D1$\n", &[("values.toml", VALUES)]);
    std::fs::write(place.path().join("paper/values.toml"), "[values.D1]\nvalue = 3.75\n").expect("written");
    open.look_outside();
    assert_eq!(open.values()[0].formula, "3.75");
}

#[test]
fn a_file_has_no_symbol_that_only_a_hidden_solution_uses() {
    let text = "$speed$\n\n::: {.solution}\n$answer$\n:::\n";
    let set = "[notations.speed]\nsymbol = 'U'\n[notations.answer]\nsymbol = 'K'\n";
    let (_place, open) = with_files(text, &[("notations.toml", set)]);
    for (solutions, is_there) in [(None, false), (Some(decker_doc::Solutions::Show), true)] {
        let options = open.export_options(&open.for_file(solutions, None).expect("written"));
        assert!(options.symbols.contains("speed"));
        assert_eq!(options.symbols.contains("answer"), is_there);
        assert_eq!(options.notations.expect("a module").contains("answer"), is_there);
    }
}
