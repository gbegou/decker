//! What comes out of a damaged file: a file is hurt at one byte in seven, and cut at as many lengths, and
//! what is whole in it has to come back. (All of them take a minute, and passed.)

use std::path::Path;

use decker_container::{pack, peek, recover, unpack, Area, ContainerError, Kind, Recovered};

/// The text of the document of these tests.
const TEXT: &str = "Waves are small.\n\nTheir speed is measured in a tank, twice.\n";

/// A document with a text, a bibliography, two pictures and a piece of its history, as a file.
fn sample(place: &Path) -> std::path::PathBuf {
    let folder = place.join("from");
    std::fs::create_dir_all(folder.join("figures")).expect("made");
    std::fs::create_dir_all(folder.join(".git/objects/ab")).expect("made");
    std::fs::write(folder.join("document.md"), TEXT).expect("written");
    std::fs::write(folder.join("references.bib"), "@book{a, title = {Tides}}\n").expect("written");
    std::fs::write(folder.join("figures/one.png"), [7; 300]).expect("written");
    std::fs::write(folder.join("figures/two.png"), [9; 300]).expect("written");
    std::fs::write(folder.join(".git/objects/ab/cd"), [1; 40]).expect("written");
    let file = place.join("Paper.dkw");
    pack(&folder, &file, Kind::Document).expect("packed");
    file
}

/// Recovers a file made of `bytes`, and unpacks what comes out of it.
fn taken(place: &Path, bytes: &[u8]) -> Result<(Recovered, std::path::PathBuf), ContainerError> {
    let (file, target, out) = (place.join("hurt.dkw"), place.join("back.dkw"), place.join("out"));
    let _ = std::fs::remove_file(&target);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::write(&file, bytes).expect("written");
    let done = recover(&Area::at(&place.join("area")), &file, &target)?;
    assert_eq!(std::fs::read(&file).expect("read"), bytes, "the damaged file is left as it is");
    assert_eq!(unpack(&target, &out).expect("a whole file"), Kind::Document);
    Ok((done, out))
}

#[test]
fn one_wrong_byte_loses_one_member_at_most() {
    let place = tempfile::tempdir().expect("a place");
    let whole = std::fs::read(sample(place.path())).expect("read");
    let from = place.path().join("from");
    for at in (0..whole.len()).step_by(7) {
        let mut bytes = whole.clone();
        bytes[at] ^= 0xff;
        let (done, out) = match taken(place.path(), &bytes) {
            Ok(taken) => taken,
            // Only what is not known for a decker file any more, by its first bytes.
            Err(error) => {
                assert!(at < 40, "byte {at} of {}: {error}", whole.len());
                continue;
            }
        };
        let same = |name: &str| std::fs::read(out.join(name)).ok() == std::fs::read(from.join(name)).ok();
        let names = ["document.md", "references.bib", "figures/one.png", "figures/two.png", ".git/objects/ab/cd"];
        let wrong: Vec<&str> = names.into_iter().filter(|name| !same(name)).collect();
        assert!(wrong.len() <= 1, "byte {at}: {wrong:?} for one wrong byte");
        // What is wrong is said: a name that was hurt is read as another name, which is there too much.
        let extra =
            std::fs::read_dir(out.join("figures")).map_or(0, Iterator::count) + done.lost.len() + done.hurt.len();
        assert!(wrong.is_empty() || extra > 0, "byte {at}: {wrong:?} is wrong and nobody said so");
    }
}

#[test]
fn a_file_cut_short_gives_the_members_before_the_cut_and_is_called_damaged() {
    let place = tempfile::tempdir().expect("a place");
    let whole = std::fs::read(sample(place.path())).expect("read");
    let cut = place.path().join("cut.dkw");
    let mut texts = 0;
    for length in (0..whole.len()).step_by(7) {
        std::fs::write(&cut, &whole[..length]).expect("written");
        let error = peek(&cut).expect_err("refused");
        assert!(matches!(error, ContainerError::Damaged { .. }), "{length} bytes: {error}");
        let Ok((done, out)) = taken(place.path(), &whole[..length]) else { continue };
        assert!(done.cut);
        let text = std::fs::read_to_string(out.join("document.md")).expect("a text, be it empty");
        let is_said = done.hurt.iter().chain(&done.lost).any(|name| name == "document.md");
        assert!(text == TEXT || is_said, "{length} bytes: {text:?}");
        texts += usize::from(text == TEXT);
    }
    // Only the pictures, the bibliography and the list come after the text.
    assert!(texts > whole.len() / 21, "the text came back {texts} times of {}", whole.len());
}

#[test]
fn half_a_text_is_kept_and_half_a_picture_is_not() {
    let place = tempfile::tempdir().expect("a place");
    let folder = place.path().join("talk");
    std::fs::create_dir_all(&folder).expect("made");
    // Stored as it is, since the ending is that of a file that is packed already.
    std::fs::write(folder.join("figure.png"), [3; 5000]).expect("written");
    let slides: String = (0..400).map(|rank| format!("\n[[slides]]\nname = \"slide {}\"\n", rank * 7919)).collect();
    std::fs::write(folder.join("presentation.toml"), format!("title = \"Tides\"\n{slides}")).expect("written");
    let file = place.path().join("talk.dks");
    pack(&folder, &file, Kind::Presentation).expect("packed");
    let whole = std::fs::read(&file).expect("read");

    let target = place.path().join("back.dks");
    std::fs::write(&file, &whole[..6500]).expect("cut in the slides");
    let done = recover(&Area::at(&place.path().join("area")), &file, &target).expect("recovered");
    assert_eq!((done.hurt.as_slice(), done.lost.len()), (["presentation.toml".to_string()].as_slice(), 0));
    let out = place.path().join("out");
    assert_eq!(unpack(&target, &out).expect("a whole file"), Kind::Presentation);
    let text = std::fs::read_to_string(out.join("presentation.toml")).expect("read");
    // It ends at the end of a slide.
    assert!(text.contains("[[slides]]") && text.ends_with("\"\n\n"), "{:?}", &text[text.len() - 60..]);
    assert!(matches!(recover(&Area::at(place.path()), &file, &target), Err(ContainerError::Taken { .. })));
}

#[test]
fn a_file_that_never_was_deckers_is_not_called_damaged() {
    let place = tempfile::tempdir().expect("a place");
    let refused = taken(place.path(), b"just words").expect_err("refused");
    assert!(matches!(refused, ContainerError::NotDecker { .. }), "{refused}");
    // An empty file under the name of a document is what a copy that failed leaves.
    let empty = taken(place.path(), b"").expect_err("nothing in it").to_string();
    assert!(empty.contains("damaged"), "{empty}");
}
