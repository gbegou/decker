//! What an edition leaves out is in nothing the commands write. The commands do not go through the host, as the windows
//! do: they are run here as a person runs them, for the lines "at the command line" of
//! `docs/dev/architecture/ways-out.md`.

use std::path::Path;
use std::process::Command;

// The document, the presentation and their secret words are those of the tests of the host. `#[path]` says where the
// file is, since it is not in this folder.
#[path = "../../decker-host/tests/ways_out/secrets.rs"]
mod secrets;

use secrets::{all, beside, Ways, DECK, DOCUMENT, IN_DECK, IN_DOCUMENT, TANK, THEORY};

/// Runs `decker` in the folder of a test, and gives what it prints. An edition is added when one is asked for.
fn decker(home: &Path, edition: Option<&str>, arguments: &[&str]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_decker"));
    command
        .args(arguments)
        .current_dir(home)
        .env("DECKER_SETTINGS_FOLDER", home.join("config"))
        .env("DECKER_LANGUAGE", "en");
    command.args(edition.into_iter().flat_map(|edition| ["--edition", edition]));
    let output = command.output().expect("the program runs");
    let printed = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    assert!(output.status.success(), "{arguments:?} {edition:?}: {}", printed(&output.stderr));
    printed(&output.stdout)
}

/// Runs a command that writes a file or a folder there, and gives all that is in it.
fn made(home: &Path, edition: Option<&str>, name: &str, arguments: &[&str]) -> String {
    let to = home.join("made").join(edition.unwrap_or("usual")).join(name);
    decker(home, edition, &[arguments, &["-o", &to.to_string_lossy()]].concat());
    all("", &to)
}

/// Writes a document or a presentation in the folder `name` of a new folder.
fn written(name: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join(name);
    std::fs::create_dir_all(folder.join("chapters")).expect("made");
    beside(&folder);
    files.iter().for_each(|(name, text)| std::fs::write(folder.join(name), text).expect("written"));
    home
}

#[test]
fn no_command_writes_what_the_edition_of_a_document_leaves_out() {
    let files = [("document.md", DOCUMENT), ("chapters/theory.md", THEORY), ("chapters/tank.md", TANK)];
    let home = written("tides", &files);
    let home = home.path();
    let sources = ["tides", "tides/chapters/theory.md", "tides/chapters/tank.md"];
    let run = |way: &str, edition: Option<&str>| match way {
        "`decker typeset`" => made(home, edition, "whole.pdf", &["typeset", "tides"]),
        "`decker typeset --chapter`" => {
            // The whole first: the chapters are then built alone, from the pages it left in `chapters/.places`.
            made(home, edition, "again.pdf", &["typeset", "tides"]);
            let chapter = |name| made(home, edition, &format!("{name}.pdf"), &["typeset", "tides", "--chapter", name]);
            chapter("theory") + &chapter("tank")
        }
        "`decker typeset --typst`" => decker(home, edition, &["typeset", "tides", "--typst"]),
        _ => {
            let formats = [("latex", ""), ("typst", ""), ("pandoc", ""), ("word", ".docx")];
            let export = |(rank, source): (usize, &str)| {
                let export = |(format, ending)| {
                    let name = format!("{rank}-{format}{ending}");
                    made(home, edition, &name, &["export", source, "--to", format])
                };
                formats.map(export).concat()
            };
            sources.into_iter().enumerate().map(export).collect()
        }
    };
    Ways {
        chapter: "Documents, at the command line",
        words: &IN_DOCUMENT,
        editions: &[None, Some("client")],
        make: &run,
        tested: &[
            ("`decker typeset`", &["zulufile", "zulucomment"]),
            // Some pages of a PDF have no alt text, and those of the lists at the end are not those of the chapter.
            (
                "`decker typeset --chapter`",
                &["zulualt", "zulucomment", "zulucredit", "zuludescription", "zuluentry", "zulufile"],
            ),
            // One text, without what is in the files beside it.
            ("`decker typeset --typst`", &["zulucomment", "zuludescription", "zuluentry"]),
            ("`decker export`", &[]),
        ],
        elsewhere: &[],
    }
    .check();
}

#[test]
fn no_command_writes_what_the_edition_of_a_presentation_leaves_out() {
    let home = written("talk", &[("presentation.toml", DECK)]);
    let home = home.path();
    let run = |way: &str, edition: Option<&str>| match way {
        "`decker typeset`" => {
            let forms = [&["--per-click"][..], &[], &["--with-notes"], &["--per-page", "2"]];
            let pdf = |form: &[&str]| {
                let file = format!("talk{}", form.concat());
                let name = format!("{file}.pdf");
                let pdf = made(home, edition, &name, &[&["typeset", "talk", "--notes"][..], form].concat());
                let notes = home.join("made").join(edition.unwrap_or("usual")).join(format!("{file}.notes.md"));
                if notes.exists() {
                    pdf + &all("", &notes)
                } else {
                    pdf
                }
            };
            forms.map(pdf).concat()
        }
        "`decker typeset --typst`" => decker(home, edition, &["typeset", "talk", "--typst"]),
        _ => {
            let formats = [("powerpoint", ".pptx"), ("typst", ""), ("svg", ""), ("png", "")];
            let export = |(format, ending)| {
                made(home, edition, &format!("{format}{ending}"), &["export", "talk", "--to", format])
            };
            formats.map(export).concat()
        }
    };
    Ways {
        chapter: "Presentations, at the command line",
        words: &IN_DECK,
        editions: &[None, Some("talk"), Some("client")],
        make: &run,
        tested: &[
            ("`decker typeset`", &["zulufile", "zulucomment"]),
            ("`decker typeset --typst`", &["zulucomment", "zuludescription", "zuluentry", "zulunotes"]),
            ("`decker export`", &["zulucomment"]),
        ],
        elsewhere: &[],
    }
    .check();
}

#[test]
fn every_command_says_which_slides_were_left_out() {
    let deck = "width = 960.0\nheight = 540.0\ntitle = \"Tides\"\n[[slides]]\n[[slides]]\nonly = [\"talk\"]\n\
                [[slides]]\nonly = [\"draft\"]\n";
    let home = written("talk", &[("presentation.toml", deck)]);
    let said = |arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_decker"));
        command.args(arguments).current_dir(home.path());
        command.env("DECKER_SETTINGS_FOLDER", home.path().join("config")).env("DECKER_LANGUAGE", "en");
        let output = command.output().expect("the program runs");
        let said = [output.stdout, output.stderr].concat();
        assert!(output.status.success(), "{arguments:?}: {}", String::from_utf8_lossy(&said));
        String::from_utf8_lossy(&said).into_owned()
    };
    let draft = "One draft slide was left out.";
    for to in ["svg", "png", "typst"] {
        let said = said(&["export", "talk", "--to", to]);
        assert_eq!(said.matches("One slide was left out: it isn't in the handout.").count(), 1, "{to}: {said}");
        assert_eq!(said.matches(draft).count(), 1, "{to}: {said}");
    }
    for arguments in [&["export", "talk", "--to", "powerpoint"][..], &["typeset", "talk", "--per-click"]] {
        let said = said(arguments);
        assert!(said.contains(draft) && !said.contains("One slide was"), "the talk has the other: {said}");
    }
    assert!(said(&["typeset", "talk"]).contains("it isn't in the handout"));
}
