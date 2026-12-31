//! Answer spaces: written and read, and what each edition of a paper makes of them.

use decker_doc::format::{read, write};
use decker_doc::{AnswerForm, AnswerSpace, Answers, Asked, Document, Edition, ExamPart, Printed};

/// A document read from its text.
fn document(text: &str) -> Document {
    read(text, &Default::default()).expect("a document")
}

/// The blocks of an edition of a document, as text.
fn printed(document: &Document, edition: &str) -> String {
    let one = Printed::new(document, Asked { edition: Some(edition), ..Asked::default() }).expect("an edition");
    let text = write(one.with_names()).expect("written");
    text.rsplit_once("+++\n").map_or(text.as_str(), |(_, blocks)| blocks).trim().to_string()
}

/// The first answer space of a text.
fn answer(text: &str) -> AnswerSpace {
    *document(text).blocks()[0].kind.answer().expect("an answer space")
}

#[test]
fn an_answer_space_says_its_form_its_size_and_its_points() {
    let space = |form, size, points| AnswerSpace { form, size, points };
    let read = [
        ("", space(AnswerForm::Lines, 6.0, None)),
        (" lines=\"4\" points=\"2,5\"", space(AnswerForm::Lines, 4.0, Some(2.5))),
        (" height=\"50 mm\"", space(AnswerForm::Blank, 5.0, None)),
        (" box=\"3\"", space(AnswerForm::Box, 3.0, None)),
        (" squares=\"4.5cm\"", space(AnswerForm::Squares, 4.5, None)),
        (" space=\"none\" points=\"1\"", space(AnswerForm::None, 0.0, Some(1.0))),
    ];
    for (attributes, expected) in read {
        assert_eq!(answer(&format!("::: {{.answer{attributes}}}\n:::\n")), expected, "{attributes}");
    }
    // A value that says nothing stays as it was written; words between the lines are no space.
    let text = "::: {.answer height=\"tall\" lines=\"6\"}\n:::\n";
    assert_eq!(write(&document(text)).expect("written"), text);
    assert!(!document("::: {.answer}\nIt is 4.\n:::\n").has_answers());
}

const PAPER: &str = "\
+++
title = \"Midterm\"

[editions.questions]
answers = \"none\"

[editions.booklet]
answers = \"booklet\"

[editions.single]

[editions.key]
shows = [\"solution\"]

[editions.corrected]
shows = [\"solution\"]
answers = \"booklet\"
+++

# Rules

Write in ink.

# Gate {#sec:gate}

A gate holds water.

1.  Find the force.

    $$ F = 2 $$ {#eq:force}

    ::: {.answer lines=\"4\" points=\"2\"}
    :::

    ::: {.solution}
    By @eq:force and @sec:gate.
    :::

2.  Read this.

3.  Then:
    1.  Say why.
    2.  Say when.

        ::: {.answer box=\"3cm\"}
        :::

::: {.exercise}
Take a breath.
:::

::: {.exercise name=\"Pump\"}
Size it.

::: {.answer space=\"none\" points=\"1\"}
:::
:::

# Formulas

None.
";

#[test]
fn the_questions_and_the_single_booklet_say_the_points() {
    let document = document(PAPER);
    let questions = printed(&document, "questions");
    assert!(questions.contains("::: {.answer space=\"none\" points=\"2\"}"), "{questions}");
    assert!(!questions.contains("box=") && !questions.contains("lines=") && !questions.contains("solution"));
    let single = printed(&document, "single");
    assert!(single.contains("lines=\"4\" points=\"2\"") && single.contains("box=\"3cm\""), "{single}");
}

#[test]
fn a_booklet_has_the_numbers_of_the_paper_and_none_of_its_words() {
    let expected = "\
# Rules

# Gate {#sec:gate}

1.

    ::: {.answer lines=\"4\" points=\"2\"}
    :::

3.

    2.

        ::: {.answer box=\"3cm\"}
        :::

::: {.exercise}
:::

::: {.exercise name=\"Pump\"}
[]{}

::: {.answer space=\"none\" points=\"1\"}
:::
:::";
    assert_eq!(printed(&document(PAPER), "booklet"), expected);
}

#[test]
fn a_booklet_can_have_the_words_of_the_questions() {
    let text = PAPER.replace(
        "answers = \"booklet\"\n\n[editions.single]",
        "answers = \"booklet\"\nquestion_text = true\n\n[editions.single]",
    );
    let booklet = printed(&document(&text), "booklet");
    assert!(booklet.contains("1. Find the force.\n") && booklet.contains("2. Say when."), "{booklet}");
    assert!(!booklet.contains("Read this") && !booklet.contains("A gate holds"), "{booklet}");
}

#[test]
fn a_solution_takes_the_place_of_the_space_and_names_what_the_booklet_has_not() {
    let document = document(PAPER);
    let key = printed(&document, "key");
    assert!(key.contains("::: {.answer space=\"none\" points=\"2\"}") && key.contains("By @eq:force"), "{key}");
    assert!(key.contains("box=\"3cm\""), "that question has no solution: {key}");
    let corrected = printed(&document, "corrected");
    assert!(corrected.contains("By Equation\u{a0}(1) and @sec:gate."), "{corrected}");
    assert!(!corrected.contains("Find the force") && !corrected.contains("$$"), "{corrected}");
}

#[test]
fn a_paper_without_editions_offers_its_questions_and_its_booklet() {
    let document = document("1. Why?\n\n    ::: {.answer}\n    :::\n");
    let offered: Vec<String> = document.editions().into_iter().map(|edition| edition.id).collect();
    assert_eq!(offered, ["", "questions", "booklet", "all"]);
    assert_eq!(printed(&document, "questions"), "1. Why?");
    assert_eq!(printed(&document, "booklet"), "1.\n\n    ::: {.answer lines=\"6\"}\n    :::");
}

#[test]
fn an_entry_that_only_the_questions_cite_is_not_in_the_booklet() {
    let text = "1.  By [@ada].\n\n    ::: {.answer}\n    :::\n\n2.  By [@bob].\n\n    ::: {.answer}\n    :::\n\n\
                ::: {only=\"booklet\"}\nWrite here [@bob].\n:::\n";
    let mut document = document(text);
    let shows = vec!["booklet".to_string()];
    document.meta.editions = vec![{
        let exam = ExamPart { answers: Answers::Booklet, ..ExamPart::default() };
        Edition { shows, exam, ..Edition::default() }
    }];
    assert_eq!(Printed::of(&document).entries_left_out().iter().collect::<Vec<_>>(), ["ada"]);
    document.meta.editions[0].exam.answers = Answers::Space;
    assert!(Printed::of(&document).entries_left_out().is_empty());
}

#[test]
fn an_edition_that_only_closes_answer_spaces_prints_less_than_there_is() {
    let question = "1. Why?\n\n    ::: {.answer}\n    :::\n";
    let solved = format!("{question}\n    ::: {{.solution}}\n    So.\n    :::\n");
    let has_less = |text: &str, edition: &str| {
        let document = document(text);
        let asked = Asked { edition: Some(edition), ..Asked::default() };
        Printed::new(&document, asked).expect("an edition").has_less()
    };
    // The pages of the window have the spaces: a file cannot be made from them.
    assert!(has_less(&solved, "all") && has_less(question, "questions"));
    assert!(!has_less(question, "all"));
}
