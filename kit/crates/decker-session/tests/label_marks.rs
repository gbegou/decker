//! What **Show labels** writes in the margin: the labels, the index entries, and where they are.

use decker_session::{LabelMark, OpenDocument, Selection};
use decker_typeset::Engine;

/// The marks of the first ten pages of a document.
fn marks(text: &str) -> Vec<LabelMark> {
    marks_of(&[("document.md", text)])
}

/// The same for a document of several files.
fn marks_of(files: &[(&str, &str)]) -> Vec<LabelMark> {
    let folder = tempfile::tempdir().expect("a folder");
    for (name, text) in files {
        std::fs::write(folder.path().join(name), text).expect("written");
    }
    let (mut open, _) = OpenDocument::open(folder.path(), "Ada").expect("opened");
    assert!(open.label_marks(0, 9).is_empty(), "no pages yet");
    open.refresh(&Engine::new());
    open.label_marks(0, 9)
}

#[test]
fn labels_and_index_entries_are_told_from_the_top_with_what_to_select() {
    let entry = "[]{.index entry=\"tide\"}";
    let text = format!(
        "# Tides {{#sec:tides}}\n\nWater{entry} rises.\n\n$$ E = m c^2 $$ {{#eq:energy}}\n\n$$ a = b $$\n\n\\newpage\n\n# Last {{#sec:last}}\n"
    );
    let marks = marks(&text);
    let names: Vec<_> = marks.iter().map(|mark| (mark.name.as_str(), mark.index, mark.page)).collect();
    assert_eq!(names, [("sec:tides", false, 0), ("tide", true, 0), ("eq:energy", false, 0), ("sec:last", false, 1)]);
    assert!(marks[..3].windows(2).all(|two| two[0].top < two[1].top), "{marks:?}");
    assert!(marks.iter().all(|mark| !mark.right && mark.margin > 40.0), "one column: the left margin");
    assert!(matches!(marks[2].selection, Selection::Block(_)));
    let Selection::Text { anchor, focus } = &marks[1].selection else { panic!("the entry is selected") };
    assert_eq!((anchor.offset, focus.offset), (5, 6));
}

#[test]
fn a_panel_has_its_own_mark_and_the_right_column_has_its_margin() {
    let folder = "+++\n[layout.page]\ncolumns = 2\n+++\n\n";
    let text =
        format!("{folder}# One {{#sec:one}}\n\n{}# Two {{#sec:two}}\n", "Water rises and falls. ".repeat(420) + "\n\n");
    let marks = marks(&text);
    assert_eq!(marks.iter().map(|mark| mark.name.as_str()).collect::<Vec<_>>(), ["sec:one", "sec:two"]);
    assert!(!marks[0].right);
    assert!(marks[1].right, "{marks:?}");
}

#[test]
fn chapters_in_files_have_the_marks_of_one_document() {
    let whole =
        "# Tides {#sec:tides}\n\nWater.\n\n$$ E = m c^2 $$ {#eq:energy}\n\n# Last {#sec:last}\n\nSee @sec:tides.\n";
    let main = "::: {.chapter file=\"a.md\"}\n:::\n\n::: {.chapter file=\"b.md\"}\n:::\n";
    let (first, last) = whole.split_at(whole.find("# Last").expect("two chapters"));
    let places = |marks: Vec<LabelMark>| -> Vec<(String, usize, String)> {
        marks.iter().map(|mark| (mark.name.clone(), mark.page, format!("{:.2}", mark.top))).collect()
    };
    let in_files = places(marks_of(&[("document.md", main), ("a.md", first), ("b.md", last)]));
    assert_eq!(in_files, places(marks(whole)));
    assert_eq!(in_files.len(), 3);
}
