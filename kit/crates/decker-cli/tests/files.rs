//! The command line on documents and presentations kept as one file: every command takes a
//! `.dkw` or `.dks` file where it takes a folder.

use std::path::Path;
use std::process::{Command, Output};

/// Runs `decker` with arguments, with the working folders kept in a folder of the test.
fn decker(home: &Path, arguments: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_decker"))
        .args(arguments)
        .env("DECKER_CONFIG_FOLDER", home.join("config"))
        .output()
        .expect("the program runs")
}

/// Runs `decker` and says it succeeded; gives what it printed.
fn succeeds(home: &Path, arguments: &[&std::ffi::OsStr]) -> String {
    let output = decker(home, arguments);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A document file made from a folder, under a name with a space and an accent.
fn document(home: &Path) -> std::path::PathBuf {
    let folder = home.join("source");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("document.md"), "# Mémoire\n\nL'eau profonde.\n").expect("text");
    let file = home.join("Mon mémoire.dkw");
    decker_container::pack(&folder, &file, decker_container::Kind::Document).expect("packed");
    file
}

#[test]
fn a_document_file_is_typeset_checked_and_exported_beside_itself() {
    let home = tempfile::tempdir().expect("a folder");
    let file = document(home.path());

    succeeds(home.path(), &["typeset".as_ref(), file.as_os_str()]);
    let pdf = std::fs::read(home.path().join("Mon mémoire.pdf")).expect("the PDF is beside the file");
    assert!(pdf.starts_with(b"%PDF"));
    let printed = succeeds(home.path(), &["check".as_ref(), file.as_os_str()]);
    assert!(printed.contains("1 page"), "{printed}");
    succeeds(home.path(), &["export".as_ref(), file.as_os_str(), "--to".as_ref(), "word".as_ref()]);
    assert!(home.path().join("Mon mémoire.docx").is_file());
    succeeds(home.path(), &["export".as_ref(), file.as_os_str(), "--to".as_ref(), "latex".as_ref()]);
    assert!(home.path().join("Mon mémoire-latex/main.tex").is_file());
    // Nothing was left in the folder of working copies, and the file is as it was.
    let left = std::fs::read_dir(home.path().join("config/open")).map(|entries| entries.count()).unwrap_or(0);
    assert_eq!(left, 0);
}

#[test]
fn a_file_of_another_format_is_imported_as_a_document_file_by_default() {
    let home = tempfile::tempdir().expect("a folder");
    let source = home.path().join("note finale.md");
    std::fs::write(&source, "# Title\n\nSome words.\n").expect("a source");
    succeeds(home.path(), &["import".as_ref(), source.as_os_str()]);
    let made = home.path().join("note finale.dkw");
    assert!(made.is_file(), "one file, not a folder");
    assert_eq!(decker_container::peek(&made).expect("a decker file"), decker_container::Kind::Document);

    // A place without the ending is a folder, as before.
    succeeds(
        home.path(),
        &["import".as_ref(), source.as_os_str(), "-o".as_ref(), home.path().join("dossier").as_os_str()],
    );
    assert!(home.path().join("dossier/document.md").is_file());
    // A document is not written as a presentation file.
    let wrong = decker(
        home.path(),
        &["import".as_ref(), source.as_os_str(), "-o".as_ref(), home.path().join("x.dks").as_os_str()],
    );
    assert!(!wrong.status.success());
}
