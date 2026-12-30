//! Blocks that only some editions have, a solution among them: what is typed, pasted and inserted in one stays there, or
//! everybody would read it.

use decker_session::{CopyOf, PdfChoices};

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
    assert_eq!(decker_doc::Printed::of(open.document()).with_names().blocks().len(), 2);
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
        open.pdf_and_pages(&engine, &choices).expect("there are pages").expect("a PDF").pages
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
fn only_what_is_typed_after_a_block_with_a_tag_has_it_too() {
    let (_place, mut open) = open("All.\n\n::: {only=\"internal\"}\nThe cost.\n:::\n\nEnd.\n");
    let paste = |open: &mut OpenDocument| {
        let text = "$$ x $$\n".to_string();
        assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    };
    caret_at(&mut open, 1, "The cost.".len());
    paste(&mut open);
    assert_eq!(tags(&open), ["", "internal", "", ""]);
    open.input(Input::Undo).expect("undone");
    press(&mut open, Key::Enter);
    type_in(&mut open, "More of it.");
    assert_eq!(tags(&open), ["", "internal", "internal", ""]);
    // Between two blocks with the same tags, what is pasted has them.
    caret_at(&mut open, 1, "The cost.".len());
    paste(&mut open);
    assert_eq!(tags(&open), ["", "internal", "internal", "internal", ""]);
    // Enter after the formula goes on with its tags.
    press(&mut open, Key::Enter);
    assert_eq!(tags(&open), ["", "internal", "internal", "internal", "internal", ""]);
    // The caret after a block without one adds what is for everybody.
    caret_at(&mut open, 0, "All.".len());
    press(&mut open, Key::Enter);
    assert_eq!(self::tags(&open)[1], "");
}

#[test]
fn words_never_go_to_a_block_of_other_editions() {
    let text = "Question.\n\n::: {.solution}\nFirst.\n\nSecond.\n:::\n\nEnd.\n\n::: {only=\"internal\"}\nCost.\n:::\n";
    let (_place, mut open) = open(text);
    let whole = bodies(&open);
    let refused = |open: &mut OpenDocument, input: Input| {
        let said = open.input(input).expect_err("refused").to_string();
        assert_eq!((said.as_str(), &bodies(open)), ("These two paragraphs are not in the same editions.", &whole));
    };
    let key = |key| Input::Key { key, extend: false, word: false };
    // The solution to the question, what follows to the solution, and the other way round.
    for (block, offset, pressed) in [(1, 0, Key::Backspace), (3, 0, Key::Backspace), (4, 0, Key::Backspace)]
        .into_iter()
        .chain([(0, 9, Key::Delete), (2, 7, Key::Delete), (3, 4, Key::Delete)])
    {
        caret_at(&mut open, block, offset);
        refused(&mut open, key(pressed));
    }
    // A selection that ends in the solution: its second paragraph would be left to the question.
    for end in [2, "First.".len()] {
        let place = |rank, offset| Position::body(block(&open, rank), offset);
        let selection = Selection::Text { anchor: place(0, 3), focus: place(1, end) };
        open.input(Input::Select(selection)).expect("selected");
        refused(&mut open, key(Key::Delete));
    }
    // Two paragraphs of one solution are joined, and an empty line before other editions goes.
    caret_at(&mut open, 2, 0);
    press(&mut open, Key::Backspace);
    assert_eq!(bodies(&open), ["Question.", "First.Second.", "End.", "Cost."]);
    caret_at(&mut open, 2, "End.".len());
    press(&mut open, Key::Enter);
    caret_at(&mut open, 4, 0);
    press(&mut open, Key::Backspace);
    assert_eq!((bodies(&open).len(), tags(&open)[3].as_str()), (4, "internal"));
}

#[test]
fn an_edition_prints_its_own_values() {
    let text = "+++\n[editions.a]\n\n[editions.b]\nvalues = \"values-B.toml\"\n+++\n\n$val.D$\n";
    let (_place, open) = super::values::with_files(
        text,
        &[("values.toml", "[values.D]\nvalue = 1\n"), ("values-B.toml", "[values.D]\nvalue = 2\n")],
    );
    let value = |edition, file| {
        let made = open.for_file(CopyOf { edition, values: file }, None).expect("a file");
        made.values().get("D").map(|value| format!("{value:?}")).unwrap_or_default()
    };
    assert_ne!(value(Some("a"), None), value(Some("b"), None));
    // A file given for one export comes before that of the edition.
    assert_eq!(value(Some("a"), None), value(Some("b"), Some("values.toml")));
    assert!(open.for_file(Some("c").into(), None).expect_err("no such edition").contains("It has: a, b, all."));
}

#[test]
fn what_an_edition_leaves_out_is_dimmed_on_the_pages_asked_for() {
    let (_place, mut open) = open("All.\n\n::: {only=\"internal\"}\n$$ x = 1 $$\n:::\n\n::: {.solution}\nSo.\n:::\n");
    open.refresh(&Engine::new());
    let dimmed = |edition, page| open.hidden_spots(edition, page, page).len();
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

#[test]
fn blocks_with_tags_are_not_pasted_as_the_words_of_a_cell_a_caption_or_a_note() {
    let document = "| A | B |\n|---|---|\n| 1 | 2 |\n\n![Caption](a.png)\n\nWords.^[Note.]\n";
    let parts = [
        (0, Part::Cell { row: 1, column: 0 }),
        (1, Part::Caption),
        (2, Part::Note { of: Box::new(Part::Body), at: 6 }),
    ];
    for (rank, part) in parts {
        let (_place, mut open) = open(document);
        let caret = Position { block: block(&open, rank), part, offset: 1 };
        open.input(Input::Select(Selection::caret(caret))).expect("selected");
        let before = open.document().clone();
        let tagged = [
            "::: {.solution}\nSo.\n:::\n",
            "For all.\n\n::: {only=\"internal\"}\nCost.\n:::\n",
            "::: {only=\"internal\"}\n| Cost | 3 |\n|---|---|\n| a | b |\n:::\n",
        ];
        for tagged in tagged {
            let said = open.input(Input::Paste { text: tagged.into(), source: true }).expect_err("refused").to_string();
            assert_eq!(said, "These two paragraphs are not in the same editions.");
            assert_eq!(open.document().blocks(), before.blocks());
        }
        assert!(open.input(Input::Paste { text: "One.\n\nTwo.\n".into(), source: true }).expect("pasted"));
    }
}

#[test]
fn an_answer_space_goes_to_the_end_of_the_question_the_caret_is_in() {
    let space = "    ::: {.answer lines=\"6\"}\n    :::\n";
    let solution = "    ::: {.solution}\n    So.\n    :::\n";
    let text = format!("1.  Find it.\n\n    From this.\n\n{solution}\n2.  Then?\n");
    let with = |before: &str| format!("1. Find it.\n\n    From this.\n\n{before}{solution}\n2. Then?\n");
    // From its first line, and from another.
    for block in [0, 1] {
        let (_place, mut open) = open(&text);
        caret_at(&mut open, block, 0);
        open.input(Input::PutBlock(Box::new(BlockKind::Answer(Default::default())))).expect("put");
        assert_eq!(decker_doc::format::write(open.document()).expect("written"), with(&format!("{space}\n")));
    }
    // An exercise, and an ordinary paragraph.
    for (text, expected) in [
        ("::: {.exercise}\nFind it.\n:::\n", "::: {.exercise}\nFind it.\n\n::: {.answer lines=\"6\"}\n:::\n:::\n"),
        ("Find it.\n\nEnd.\n", "Find it.\n\n::: {.answer lines=\"6\"}\n:::\n\nEnd.\n"),
    ] {
        let (_place, mut open) = open(text);
        caret_at(&mut open, 0, 0);
        open.input(Input::PutBlock(Box::new(BlockKind::Answer(Default::default())))).expect("put");
        assert_eq!(decker_doc::format::write(open.document()).expect("written"), expected);
    }
}
