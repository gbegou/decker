//! What can go wrong with a file, tried at every point: a save that stops anywhere, an
//! archive cut or damaged anywhere, an archive made to do harm.
//!
//! The promise under test is the one a person relies on without knowing it: **the file they
//! had yesterday is never lost**, and a file from someone else cannot hurt.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};

use proptest::prelude::*;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::kind::{header, Kind, HEADER_ENTRY};
use crate::listing::listing;
use crate::zipped::{pack, pack_through, peek, unpack, unpack_at_most};
use crate::ContainerError;

/// How the writing of a file stops.
enum Stop {
    /// The disk refuses (full, unplugged): an error the program sees.
    Refused,
    /// The program dies on the spot. A thread that says so and then sleeps for ever stands
    /// for it: nothing that follows the writing in the code runs, neither the renaming nor
    /// the cleaning.
    Killed(Sender<()>),
}

/// A file that takes a number of bytes, then stops.
struct Stopping {
    /// The file.
    inner: File,
    /// How many bytes it still takes.
    left: usize,
    /// What happens after them.
    how: Stop,
}

impl Write for Stopping {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.left == 0 && !bytes.is_empty() {
            let Stop::Killed(say) = &self.how else { return Err(std::io::Error::other("the disk is full")) };
            say.send(()).expect("the test listens");
            loop {
                std::thread::park();
            }
        }
        let part = bytes.len().min(self.left);
        self.left -= part;
        self.inner.write(&bytes[..part])
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl Seek for Stopping {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

/// A folder with these files (their names may hold folders).
fn folder(files: &BTreeMap<String, Vec<u8>>) -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("a folder");
    for (name, content) in files {
        let path = home.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("made");
        std::fs::write(path, content).expect("written");
    }
    home
}

/// What a folder holds, by name; the working files left out as the archive leaves them.
fn held(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let files = listing(folder).expect("listed").into_iter().filter(|entry| !entry.is_dir);
    files.map(|entry| (entry.name, std::fs::read(entry.path).expect("read"))).collect()
}

/// A small document: a text, a picture, a piece of history.
fn small(words: &str) -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("document.md".to_string(), words.as_bytes().to_vec()),
        ("figures/réservoir.png".to_string(), vec![137, 80, 78, 71, 0, 1, 2]),
        (".git/objects/ab/cd".to_string(), vec![1, 2, 3]),
    ])
}

/// Unpacks a file in a folder of its own, and gives what came out.
fn unpacked(file: &Path) -> Result<BTreeMap<String, Vec<u8>>, ContainerError> {
    let place = tempfile::tempdir().expect("a place");
    unpack(file, &place.path().join("out"))?;
    Ok(held(&place.path().join("out")))
}

/// An archive made by hand: a decker header, then what `fill` adds.
fn by_hand(path: &Path, fill: impl FnOnce(&mut ZipWriter<File>)) {
    let mut zip = ZipWriter::new(File::create(path).expect("created"));
    zip.start_file(HEADER_ENTRY, SimpleFileOptions::default()).expect("started");
    zip.write_all(header(Kind::Document, crate::kind::FIRST_FORMAT).as_bytes()).expect("written");
    fill(&mut zip);
    zip.finish().expect("finished");
}

#[test]
fn a_save_that_stops_anywhere_never_loses_the_file_that_was_there() {
    let (old, new) = (small("Yesterday's words.\n"), small("Today's words, and more of them.\n"));
    let (before, after) = (folder(&old), folder(&new));
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("paper.dkw");
    pack(after.path(), &file, Kind::Document).expect("packed");
    let whole = std::fs::metadata(&file).expect("there").len() as usize;
    pack(before.path(), &file, Kind::Document).expect("packed");
    let kept = std::fs::read(&file).expect("read");

    let still_there = |left: usize| {
        assert!(std::fs::read(&file).expect("read") == kept, "the file changed, the save stopped after {left} bytes");
    };
    for left in (0..whole).step_by(whole / 80) {
        let stopping = |inner| Stopping { inner, left, how: Stop::Refused };
        // On a disk that refuses, the zip library may stop on a check of its own (in builds
        // for tests only) while it lets go of the archive: that is a save that failed too.
        let saving = catch_unwind(AssertUnwindSafe(|| {
            pack_through(after.path(), &file, Kind::Document, &[], stopping).is_err()
        }));
        assert!(saving.unwrap_or(true), "the disk was full after {left} bytes");
        still_there(left);
    }
    // Each of these leaves a sleeping thread until the test ends: a few dozen are enough.
    for left in (0..whole).step_by(whole / 40) {
        let (say, said) = channel();
        let (from, to) = (after.path().to_path_buf(), file.clone());
        std::thread::spawn(move || {
            let stopping = |inner| Stopping { inner, left, how: Stop::Killed(say) };
            pack_through(&from, &to, Kind::Document, &[], stopping)
        });
        said.recv().expect("the save was stopped");
        still_there(left);
    }
    // And the next save works, whatever the stopped ones left beside the file.
    pack(after.path(), &file, Kind::Document).expect("packed at last");
    assert_eq!(unpacked(&file).expect("unpacked"), new);
}

#[test]
fn a_file_cut_short_anywhere_is_refused_and_writes_nothing_outside() {
    let from = folder(&small("Words that will be cut.\n"));
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("paper.dkw");
    pack(from.path(), &file, Kind::Document).expect("packed");
    let whole = std::fs::read(&file).expect("read");
    let cut = place.path().join("cut.dkw");
    for length in 0..whole.len() {
        std::fs::write(&cut, &whole[..length]).expect("written");
        assert!(unpacked(&cut).is_err(), "the first {length} bytes of {} are not a document", whole.len());
    }
    assert_eq!(std::fs::read_dir(place.path()).expect("listed").count(), 2);
}

#[test]
fn a_damaged_byte_never_changes_the_words_in_silence() {
    let original = small("Words that will be damaged, more than once: words, words, words.\n");
    let from = folder(&original);
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("paper.dkw");
    pack(from.path(), &file, Kind::Document).expect("packed");
    let whole = std::fs::read(&file).expect("read");
    let hurt = place.path().join("hurt.dkw");
    let mut refused = 0;
    for place in 0..whole.len() {
        let mut bytes = whole.clone();
        bytes[place] ^= [0x01, 0x80, 0xff][place % 3];
        std::fs::write(&hurt, &bytes).expect("written");
        // Either it says so, or what comes out under the names of the document is right.
        let Ok(found) = unpacked(&hurt) else {
            refused += 1;
            continue;
        };
        for (name, content) in &found {
            if let Some(expected) = original.get(name) {
                assert_eq!(content, expected, "byte {place} changed {name} and nobody said so");
            }
        }
    }
    assert!(refused > whole.len() / 3, "damages are noticed: {refused} of {}", whole.len());
}

#[test]
fn a_small_file_made_to_fill_the_disk_is_stopped() {
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("bomb.dkw");
    let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    by_hand(&file, |zip| {
        for number in 0..4 {
            zip.start_file(format!("part{number}.md"), deflated).expect("started");
            zip.write_all(&vec![b'a'; 1024 * 1024]).expect("written");
        }
    });
    assert!(std::fs::metadata(&file).expect("there").len() < 20_000, "it is small");
    let out = place.path().join("out");
    let error = unpack_at_most(&file, &out, 1_500_000).expect_err("too much");
    assert!(error.to_string().contains("far too much"), "{error}");
    let written: u64 = std::fs::read_dir(&out).expect("listed").flatten().map(|f| f.metadata().expect("m").len()).sum();
    assert!(written <= 1_500_001, "{written} bytes were written");
    // A document as large as that, honestly, is opened.
    unpack(&file, &place.path().join("honest")).expect("four megabytes are no trap");
}

#[test]
fn names_that_lead_elsewhere_or_go_too_deep_are_refused() {
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("evil.dkw");
    let deep = "a/".repeat(5000) + "end.md";
    for name in ["../outside.md", "figures/../../outside.md", "/outside.md", "a/b/../../../outside.md", &deep] {
        by_hand(&file, |zip| {
            zip.start_file(name, SimpleFileOptions::default()).expect("started");
            zip.write_all(b"x").expect("written");
        });
        let result = unpack(&file, &place.path().join("out/in"));
        // An absolute name may also be read as a name inside the folder.
        assert!(result.is_err() || name.starts_with('/'), "{}", &name[..name.len().min(40)]);
        assert!(!place.path().join("outside.md").exists() && !place.path().join("out/outside.md").exists());
        assert!(!Path::new("/outside.md").exists());
    }
}

#[test]
fn whatever_can_be_saved_can_be_opened_again() {
    // A table of zeros packs a thousand times: as much as a trap.
    let zeros = BTreeMap::from([("data.csv".to_string(), vec![b'0'; 9_000_000])]);
    let from = folder(&zeros);
    let file = from.path().with_extension("dkw");
    pack(from.path(), &file, Kind::Document).expect("packed");
    let found = unpacked(&file);
    std::fs::remove_file(&file).expect("removed");
    assert!(found.expect("unpacked") == zeros, "the table comes back");

    // Folders deeper than what is opened are refused when saving, with the file untouched.
    let place = tempfile::tempdir().expect("a place");
    let file = place.path().join("deep.dkw");
    for (count, fits) in [(63, true), (64, false)] {
        let from = place.path().join(format!("from-{count}"));
        let deepest = (0..count).fold(from.clone(), |inside, _| inside.join("d"));
        std::fs::create_dir_all(&deepest).expect("deep folders");
        std::fs::write(deepest.join("end.md"), "x").expect("written");
        assert_eq!(pack(&from, &file, Kind::Document).is_ok(), fits, "{count} folders");
        unpack(&file, &place.path().join(format!("out-{count}"))).expect("the last file saved opens");
    }
}

#[test]
fn a_text_on_its_way_to_the_disk_stays_out_of_the_file() {
    let from = folder(&small("Words.\n"));
    std::fs::write(from.path().join(".document.md.saving"), "half a te").expect("written");
    let file = from.path().with_extension("dkw");
    pack(from.path(), &file, Kind::Document).expect("packed");
    let found = unpacked(&file);
    std::fs::remove_file(&file).expect("removed");
    assert_eq!(found.expect("unpacked"), small("Words.\n"));
}

/// Names of files as people give them: accents, spaces, dots, folders.
fn name() -> impl Strategy<Value = String> {
    proptest::collection::vec("[a-zA-Zéü0-9 _.()'-]{0,8}[a-zé0-9]", 1..4).prop_map(|parts| parts.join("/"))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn whatever_a_folder_holds_comes_back_from_the_file(
        files in proptest::collection::btree_map(name(), proptest::collection::vec(any::<u8>(), 0..600), 0..8),
    ) {
        // A name cannot be both a file and a folder.
        let names: Vec<_> = files.keys().map(|name| name.to_lowercase()).collect();
        let clash = names.iter().any(|one| names.iter().filter(|other| *other != one).any(|o| o.starts_with(&format!("{one}/"))));
        let same = names.iter().enumerate().any(|(rank, one)| names[..rank].contains(one));
        prop_assume!(!clash && !same);
        let from = folder(&files);
        let place = tempfile::tempdir().expect("a place");
        let file = place.path().join("paper.dks");
        pack(from.path(), &file, Kind::Presentation).expect("packed");
        prop_assert_eq!(peek(&file).expect("peeked"), Kind::Presentation);
        // Compared with what was written, not with what the listing of the crate sees.
        prop_assert_eq!(unpacked(&file).expect("unpacked"), files);
    }
}
