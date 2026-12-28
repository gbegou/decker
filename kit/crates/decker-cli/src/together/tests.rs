//! Two people who work on one document from the command line.

use std::path::Path;

use clap::Parser;

/// Runs a command as a person types it.
fn run(words: &[&str]) -> Result<(), String> {
    crate::done(crate::Arguments::parse_from([&["decker"], words].concat()).command, false)
}

/// The text of a document in a folder.
fn text(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("document.md")).expect("the text")
}

#[test]
fn two_people_share_a_document_from_the_command_line() {
    let place = tempfile::tempdir().expect("a folder");
    let at = |name: &str| place.path().join(name).display().to_string();
    let (ana, ben, shared) = (at("ana"), at("ben"), at("shared"));
    std::fs::create_dir(&ana).expect("made");
    std::fs::write(Path::new(&ana).join("document.md"), "The tank is deep.\n\nIt is cold.\n").expect("written");

    assert!(run(&["send", &ana]).is_err(), "it is not shared yet");
    run(&["share", &ana, &shared, "--author", "Ana"]).expect("shared");
    run(&["send", &ana, "--author", "Ana"]).expect("sent");
    run(&["join", &shared, &ben]).expect("joined");
    let changed = text(Path::new(&ben)).replace("deep", "very deep");
    std::fs::write(Path::new(&ben).join("document.md"), changed).expect("written");
    run(&["send", &ben, "--author", "Ben"]).expect("sent");

    run(&["receive", &ana, "--author", "Ana"]).expect("received");
    assert!(text(Path::new(&ana)).contains("author=\"Ben\""), "{}", text(Path::new(&ana)));
    let refused = run(&["send", &ana]).expect_err("something waits");
    assert!(refused.contains("1 received change waits"), "{refused}");
    run(&["compare", &ana]).expect("compared");
    run(&["review", &ana, "--accept"]).expect("accepted");
    assert!(text(Path::new(&ana)).contains("The tank is very deep."));
    run(&["send", &ana]).expect("sent");
    run(&["versions", &ana]).expect("listed");
}

#[test]
fn a_choice_outside_the_text_is_made_from_the_command_line() {
    let place = tempfile::tempdir().expect("a folder");
    let folder = place.path().display().to_string();
    let head = "+++\ntitle = \"Mine\"\n\n[[differences]]\nid = 2\nof = \"title\"\nname = \"title\"\nauthor = \"Ben\"\n\
                theirs = \"title = \\\"His\\\"\"\n+++\n\nText.\n";
    std::fs::write(place.path().join("document.md"), head).expect("written");
    assert!(run(&["review", &folder, "--keep", "theirs", "--choice", "7"]).is_err());
    run(&["review", &folder, "--keep", "theirs", "--choice", "2"]).expect("chosen");
    let text = text(place.path());
    assert!(text.contains("title = \"His\"") && !text.contains("differences"), "{text}");
}
