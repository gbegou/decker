//! A style chosen while a whole block is selected.

use decker_doc::edit::{Command, Shape};
use decker_session::{Input, Selection};

use super::{block, bodies, caret, caret_at, open, type_in};

#[test]
fn a_heading_chosen_on_the_table_of_contents_starts_after_it() {
    let (_place, mut open) = open("::: {.contents}\n:::\n\nLast.\n");
    let contents = block(&open, 0);
    open.input(Input::Select(Selection::Block(contents))).unwrap();
    assert!(open.input(Input::Shape(Shape::Heading(1))).unwrap());
    type_in(&mut open, "Introduction");
    assert_eq!(bodies(&open), ["<block>", "Introduction", "Last."]);
    assert_eq!(Shape::of(&open.document().blocks()[1].kind), Some(Shape::Heading(1)));
    assert_eq!(caret(&open), Some((1, 12)));
    // One undo for the words, one for the heading.
    open.input(Input::Undo).unwrap();
    open.input(Input::Undo).unwrap();
    assert_eq!(bodies(&open), ["<block>", "Last."]);
}

#[test]
fn an_empty_paragraph_after_the_block_becomes_the_heading() {
    let (_place, mut open) = open("$$ x $$\n\n[]{}\n");
    let equation = block(&open, 0);
    open.input(Input::Select(Selection::Block(equation))).unwrap();
    assert!(open.input(Input::Shape(Shape::Heading(2))).unwrap());
    assert_eq!(bodies(&open), ["<equation>", ""]);
    assert_eq!(caret(&open), Some((1, 0)));
}

#[test]
fn the_heading_of_the_caret_and_the_file_of_its_chapter_are_told() {
    let text = "Before.\n\n# Tank\n\n## Geometry\n\nDeep.\n\n# Flume\n\nLong.\n";
    let (_place, mut open) = open(text);
    let tank = block(&open, 1);
    open.run(Command::KeepInFiles { chapters: vec![tank] }, None).unwrap();
    let mut at = |rank: usize| {
        let here = block(&open, rank);
        open.input(Input::Select(Selection::Block(here))).unwrap();
        let shown = open.shown();
        let heading = shown.heading.and_then(|heading| open.document().index_of(heading));
        (heading, shown.chapter_file)
    };
    let tank = Some("chapters/tank.md".to_string());
    assert_eq!(at(0), (None, None), "before the first heading");
    assert_eq!(at(1), (Some(1), tank.clone()));
    assert_eq!(at(3), (Some(2), tank));
    assert_eq!(at(5), (Some(4), None), "this chapter is in the main file");
}

#[test]
fn what_a_reference_calls_a_chapter_the_list_calls_so() {
    let text = "+++\n[layout.headings]\nchapters = true\n+++\n\n# Tank {#sec:tank}\n\n## Walls {#sec:walls}\n";
    let (_place, mut open) = open(text);
    let offered: Vec<String> = open.names().after_at("sec", 5).into_iter().map(|one| one.candidate.detail).collect();
    assert_eq!(offered, ["Chapter 1: Tank", "Section 1.1: Walls"]);
}

#[test]
fn a_solution_chosen_in_a_question_goes_under_it() {
    let solution = || Input::Shape(Shape::Theorem("solution".into()));
    let (_place, mut open) = open("1. Why?\n\n    ::: {.answer}\n    :::\n\n2. How?\n");
    caret_at(&mut open, 0, 2);
    open.input(solution()).expect("chosen");
    type_in(&mut open, "So.");
    let written = decker_doc::format::write(open.document()).expect("written");
    assert!(
        written.contains(
            "1. Why?\n\n    ::: {.answer lines=\"6\"}\n    :::\n\n    ::: {.solution}\n    So.\n    :::\n\n2. How?"
        ),
        "{written}"
    );
    // Words outside a question become the solution, and so does an empty item.
    let (_place, mut open) = self::open("So it is.\n");
    caret_at(&mut open, 0, 2);
    open.input(solution()).expect("chosen");
    assert_eq!((open.document().blocks().len(), bodies(&open)[0].as_str()), (1, "So it is."));
}

#[test]
fn enter_leaves_a_solution_then_its_question_for_the_next_one() {
    let (_place, mut open) = open("1. Why?\n\n    ::: {.solution}\n    So.\n    :::\n");
    caret_at(&mut open, 1, 3);
    for _ in 0..3 {
        super::press(&mut open, decker_session::Key::Enter);
    }
    open.input(Input::Shape(Shape::Item { ordered: true })).expect("chosen");
    type_in(&mut open, "How?");
    let written = decker_doc::format::write(open.document()).expect("written");
    assert!(written.ends_with(":::\n\n2. How?\n"), "{written}");
}
