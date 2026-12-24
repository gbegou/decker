//! The formulas and the pieces of LaTeX of the corpus (`kit/tests/corpus`), converted and
//! compared with what each case says.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_convert::math::{from_latex, latex};
use decker_corpus::check_folder;
use decker_typeset::{Engine, Files};

#[test]
fn formulas_are_exported_as_the_corpus_says() {
    check_folder("formulas/typst-to-latex", |case| {
        let notations: Vec<(&str, usize)> = case
            .part("notations")
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once(' ').and_then(|(name, arity)| Some((name, arity.parse().ok()?))))
            .collect();
        let known = |name: &str| notations.iter().find(|(one, _)| *one == name).map(|(_, arity)| *arity);
        let given = match latex::convert(case.part("typst")?, &known) {
            Ok(converted) => converted.latex,
            Err(_) if case.has("error") => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        if case.part("latex").is_ok_and(|expected| expected == given) {
            Ok(())
        } else {
            Err(format!("got: {given}").into())
        }
    });
}

/// A formula as it is drawn, alone on a page: two sources that draw the same are the same
/// formula, however they are spelled (`plus.o`, `plus.circle`).
fn drawn(engine: &Engine, formula: &str) -> Result<Option<String>, String> {
    let source = format!("#set page(width: auto, height: auto)\n$ {formula} $\n");
    let page = engine.compile(&source, &Files::none()).map_err(|error| format!("it cannot be typeset: {error}"))?;
    Ok(page.svg(0))
}

#[test]
fn formulas_are_imported_as_the_corpus_says() {
    let engine = Engine::new();
    check_folder("formulas/latex-to-typst", |case| {
        let given = from_latex::to_typst(case.part("latex")?).typst;
        let expected = case.part("typst")?;
        // What is imported must always be typeset; what the case says is only compared.
        let mine = drawn(&engine, &given).map_err(|error| format!("{given}: {error}"))?;
        let same = given == expected || drawn(&engine, expected).is_ok_and(|theirs| mine == theirs);
        if same {
            Ok(())
        } else {
            Err(format!("expected: {expected}\n    got:      {given}").into())
        }
    });
}

#[test]
fn pieces_of_latex_are_read_as_the_document_the_corpus_says() {
    let folder = decker_corpus::corpus_root().join("latex-to-document");
    // `DECKER_CORPUS=write` writes what comes out in the cases, to be read before it is kept.
    let writing = std::env::var("DECKER_CORPUS").is_ok_and(|value| value == "write");
    check_folder("latex-to-document", |case| {
        let latex = case.part("latex")?;
        let whole = if latex.contains("\\documentclass") {
            latex.to_string()
        } else {
            format!("\\documentclass{{article}}\n\\begin{{document}}\n{latex}\n\\end{{document}}\n")
        };
        let place = tempfile::tempdir()?;
        std::fs::write(place.path().join("main.tex"), whole)?;
        let imported =
            decker_convert::from_latex::import(&place.path().join("main.tex"), &place.path().join("document"))?;
        let written = decker_doc::format::write(&imported.document)?;
        // The header of a body alone is that of the article class, in each case the same.
        let document = match written.split_once("\n+++\n\n") {
            Some((_, body)) if !latex.contains("\\documentclass") => body.to_string(),
            _ => written.clone(),
        };
        let problems: Vec<String> =
            imported.diagnostics.iter().map(|one| format!("{}: {}", one.code, one.message)).collect();
        let problems = problems.join("\n");
        if writing {
            let path = folder.join(format!("{}.case", case.name));
            let mut text =
                format!("{}\n\n=== latex\n{latex}\n=== document\n{}\n", case.description, document.trim_end());
            if !problems.is_empty() {
                text.push_str(&format!("=== problems\n{problems}\n"));
            }
            std::fs::write(path, text)?;
            return Ok(());
        }
        // The document it gives is a document decker reads back as it is.
        let again = decker_doc::format::read(&written, &Default::default())?;
        assert_eq!(decker_doc::format::write(&again)?, written, "{}", case.name);
        if document.trim_end() != case.part("document")?.trim_end() {
            return Err(format!("the document is now:\n{document}").into());
        }
        if problems != case.part("problems").unwrap_or_default().trim_end() {
            return Err(format!("the problems are now:\n{problems}").into());
        }
        Ok(())
    });
}
