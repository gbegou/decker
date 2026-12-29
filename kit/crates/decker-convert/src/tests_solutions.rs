//! The solutions in the files made for other programs: none of their words when they are hidden, and numbers of
//! their own when they are shown.

use std::collections::BTreeSet;
use std::io::{Cursor, Read as _};
use std::path::Path;

use decker_doc::{Document, Solutions};

use crate::docx::tests::PICTURE;

/// A word of every solution, and the name of a picture that only a solution shows.
const SECRETS: [&str; 2] = ["Bernoulli", "answer.png"];

/// Two questions with their solutions, one of which holds several blocks in an item of a list.
const PAPER: &str = "+++
title = \"Pumps\"

[[pictures]]
file = \"answer.png\"
credit = \"From Bernoulli\"
+++

1.  Find the speed.

    ::: {.solution}
    By Bernoulli, one,

    two for Bernoulli:

    $$ v = 3 quad \"Bernoulli\" $$ {#eq:v}

    ![Bernoulli](answer.png){#fig:v}

    1.  Bernoulli again.

    From @eq:v and @fig:v.
    :::

2.  Find the flow.

::: {.solution name=\"Bernoulli\"}
Bernoulli.
:::

$$ q = 1 $$ {#eq:q}

![The pump](pump.png){#fig:q}

See @eq:q and @fig:q.
";

/// The paper, its solutions hidden or shown, in a folder with its pictures.
fn paper(solutions: Solutions) -> (Document, tempfile::TempDir) {
    let mut document = decker_doc::format::read(PAPER, &BTreeSet::new()).expect("a document");
    document.meta.solutions = solutions;
    let folder = tempfile::tempdir().expect("a folder");
    for name in ["answer.png", "pump.png"] {
        std::fs::write(folder.path().join(name), PICTURE).expect("written");
    }
    (document, folder)
}

/// The name and the bytes of every file in a folder, and of those inside the archives among them.
fn everything_in(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("an entry")) {
        if entry.path().is_dir() {
            found.extend(everything_in(&entry.path()));
        } else {
            unpacked(
                entry.file_name().to_string_lossy().into(),
                std::fs::read(entry.path()).expect("read"),
                &mut found,
            );
        }
    }
    found
}

/// Adds a file, and what it holds when it is an archive.
fn unpacked(name: String, bytes: Vec<u8>, found: &mut Vec<(String, Vec<u8>)>) {
    if bytes.starts_with(b"PK") {
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).expect("an archive");
        for rank in 0..archive.len() {
            let mut file = archive.by_index(rank).expect("an entry");
            let mut inside = Vec::new();
            file.read_to_end(&mut inside).expect("read");
            let inner = file.name().to_string();
            unpacked(inner, inside, found);
        }
    }
    found.push((name, bytes));
}

/// Whether a word is in one of the files, or in its name.
fn says(files: &[(String, Vec<u8>)], word: &str) -> bool {
    let holds = |bytes: &[u8]| bytes.windows(word.len()).any(|window| window == word.as_bytes());
    files.iter().any(|(name, bytes)| name.contains(word) || holds(bytes))
}

/// Exports the paper with its solutions hidden, then shown, and looks for their words in all that is written.
fn hides_and_shows(export: impl Fn(&Document, &Path, &Path)) {
    for solutions in [Solutions::Hide, Solutions::Show] {
        let (document, from) = paper(solutions);
        let to = tempfile::tempdir().expect("a folder");
        export(&document, from.path(), to.path());
        let written = everything_in(to.path());
        assert!(says(&written, "Find the flow"), "the questions");
        assert_eq!(says(&written, SECRETS[0]), solutions == Solutions::Show, "{solutions:?}");
        if solutions == Solutions::Hide {
            assert!(!says(&written, SECRETS[1]), "the picture of a solution");
        }
    }
}

#[test]
fn a_word_file_has_no_hidden_solution_nor_in_the_copy_it_keeps() {
    hides_and_shows(|document, from, to| {
        crate::docx::export(document, None, None, from, &to.join("paper.docx")).expect("exported");
    });
}

#[test]
fn a_latex_folder_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        crate::latex::export(document, None, from, to).expect("exported");
    });
}

#[test]
fn the_markdown_for_pandoc_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        crate::pandoc::export(document, None, from, &to.join("main.md")).expect("exported");
    });
}

#[test]
fn a_typst_project_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        let files = decker_typeset::Files::folder(from);
        let options = decker_typeset::Options::default();
        crate::typst_project::export(&decker_typeset::Engine::new(), document, &files, &options, to).expect("exported");
    });
}

#[test]
fn what_a_solution_numbers_leaves_the_other_numbers_as_they_are() {
    let (document, folder) = paper(Solutions::Show);
    let latex = crate::latex::write(&document, None).tex;
    assert!(latex.contains("\\newenvironment{solution}"), "{latex}");
    assert!(latex.contains("\\begin{solution}[Bernoulli]\nBernoulli.\n\\end{solution}"), "{latex}");
    let markdown = crate::pandoc::write(&document, None).markdown;
    assert!(markdown.contains("\\tag{S1}") && markdown.contains("Figure S1: Bernoulli"), "{markdown}");
    assert!(markdown.contains("{#eq:q}") && markdown.contains("{#fig:q}"), "{markdown}");
    let word = crate::docx::write(&document, None, folder.path()).expect("written").bytes;
    let mut parts = Vec::new();
    unpacked("paper.docx".into(), word, &mut parts);
    let body = parts.iter().find(|(name, _)| name == "word/document.xml").expect("the body");
    let body = String::from_utf8_lossy(&body.1);
    // One counted figure and one counted formula: those of the solution have their number written.
    assert_eq!(body.matches("SEQ Figure").count(), 1, "{body}");
    assert_eq!(body.matches("SEQ Equation").count(), 1);
    assert!(body.contains(">S1<"));
}
