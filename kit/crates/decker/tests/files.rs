//! The command line on documents and presentations kept as one file: every command takes a
//! `.dkw` or `.dks` file where it takes a folder.

use std::path::Path;
use std::process::{Command, Output};

/// Runs `decker` with arguments, with the working folders kept in a folder of the test.
fn decker(home: &Path, arguments: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_decker"))
        .args(arguments)
        .env("DECKER_SETTINGS_FOLDER", home.join("config"))
        .env("DECKER_LANGUAGE", "en")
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
fn a_pdf_is_written_in_a_folder_that_is_made_for_it() {
    let home = tempfile::tempdir().expect("a folder");
    let (file, pdf) = (document(home.path()), home.path().join("out/été/final.pdf"));
    succeeds(home.path(), &["typeset".as_ref(), file.as_os_str(), "-o".as_ref(), pdf.as_os_str()]);
    assert!(pdf.is_file());
    // A file stands where the folder would go: the refusal is said.
    let inside = file.join("final.pdf");
    let refused = decker(home.path(), &["typeset".as_ref(), file.as_os_str(), "-o".as_ref(), inside.as_os_str()]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("Could not save"));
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

/// The sample presentation of the typesetter's tests, copied to a folder of the test.
fn talk(home: &Path) -> std::path::PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk");
    let to = home.join("talk");
    std::fs::create_dir_all(&to).expect("a folder");
    for file in std::fs::read_dir(from).expect("the sample") {
        let file = file.expect("a file");
        std::fs::copy(file.path(), to.join(file.file_name())).expect("copied");
    }
    to
}

#[test]
fn a_presentation_is_written_as_notes_pictures_and_a_typst_project() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = talk(home.path());
    let run = |arguments: &[&str]| {
        let mut all: Vec<&std::ffi::OsStr> = vec![arguments[0].as_ref(), folder.as_os_str()];
        all.extend(arguments[1..].iter().map(std::convert::AsRef::<std::ffi::OsStr>::as_ref));
        succeeds(home.path(), &all)
    };
    let pdf = home.path().join("for me.pdf").display().to_string();
    let said = run(&["typeset", "--with-notes", "-o", &pdf]);
    assert!(said.contains("(3 pages)"), "{said}");

    let pdf = home.path().join("on paper.pdf").display().to_string();
    assert!(run(&["typeset", "--per-page", "2", "--lines", "-o", &pdf]).contains("(2 pages)"));

    // The notes beside the PDF of the talk, by page.
    let pdf = home.path().join("talk.pdf").display().to_string();
    run(&["typeset", "--per-click", "--notes", "-o", &pdf]);
    let notes = std::fs::read_to_string(home.path().join("talk.notes.md")).expect("the notes");
    assert_eq!(notes, "# 1\n\nStart with the photograph.\n");

    // One picture a slide, or one a click.
    run(&["export", "--to", "svg"]);
    let first = std::fs::read_to_string(home.path().join("talk-svg/slide-01.svg")).expect("a drawing");
    assert!(first.starts_with("<svg"));
    run(&["export", "--to", "png", "--per-click"]);
    let mut names: Vec<String> = std::fs::read_dir(home.path().join("talk-png"))
        .expect("the folder")
        .map(|file| file.expect("a file").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["slide-01-0.png", "slide-02-0.png", "slide-02-1.png", "slide-02-2.png", "slide-03-0.png"]);

    run(&["export", "--to", "typst"]);
    for file in ["main.typ", "decker.typ", "slides.typ", "notations.typ", "references.bib", "tank.png"] {
        assert!(home.path().join("talk-typst").join(file).is_file(), "{file}");
    }
    // A slide for the handout alone has the number it is printed with, and moves none of the talk's.
    let file = folder.join("presentation.toml");
    let text = std::fs::read_to_string(&file).expect("the presentation");
    let second = text.match_indices("[[slides]]\n").nth(1).expect("a second slide").0 + "[[slides]]\n".len();
    let numbers_with_second = |tag: &str| {
        std::fs::write(&file, format!("{}only = [\"{tag}\"]\n{}", &text[..second], &text[second..])).expect("written");
        let info = run(&["info"]);
        let first = |line: &str| line.split_whitespace().next().map(str::to_string);
        (info.lines().skip(3).take(3).filter_map(first).collect::<Vec<_>>(), info)
    };
    assert_eq!(numbers_with_second("handout").0, ["1", "1.1", "2"]);
    // A slide that nobody sees has no number, and moves no other.
    let (numbers, info) = numbers_with_second("draft");
    assert_eq!(numbers, ["1", "-", "2"], "{info}");
    assert!(info.contains("3 slides, 2 clicks") && info.contains("Why the sea rises"), "{info}");
    assert!(info.ends_with("Editions: talk, handout, all\n"), "{info}");
    // A format of documents is refused in words.
    let refused = decker(home.path(), &["export".as_ref(), folder.as_os_str(), "--to".as_ref(), "word".as_ref()]);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("powerpoint, svg, png or typst"));
}

#[test]
fn a_command_answers_in_the_language_of_the_interface() {
    let home = tempfile::tempdir().expect("a folder");
    let file = document(home.path());
    std::fs::create_dir_all(home.path().join("config")).expect("a folder");
    std::fs::write(home.path().join("config/settings.toml"), "language = \"fr\"\n").expect("settings");
    let said = |arguments: &[&std::ffi::OsStr]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_decker"));
        command.args(arguments).env("DECKER_SETTINGS_FOLDER", home.path().join("config")).env_remove("DECKER_LANGUAGE");
        let output = command.output().expect("the program runs");
        String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned()
    };
    assert_eq!(said(&["info".as_ref(), file.as_os_str()]).lines().next(), Some("3 mots, 2 blocs"));
    let refused = said(&[
        "review".as_ref(),
        file.as_os_str(),
        "--keep".as_ref(),
        "mine".as_ref(),
        "--choice".as_ref(),
        "9".as_ref(),
    ]);
    assert_eq!(refused.trim(), "decker: Il n’y a pas de choix 9. `decker review` les liste.");
}
