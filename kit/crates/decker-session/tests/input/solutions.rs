//! Solutions, which hold several blocks: what is typed, pasted and inserted there stays there, or a paper would
//! print it.

use decker_session::PdfChoices;

use super::*;

/// How deep each block is.
fn depths(open: &OpenDocument) -> Vec<u8> {
    open.document().blocks().iter().map(|block| block.attrs.depth()).collect()
}

const PAPER: &str = "1.  Question.\n\n    ::: {.solution}\n    First.\n\n    Second.\n    :::\n\nEnd.\n";

#[test]
fn what_is_typed_and_pasted_in_a_solution_stays_in_it() {
    let (_place, mut open) = open(PAPER);
    assert_eq!(depths(&open), [0, 1, 2, 0]);
    caret_at(&mut open, 1, 3);
    press(&mut open, Key::Enter);
    assert_eq!(depths(&open), [0, 1, 2, 2, 0]);
    caret_at(&mut open, 3, 3);
    let text = "One.\n\n$$ x $$\n\nTwo.\n".to_string();
    assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    let depths = depths(&open);
    assert_eq!((depths[0], depths[1], *depths.last().expect("a block")), (0, 1, 0));
    assert!(depths[2..depths.len() - 1].iter().all(|depth| *depth == 2), "{depths:?}");
    assert_eq!(open.document().as_printed().blocks().len(), 2);
}

#[test]
fn enter_in_the_empty_paragraph_that_ends_a_solution_leaves_it() {
    let (_place, mut open) = open(PAPER);
    caret_at(&mut open, 2, "Second.".len());
    press(&mut open, Key::Enter);
    assert_eq!(depths(&open), [0, 1, 2, 2, 0]);
    press(&mut open, Key::Enter);
    type_in(&mut open, "After");
    assert_eq!((depths(&open), bodies(&open)[3].as_str()), (vec![0, 1, 2, 1, 0], "After"));
}

#[test]
fn a_pdf_has_the_solutions_only_when_asked() {
    // More than a page of it.
    let solution = "So.\n\n".repeat(60);
    let (_place, mut open) = open(&format!("Question.\n\n::: {{.solution}}\n{solution}:::\n"));
    let engine = Engine::new();
    let pages = |open: &OpenDocument, edition: Option<&str>| {
        let choices = PdfChoices { edition: edition.map(String::from), ..PdfChoices::default() };
        open.pdf_and_pages(&engine, &choices).expect("there are pages").expect("a PDF").1
    };
    // The window has them; the file does not, unless it is asked.
    assert_eq!(open.view().page_count(), 2);
    assert_eq!((pages(&open, None), pages(&open, Some("all"))), (1, 2));
    let mut meta = open.document().meta.clone();
    let edition = |id: &str| decker_doc::Edition { id: id.into(), ..Default::default() };
    meta.editions = vec![decker_doc::Edition { shows: vec!["solution".into()], ..edition("key") }, edition("paper")];
    open.run(decker_doc::edit::Command::SetMetadata(Box::new(meta)), None).expect("changed");
    open.refresh(&engine);
    assert_eq!((pages(&open, None), pages(&open, Some("paper"))), (2, 1));
}

/// The tags of each block.
fn tags(open: &OpenDocument) -> Vec<String> {
    open.document().blocks().iter().map(|block| block.attrs.only.join(" ")).collect()
}

#[test]
fn what_is_added_after_a_block_with_a_tag_has_it_too() {
    let (_place, mut open) = open("All.\n\n::: {only=\"internal\"}\nThe cost.\n:::\n\nEnd.\n");
    caret_at(&mut open, 1, "The cost.".len());
    press(&mut open, Key::Enter);
    type_in(&mut open, "More of it.");
    let text = "$$ x $$\n".to_string();
    assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    let tags = tags(&open);
    assert_eq!((tags[0].as_str(), tags[1].as_str(), tags.last().map(String::as_str)), ("", "internal", Some("")));
    assert!(tags[1..tags.len() - 1].iter().all(|tag| tag == "internal"), "{tags:?}");
    // The caret after a block without one adds what is for everybody.
    caret_at(&mut open, 0, "All.".len());
    press(&mut open, Key::Enter);
    assert_eq!(self::tags(&open)[1], "");
}

#[test]
fn an_edition_prints_its_own_values() {
    let text = "+++\n[editions.a]\n\n[editions.b]\nvalues = \"values-B.toml\"\n+++\n\n$val.D$\n";
    let (_place, open) = super::values::with_files(
        text,
        &[("values.toml", "[values.D]\nvalue = 1\n"), ("values-B.toml", "[values.D]\nvalue = 2\n")],
    );
    let value = |edition, file| {
        let made = open.for_file(edition, file).expect("a file");
        made.values.get("D").map(|value| format!("{value:?}")).unwrap_or_default()
    };
    assert_ne!(value(Some("a"), None), value(Some("b"), None));
    // A file given for one export comes before that of the edition.
    assert_eq!(value(Some("a"), None), value(Some("b"), Some("values.toml")));
    assert!(open.for_file(Some("c"), None).expect_err("no such edition").contains("It has: a, b, all."));
}

#[test]
fn what_an_edition_leaves_out_is_dimmed_on_the_pages_asked_for() {
    let (_place, mut open) = open("All.\n\n::: {only=\"internal\"}\n$$ x = 1 $$\n:::\n\n::: {.solution}\nSo.\n:::\n");
    open.refresh(&Engine::new());
    let dimmed = |edition, page| open.left_out_spots(edition, page, page).len();
    assert_eq!((dimmed("", 0), dimmed("", 1), dimmed("all", 0), dimmed("other", 0)), (2, 0, 0, 0));
}

#[test]
fn what_is_pasted_keeps_its_tags_and_gives_them_to_nothing_else() {
    let (_place, mut open) = open("All.\n\nEnd.\n");
    caret_at(&mut open, 0, "All.".len());
    let text =
        "::: {only=\"internal\"}\nThe cost.\n:::\n\nFor all.\n\n::: {only=\"internal\"}\n$$ x $$\n:::\n".to_string();
    assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    assert_eq!(tags(&open), ["", "internal", "", "internal", ""]);
    // One paragraph with tags is not put in the words of another.
    caret_at(&mut open, 0, "All.".len());
    let text = "::: {only=\"internal\"}\nThe cost.\n:::\n".to_string();
    assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    assert_eq!((tags(&open)[..2].join(","), bodies(&open)[0].as_str()), (",internal".to_string(), "All."));
}
