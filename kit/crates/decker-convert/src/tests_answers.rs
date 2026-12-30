//! Answer spaces and the answer booklet in the files made for other programs: every format has the numbers, the points and
//! the spaces, and a booklet has none of the questions' words.

use std::path::Path;

use decker_doc::{Asked, Document, Printed};

use crate::docx::tests::PICTURE;
use crate::tests_editions::{everything_in, says, unpacked};

/// A paper with a space of each form.
const PAPER: &str = "+++
[editions.single]

[editions.booklet]
answers = \"booklet\"

[editions.key]
shows = [\"solution\"]
answers = \"booklet\"
+++

Archimedes.

1.  Find Archimedes. $$ a = \"Archimedes\" $$

    ::: {.answer lines=\"25\" points=\"2\"}
    :::

2.  Archimedes again.

    ![Archimedes](pump.png)

    ::: {.answer squares=\"3cm\" points=\"1.5\"}
    :::

    ::: {.solution}
    Bernoulli.
    :::

::: {.exercise}
Archimedes, for the last time.

::: {.answer box=\"4cm\" points=\"1\"}
:::
:::
";

/// An edition of the paper.
fn paper(edition: &str) -> Document {
    let document = decker_doc::format::read(PAPER, &Default::default()).expect("a document");
    let asked = Asked { edition: Some(edition), ..Default::default() };
    let printed = Printed::new(&document, asked).expect("an edition");
    printed.with_names().clone()
}

/// Exports an edition in every format, each in a folder of this one named after it.
fn exported(edition: &str, to: &Path) {
    let (document, folder) = (paper(edition), tempfile::tempdir().expect("a folder"));
    let from = folder.path();
    std::fs::write(from.join("pump.png"), PICTURE).expect("written");
    crate::docx::export(&Printed::of(&document), from, &to.join("word/paper.docx")).expect("exported");
    crate::latex::export(&Printed::of(&document), from, &to.join("latex")).expect("exported");
    crate::pandoc::export(&Printed::of(&document), from, &to.join("pandoc/main.md")).expect("exported");
    let (engine, options) = (decker_typeset::Engine::new(), decker_typeset::Options::default());
    let files = decker_typeset::Files::folder(from);
    crate::typst_project::export(&engine, &Printed::of(&document), &files, &options, &to.join("typst"))
        .expect("exported");
}

#[test]
fn a_booklet_has_the_points_and_none_of_the_words_in_every_format() {
    for (edition, has_questions, has_solutions) in
        [("single", true, false), ("booklet", false, false), ("key", false, true)]
    {
        let to = tempfile::tempdir().expect("a folder");
        exported(edition, to.path());
        for format in ["word", "latex", "pandoc", "typst"] {
            let written = everything_in(&to.path().join(format));
            let has = |word: &str| says(&written, word);
            assert_eq!(has("Archimedes") || has("pump.png"), has_questions, "{edition} in {format}");
            assert_eq!(has("Bernoulli"), has_solutions, "{edition} in {format}");
            for points in ["2\u{a0}points", "1.5\u{a0}points", "1\u{a0}point"] {
                assert!(has(points) || has(&points.replace('\u{a0}', "~")), "{edition} in {format}: {points}");
            }
        }
    }
}

#[test]
fn latex_draws_the_spaces_with_commands_of_its_own() {
    let latex = crate::latex::write(&Printed::of(&paper("single"))).tex;
    for name in ["answerlines", "answersquares", "answerbox"] {
        assert_eq!(latex.matches(&format!("\\newcommand{{\\{name}}}")).count(), 1, "{latex}");
    }
    assert!(!latex.contains("answerblank"), "{latex}");
    // More lines than a page has are cut in two.
    assert!(latex.contains("\\answerlines{16.01cm}\n\\answerlines{4.01cm}"), "{latex}");
    // The key has the solution in the place of the space.
    let key = crate::latex::write(&Printed::of(&paper("key"))).tex;
    assert!(!key.contains("answersquares") && key.contains("\\begin{solution}"), "{key}");
}

#[test]
fn word_keeps_the_question_on_the_page_of_its_space() {
    let folder = tempfile::tempdir().expect("a folder");
    let word = crate::docx::write(&Printed::of(&paper("booklet")), folder.path()).expect("written").bytes;
    let mut parts = Vec::new();
    unpacked("paper.docx".into(), word, &mut parts);
    let body = parts.iter().find(|(name, _)| name == "word/document.xml").expect("the body");
    let body = String::from_utf8_lossy(&body.1);
    // The 25 lines, and the table of 6 rows.
    assert_eq!(body.matches("<w:between ").count(), 25, "{body}");
    assert_eq!(body.matches("<w:cantSplit/>").count(), 6);
    // The number of the question, its points, and all the lines but the last.
    let first = body.split("<w:tbl>").next().unwrap_or_default();
    assert!(first.matches("<w:keepNext/>").count() >= 26, "{first}");
}
