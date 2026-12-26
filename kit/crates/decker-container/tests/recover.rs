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
fn a_member_with_a_wrong_byte_is_not_given_as_whole_when_the_end_is_missing_too() {
    let place = tempfile::tempdir().expect("a place");
    let mut bytes = std::fs::read(sample(place.path())).expect("read");
    // A picture is stored as it is; the list of the members, which has their checksums again, goes.
    let picture = bytes.windows(300).position(|some| some == [7; 300]).expect("the picture");
    bytes[picture + 100] = 8;
    let list = bytes.windows(4).position(|four| four == b"PK\x01\x02").expect("the list");
    let (done, out) = taken(place.path(), &bytes[..list]).expect("recovered");
    assert_eq!((done.lost, done.cut), (vec!["figures/one.png".to_string()], true));
    assert!(!out.join("figures/one.png").exists() && out.join("figures/two.png").exists());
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

/// Puts `new` in the place of `old`, of the same length, wherever it is.
fn replaced(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    assert_eq!(old.len(), new.len());
    let mut out = bytes.to_vec();
    for at in 0..=bytes.len() - old.len() {
        if bytes[at..].starts_with(old) {
            out[at..at + old.len()].copy_from_slice(new);
        }
    }
    out
}

#[test]
fn a_member_that_names_a_place_out_of_the_folder_is_not_written_there() {
    let place = tempfile::tempdir().expect("a place");
    let whole = std::fs::read(sample(place.path())).expect("read");
    let bytes = replaced(&whole, b"figures/one.png", b"../../outsi.png");
    let (done, _) = taken(place.path(), &bytes).expect("recovered");
    assert_eq!(done.lost, ["../../outsi.png"]);
    assert!(!place.path().join("area/outsi.png").exists() && !place.path().join("outsi.png").exists());
}

/// Has the list of the members send elsewhere for those `is_wrong` says of a name.
fn misled(whole: &[u8], is_wrong: impl Fn(&str) -> bool) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    for at in 0..whole.len() - 46 {
        if whole[at..].starts_with(b"PK\x01\x02") {
            let length = usize::from(u16::from_le_bytes([whole[at + 28], whole[at + 29]]));
            if is_wrong(&String::from_utf8_lossy(&whole[at + 46..at + 46 + length])) {
                // Where the member starts, from the start of the file.
                bytes[at + 42..at + 46].copy_from_slice(&5_u32.to_le_bytes());
            }
        }
    }
    bytes
}

#[test]
fn a_member_the_list_does_not_lead_to_is_said_to_be_lost() {
    let place = tempfile::tempdir().expect("a place");
    let whole = std::fs::read(sample(place.path())).expect("read");
    let (done, out) = taken(place.path(), &misled(&whole, |name| name == "figures/one.png")).expect("recovered");
    assert_eq!((done.lost, done.cut), (vec!["figures/one.png".to_string()], false));
    assert!(out.join("figures/two.png").exists());
}

#[test]
fn a_list_that_leads_nowhere_is_left_and_the_members_are_found_without_it() {
    let place = tempfile::tempdir().expect("a place");
    let whole = std::fs::read(sample(place.path())).expect("read");
    let (done, out) = taken(place.path(), &misled(&whole, |_| true)).expect("recovered");
    assert_eq!(done.lost, Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(out.join("document.md")).expect("read"), TEXT);
    assert!(out.join("figures/one.png").exists() && out.join("figures/two.png").exists());
}
