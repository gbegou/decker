//! Tests of what the export does with the letters pdfLaTeX has no font for, and with bibliographies
//! written for other programs. LaTeX typesets each, where it is installed.

use std::path::Path;
use std::process::Command;

use super::tests::{read, run};
use super::{export, Engine, Written};
use decker_doc::Printed;

/// A bibliography as Zotero and JabRef write it: for BibLaTeX, with a key given twice and signs in titles.
const ENTRIES: &str = "@article{smith, author = {Smith, John}, title = {Waves of H₂O with α ≤ 1}, \
                       journaltitle = {Tides}, date = {2020-03-15}}\n\
                       @book{smith, title = {Another}, date = {1999}}\n\
                       @book{zak, author = {Łukasz Żak and others}, title = {Tides}, publisher = {P}, year = {1998}}\n";

/// Exports a document and its bibliography into `folder/exported`.
fn exported(folder: &Path, body: &str) -> (Written, Vec<String>) {
    let from = folder.join("paper");
    std::fs::create_dir_all(&from).expect("made");
    std::fs::write(from.join("references.bib"), ENTRIES).expect("written");
    let text = format!("+++\ntitle = \"Tides\"\nbibliography = [\"references.bib\"]\n+++\n{body}\n");
    export(&Printed::of(&read(&text)), &from, &folder.join("exported")).expect("exported")
}

/// Whether the machine has a program.
fn has(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok()
}

#[test]
fn signs_and_entries_of_other_programs_are_typeset_by_pdflatex() {
    let place = tempfile::tempdir().expect("a folder");
    let body = "Water, H₂O, at 20 °C ≤ α. As @smith and @zak say.\n\n```python\né = 1 # ≤\n```";
    let (written, files) = exported(place.path(), body);
    assert_eq!((written.engine, files.len()), (Engine::Pdf, 2), "{files:?}");
    assert_eq!(written.diagnostics.len(), 2, "{:?}", written.diagnostics);
    assert!(written.diagnostics[0].message.contains("smith"), "{:?}", written.diagnostics);
    let to = place.path().join("exported");
    if !has("pdflatex") || !has("bibtex") {
        return;
    }
    assert!(run("pdflatex", "main.tex", &to), "{}", written.tex);
    let bibtex = Command::new("bibtex").arg("main").current_dir(&to).output().expect("bibtex runs");
    let list = std::fs::read_to_string(to.join("main.bbl")).unwrap_or_default();
    assert!(bibtex.status.success(), "{}", String::from_utf8_lossy(&bibtex.stdout));
    assert!(list.contains("Tides}, March 2020") || list.contains("March 2020"), "{list}");
    assert!(list.contains("Żak et~al.(1998)"), "{list}");
    assert!(run("pdflatex", "main.tex", &to) && run("pdflatex", "main.tex", &to), "{list}");
}

#[test]
fn a_document_in_other_scripts_is_written_for_lualatex() {
    let place = tempfile::tempdir().expect("a folder");
    let (written, files) = exported(place.path(), "Волна, 波は進む, موجة.\n\n```\n波 = 1\n```");
    assert_eq!(written.engine, Engine::Lua);
    assert!(written.tex.starts_with("% !TEX program = lualatex\n"), "{}", written.tex);
    assert!(!written.tex.contains("inputenc"), "{}", written.tex);
    assert!(files.contains(&"README.txt".to_string()) && files.contains(&"latexmkrc".to_string()), "{files:?}");
    let said = &written.diagnostics[0];
    assert!(said.message.starts_with("pdfLaTeX has no font for"), "{said:?}");
    let to = place.path().join("exported");
    if has("lualatex") {
        assert!(
            run("lualatex", "main.tex", &to),
            "{}",
            std::fs::read_to_string(to.join("main.log")).unwrap_or_default()
        );
    }
}
