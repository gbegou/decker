//! A version compared with a later one: what is marked, and who signs it.

use std::collections::BTreeSet;

use decker_doc::edit::{Command, Decision, Editor, Scope, Stamp};
use decker_doc::format::{read, write};
use decker_doc::{compare, Comparison, Document, VersionState};

/// A document from its file.
fn document(text: &str) -> Document {
    read(text, &BTreeSet::new()).expect("a document")
}

/// A version: its text, who saved it, and the ranks of those it was made from.
fn version(text: &str, author: &str, parents: &[usize]) -> VersionState {
    VersionState {
        document: document(text),
        stamp: Stamp { author: author.into(), date: String::new() },
        parents: parents.to_vec(),
    }
}

/// The comparison of versions, and its text without the title block.
fn compared(versions: &[VersionState]) -> (Comparison, String) {
    let comparison = compare(versions).expect("compared");
    let text = write(&comparison.document).expect("written");
    let body = text.rsplit_once("+++\n").map_or(text.as_str(), |(_, body)| body).trim_start().to_string();
    (comparison, body)
}

/// A document with a table of tests, whose rows are given.
fn table(rows: &str) -> String {
    format!("| Test | Depth |\n|---|---|\n{rows}\n\n: Tests. {{#tab:tests}}\n\n| a |\n|---|\n| b |\n\n: After. {{#tab:after}}\n")
}

#[test]
fn a_table_that_gained_a_row_is_there_once_with_the_row_marked() {
    let versions =
        [version(&table("| 1 | 12 m |"), "Ana", &[]), version(&table("| 1 | 12 m |\n| 2 | 15 m |"), "Ben", &[0])];
    let (comparison, text) = compared(&versions);
    assert_eq!(text.matches("#tab:tests").count(), 1, "{text}");
    assert!(text.contains("[15 m]{.insertion author=\"Ben\"}"), "{text}");
    let layout = decker_layout::resolve(&comparison.document.layout, "en");
    assert_eq!(decker_doc::numbers(&comparison.document, &layout).labels["tab:after"].number.text, "2");
}

#[test]
fn each_change_is_signed_by_who_made_it_through_a_merge_too() {
    // Ana and Ben both start from the first version; Ana receives his; Cleo ends it.
    let versions = [
        version("The tank is deep.\n\nThe water is cold.\n\nGone soon.\n", "Ana", &[]),
        version("The long tank is deep.\n\nThe water is cold.\n\nGone soon.\n", "Ana", &[0]),
        version("The tank is deep.\n\nThe water is warm.\n\nGone soon.\n\nBy Ben.\n", "Ben", &[0]),
        version("The long tank is deep.\n\nThe water is warm.\n\nGone soon.\n\nBy Ben.\n", "Ana", &[1, 2]),
        version("The long tank is deep.\n\nThe water is warm.\n\nBy Ben.\n", "Cleo", &[3]),
    ];
    let (_, text) = compared(&versions);
    assert!(text.contains("The [long ]{.insertion author=\"Ana\"}tank"), "{text}");
    assert!(text.contains("[cold]{.deletion author=\"Ben\"}[warm]{.insertion author=\"Ben\"}"), "{text}");
    assert!(text.contains("{.insertion author=\"Ben\"}\nBy Ben."), "{text}");
    assert!(text.contains("{.deletion author=\"Cleo\"}\nGone soon."), "{text}");
}

#[test]
fn two_people_who_changed_one_sentence_sign_their_own_words() {
    let versions = [
        version("The tank is deep and cold.\n", "Ana", &[]),
        version("The very long tank is deep and cold.\n", "Ana", &[0]),
        version("The very big tank is deep and warm.\n", "Ben", &[1]),
    ];
    let (_, text) = compared(&versions);
    assert_eq!(
        text,
        "The [very ]{.insertion author=\"Ana\"}[big ]{.insertion author=\"Ben\"}tank is deep and \
         [cold]{.deletion author=\"Ben\"}[warm]{.insertion author=\"Ben\"}.\n"
    );
}

#[test]
fn the_title_block_and_the_layout_say_what_changed() {
    let head = |title: &str, date: &str, header: &str| {
        format!(
            "+++\ntitle = \"{title}\"\ndate = \"{date}\"\n[layout.running]\nheader.left = \"{header}\"\n+++\n\nText.\n"
        )
    };
    let versions = [
        version(&head("Deep tanks", "1 May", "Draft"), "Ana", &[]),
        version(&head("Deep tanks", "3 June", "Draft"), "Ben", &[0]),
        version(&head("Deep long tanks", "3 June", "Final"), "Ana", &[1]),
    ];
    let (comparison, _) = compared(&versions);
    let [date] = &comparison.title[..] else { panic!("{:?}", comparison.title) };
    assert_eq!((date.name.as_str(), date.author.as_str()), ("date", "Ben"));
    assert_eq!(date.before.as_deref(), Some("date = \"1 May\"\n"));
    assert_eq!(comparison.layout.len(), 1);
    assert_eq!(comparison.layout[0].path.last().map(String::as_str), Some("left"));
    let marks = comparison.document.meta.title.revisions();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].1.author, "Ana");
    assert_eq!(comparison.document.meta.file.title.as_deref(), Some("Deep long tanks"));
    assert_eq!(comparison.before_meta.date, "1 May");
}

#[test]
fn a_change_that_waited_for_a_decision_already_keeps_its_name() {
    let versions = [
        version("The tank is deep.\n", "Ana", &[]),
        version("The [long ]{.insertion author=\"Dan\"}tank is very deep.\n", "Ben", &[0]),
    ];
    let (_, text) = compared(&versions);
    assert_eq!(text, "The [long ]{.insertion author=\"Dan\"}tank is [very ]{.insertion author=\"Ben\"}deep.\n");
}

#[test]
fn accepting_all_gives_the_later_version_and_rejecting_all_the_earlier() {
    let before =
        "# One\n\nThe tank is deep.\n\n$$ x = 1 $$\n\nLast words here.\n".to_string() + "\n" + &table("| 1 | 12 m |");
    let after = "# One and two\n\nNew text first.\n\nThe tank is very deep.\n\n$$ x = 2 $$\n".to_string()
        + "\n"
        + &table("| 1 | 13 m |\n| 2 | 15 m |");
    let versions = [version(&before, "Ana", &[]), version(&after, "Ben", &[0])];
    for (decision, wanted) in [(Decision::Accept, &after), (Decision::Reject, &before)] {
        let mut compared = compare(&versions).expect("compared").document;
        Editor::new(&mut compared, Stamp::default())
            .run(Command::Decide { scope: Scope::All, decision })
            .expect("decided");
        assert_eq!(write(&compared).ok(), write(&document(wanted)).ok(), "{decision:?}");
    }
}
