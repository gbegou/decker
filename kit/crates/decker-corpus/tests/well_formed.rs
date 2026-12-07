//! Checks the corpus itself: every case of every folder reads, and has the parts its folder
//! asks for. The tests of the crates that use a folder check what the cases say; this one
//! only guards the files, so that a case added by hand with a slip is caught at once.
//!
//! A file under `tests/` of a crate is an "integration test": a separate program that uses
//! the crate as any other crate would, through its public interface only.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_corpus::{check_folder, Case};

/// Asks a case for each of the parts named.
fn has_parts(case: &Case, parts: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    for part in parts {
        case.part(part)?;
    }
    Ok(())
}

#[test]
fn typst_to_latex_cases_have_a_formula_and_a_result() {
    let outcome = check_folder("formulas/typst-to-latex", |case| {
        has_parts(case, &["typst"])?;
        // A formula is converted or refused, never both.
        match (case.has("latex"), case.has("error")) {
            (true, false) | (false, true) => Ok(()),
            _ => Err("needs one of the parts `latex` and `error`".into()),
        }
    });
    assert!(outcome.passed > 100);
}

#[test]
fn notations_of_a_case_are_a_name_and_a_number_of_arguments() {
    check_folder("formulas/typst-to-latex", |case| {
        let Ok(notations) = case.part("notations") else { return Ok(()) };
        for line in notations.lines() {
            // `split_once` cuts a text at the first separator, giving both sides.
            let arity = line.split_once(' ').map(|(_, arity)| arity.parse::<usize>());
            if !matches!(arity, Some(Ok(_))) {
                return Err(format!("`{line}` is not `name arity`").into());
            }
        }
        Ok(())
    });
}

#[test]
fn latex_to_typst_cases_have_both_formulas() {
    let outcome = check_folder("formulas/latex-to-typst", |case| has_parts(case, &["latex", "typst"]));
    assert!(outcome.passed > 400);
}

#[test]
fn latex_to_document_cases_have_their_source_and_a_reference() {
    check_folder("latex-to-document", |case| has_parts(case, &["latex", "old-markdown"]));
}
